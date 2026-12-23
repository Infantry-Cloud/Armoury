//! Story 5.1 property test (`test-db` step): generated issues through the SQL of `ranking/order.rs`
//! itself, checked against the rule of the amendment written again here.

use std::{
    cmp::{Ordering, Reverse},
    collections::HashSet,
};

use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, PgPool};

use crate::blackbox::TestResult;

#[path = "../src/ranking/order.rs"]
mod order;

const SEEDS: u64 = 12;
const ISSUES: usize = 80;

/// SplitMix64: a small generator, so that a failing seed gives the same issues again.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        self.next() as usize % limit
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for index in (1..items.len()).rev() {
            let to = self.below(index + 1);
            items.swap(index, to);
        }
    }
}

/// One generated issue; `epss` is the decimal and its value in millionths.
#[derive(Clone, Debug, PartialEq)]
struct Issue {
    kind: &'static str,
    severity: Option<&'static str>,
    kev: bool,
    epss: Option<(&'static str, i64)>,
    places: i64,
    key: [&'static str; 4],
}

impl Issue {
    /// Few values of each input, so that every tie of the order occurs.
    fn generate(random: &mut Random) -> Self {
        let kind = random.pick(&[
            "vulnerability",
            "vulnerability",
            "vulnerability",
            "vulnerability",
            "license_violation",
            "license_warning",
        ]);
        let severities = [
            Some("critical"),
            Some("high"),
            Some("medium"),
            Some("low"),
            Some("negligible"),
            Some("unrated"),
            None,
        ];
        let values = [
            None,
            Some(("0", 0)),
            Some(("0.00000", 0)),
            Some(("0.000010", 10)),
            Some(("0.1", 100_000)),
            Some(("0.10", 100_000)),
            Some(("0.100001", 100_001)),
            Some(("0.94358", 943_580)),
            Some(("1", 1_000_000)),
        ];
        Self {
            kind,
            severity: (kind == "vulnerability")
                .then(|| random.pick(&severities))
                .flatten(),
            // Also on licence issues, which the order must read as neither exploited nor scored.
            kev: random.next().is_multiple_of(4),
            epss: random.pick(&values),
            places: random.pick(&[1, 1, 2, 9]),
            key: [
                random.pick(&["CVE-2026-1", "CVE-2026-10", "GHSA-b", "ghsa-a"]),
                random.pick(&["lib", "Lib", "lib-a", "liba", "\u{e9}t\u{e9}", "zlib"]),
                random.pick(&["1.0.0", "1.0", "v1.0"]),
                random.pick(&["npm", "deb"]),
            ],
        }
    }

    fn is_vulnerability(&self) -> bool {
        self.kind == "vulnerability"
    }

    fn exploited(&self) -> bool {
        self.is_vulnerability() && self.kev
    }

    fn millionths(&self) -> Option<i64> {
        self.epss
            .filter(|_| self.is_vulnerability())
            .map(|(_, value)| value)
    }

    fn group(&self) -> usize {
        if !self.is_vulnerability() {
            return 0;
        }
        ["critical", "high", "medium", "low", "negligible"]
            .iter()
            .position(|severity| Some(*severity) == self.severity)
            .map_or(6, |index| index + 1)
    }

    /// The rule of the amendment, written without `ranking`.
    fn compare(&self, other: &Self) -> Ordering {
        let leads = |issue: &Self| issue.exploited() || issue.kind == "license_violation";
        self.group()
            .cmp(&other.group())
            .then_with(|| leads(other).cmp(&leads(self)))
            .then_with(|| match (self.millionths(), other.millionths()) {
                (Some(a), Some(b)) => b.cmp(&a),
                (a, b) => b.is_some().cmp(&a.is_some()),
            })
            .then_with(|| Reverse(self.places).cmp(&Reverse(other.places)))
            .then_with(|| {
                self.key
                    .map(str::as_bytes)
                    .cmp(&other.key.map(str::as_bytes))
            })
    }

    fn row(&self, number: usize) -> Value {
        let [id, name, version, package_type] = self.key;
        json!({ "number": number, "kind": self.kind, "severity": self.severity, "kev": self.kev,
            "epss": self.epss.map(|(text, _)| text), "places": self.places,
            "vulnerability_id": id, "package_name": name, "package_version": version,
            "package_type": package_type })
    }
}

/// `WITH` the issues of `$1` ranked by the shipped SQL. Their texts have a language collation, which
/// puts `lib` before `Lib`, as the database of an installation can.
fn ranked() -> String {
    format!(
        "WITH issues AS (SELECT f.*, CASE WHEN f.kind = 'vulnerability' THEN {rank} END AS severity_rank \
         FROM jsonb_to_recordset($1::text::jsonb) AS f (number int8, kind text, severity text, kev bool, \
         epss numeric, places int8, vulnerability_id text COLLATE \"en-US-x-icu\", \
         package_name text COLLATE \"en-US-x-icu\", package_version text COLLATE \"en-US-x-icu\", \
         package_type text COLLATE \"en-US-x-icu\")), ranked AS ({ranked}) ",
        rank = order::SEVERITY_RANK,
        ranked = order::ranked("issues"),
    )
}

/// The issues' numbers in order, each with its position in its group.
async fn sorted(sql: &mut PgConnection, rows: &str) -> TestResult<Vec<(i64, i64)>> {
    let statement = format!(
        "{} SELECT r.number, (SELECT count(*) FROM ranked l WHERE {}) FROM ranked r ORDER BY {}",
        ranked(),
        order::at_or_before("l", "r"),
        order::order_by("r"),
    );
    Ok(sqlx::query_as(AssertSqlSafe(statement))
        .bind(rows)
        .fetch_all(sql)
        .await?)
}

type Key = (i64, i32, i32, String, i64, String, String, String, String);

/// The issues' numbers page by page, each page after the last key of the one before.
async fn paged(sql: &mut PgConnection, rows: &str, limit: i64) -> TestResult<Vec<i64>> {
    let statement = format!(
        "{} SELECT r.number, r.rank, r.lead_rank, r.epss_rank::text, r.places, r.vulnerability_id, \
         r.package_name, r.package_version, r.package_type FROM ranked r \
         WHERE $2::int4 IS NULL OR {} ORDER BY {} LIMIT $10",
        ranked(),
        order::after("r", 2),
        order::order_by("r"),
    );
    let mut numbers = Vec::new();
    let mut last: Option<Key> = None;
    loop {
        let key = last.as_ref();
        let page: Vec<Key> = sqlx::query_as(AssertSqlSafe(statement.clone()))
            .bind(rows)
            .bind(key.map(|key| key.1))
            .bind(key.map(|key| key.2))
            .bind(key.map(|key| key.3.as_str()))
            .bind(key.map(|key| key.4))
            .bind(key.map(|key| key.5.as_str()))
            .bind(key.map(|key| key.6.as_str()))
            .bind(key.map(|key| key.7.as_str()))
            .bind(key.map(|key| key.8.as_str()))
            .bind(limit)
            .fetch_all(&mut *sql)
            .await?;
        numbers.extend(page.iter().map(|key| key.0));
        assert!(numbers.len() <= ISSUES, "a page repeats issues");
        match page.into_iter().last() {
            Some(key) => last = Some(key),
            None => return Ok(numbers),
        }
    }
}

#[sqlx::test(migrations = false)]
async fn generated_issues_always_sort_the_same_way(superuser: PgPool) -> TestResult {
    let mut sql = superuser.acquire().await?;
    for seed in 0..SEEDS {
        let mut random = Random(seed);
        let mut keys = HashSet::new();
        let mut issues: Vec<Issue> = (0..ISSUES)
            .map(|_| Issue::generate(&mut random))
            .filter(|issue| keys.insert(issue.key))
            .collect();
        let mut expected = issues.clone();
        expected.sort_by(Issue::compare);
        for shuffled in [false, true] {
            if shuffled {
                random.shuffle(&mut issues);
            }
            let rows: Vec<Value> = issues.iter().enumerate().map(|(n, i)| i.row(n)).collect();
            let rows = Value::from(rows).to_string();
            let sorted = sorted(&mut sql, &rows).await?;
            let found: Vec<&Issue> = sorted
                .iter()
                .map(|(number, _)| &issues[*number as usize])
                .collect();
            assert_eq!(found, expected.iter().collect::<Vec<_>>(), "seed {seed}");

            let mut group = None;
            let (mut position, mut others) = (0, false);
            for (issue, (_, at)) in found.iter().zip(&sorted) {
                if group.replace(issue.group()) != Some(issue.group()) {
                    (position, others) = (0, false);
                }
                position += 1;
                assert_eq!(*at, position, "seed {seed}: the position of {issue:?}");
                assert!(
                    !(issue.exploited() && others),
                    "seed {seed}: {issue:?} is not first"
                );
                others |= !issue.exploited();
            }

            if shuffled {
                let numbers: Vec<i64> = sorted.iter().map(|(number, _)| *number).collect();
                let pages = paged(&mut sql, &rows, 17).await?;
                assert_eq!(pages, numbers, "seed {seed}: the pages");
            }
        }
    }
    Ok(())
}
