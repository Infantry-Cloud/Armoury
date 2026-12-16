//! Story 4.12 `armoury bundle scope` privacy test (`test-db` step; an air-gapped instance, then
//! `create` and `verify` on the connected machine): an `ids` scope names no package and a `fleet`
//! scope no excluded package, nor the exclusion list; `create` sends neither to OSV.

use serde_json::{Value, json};
use sqlx::{PgPool, query};

use crate::{
    blackbox::{
        TestResult,
        bundle::{
            Operator, Run,
            archive::{component, entries, manifest, only_file, zip_members},
            bundle_with_database,
            sources::{alpine_query, npm_query},
        },
        database::Store,
    },
    enrichment_osv_privacy::{IN_HOUSE, fleet_with_in_house},
};

/// What no `ids` scope or request may hold: any package coordinate.
const ANY_PACKAGE: [&str; 6] = ["pkg:", "musl", "lib@", "thing@", "\"purl\"", "ecosystem"];

fn scope_of(run: &Run) -> TestResult<Value> {
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    Ok(serde_json::from_str(&run.stdout)?)
}

fn sorted(values: &Value) -> Vec<String> {
    let mut texts: Vec<String> = values
        .as_array()
        .into_iter()
        .flatten()
        .map(|value| {
            value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned)
        })
        .collect();
    texts.sort();
    texts
}

/// Asserts that `text` holds none of `parts`, ignoring ASCII case.
fn holds_none(text: &str, parts: &[&str], what: &str) {
    let lower = text.to_ascii_lowercase();
    for part in parts {
        assert!(!lower.contains(part), "{what} holds {part}:\n{text}");
    }
}

#[sqlx::test(migrations = false)]
async fn the_scope_holds_no_excluded_package_and_ids_mode_no_package(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "scopeprivacy").await?;
    store.settings.air_gapped = true;
    let mut sql = store.sql().await?;
    fleet_with_in_house(&mut sql).await?;
    let operator = Operator::ready("scopeprivacy")?;
    // A CVE List base, so `create` carries the stub's deltas.
    query(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ('cve_list', $1, $1::date::timestamptz, now(), 'sha256:' || repeat('0', 64), 0)",
    )
    .bind(operator.sources.day(2)?.to_string())
    .execute(&mut sql)
    .await?;
    let folder = &operator.work.path;
    let exported =
        |env: &[(String, String)]| bundle_with_database(&store.settings, folder, &["scope"], env);

    // The default (`ARMOURY_OSV_MODE` unset): the aliases of findings in scope and no package.
    let run = exported(&[])?;
    let ids_scope = scope_of(&run)?;
    assert_eq!(ids_scope["osv_mode"], "ids");
    assert_eq!(ids_scope["packages"], json!([]));
    assert_eq!(
        sorted(&ids_scope["vulnerability_ids"]),
        ["CVE-2026-0404", "GO-2026-0001"]
    );
    for output in [&run.stdout, &run.stderr] {
        holds_none(output, &IN_HOUSE, "the ids scope or its log");
        holds_none(output, &ANY_PACKAGE, "the ids scope or its log");
    }

    // `fleet` with an exclusion list: the other packages only, and a count of those left out.
    let exclude = r#"["pkg:npm/@acme/","pkg:golang/git.corp.internal/"]"#;
    let fleet_env = [
        ("ARMOURY_OSV_MODE".to_owned(), "fleet".to_owned()),
        ("ARMOURY_OSV_EXCLUDE".to_owned(), exclude.to_owned()),
    ];
    let run = exported(&fleet_env)?;
    let fleet_scope = scope_of(&run)?;
    assert_eq!(fleet_scope["osv_mode"], "fleet");
    let generic = json!({ "package": { "purl": "pkg:generic/thing@1" } });
    let mut expected = [alpine_query(), generic, npm_query()].map(|query| query.to_string());
    expected.sort();
    assert_eq!(sorted(&fleet_scope["packages"]), expected);
    assert_eq!(
        fleet_scope["vulnerability_ids"],
        ids_scope["vulnerability_ids"]
    );
    let warned = run
        .stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .any(|line| line["fields"]["excluded"] == 2 && line["fields"]["unused_prefixes"] == 0);
    assert!(warned, "a log line with excluded 2:\n{}", run.stderr);
    for output in [&run.stdout, &run.stderr] {
        holds_none(output, &IN_HOUSE, "the fleet scope or its log");
    }

    // `create` from each scope against the OSV stub; no request holds an excluded package.
    let mut ids_requests = Vec::new();
    for (name, scope) in [("ids", &ids_scope), ("fleet", &fleet_scope)] {
        let path = operator.work.path.join(format!("{name}.json"));
        std::fs::write(&path, serde_json::to_vec_pretty(scope)?)?;
        let records = &operator.sources.records;
        let before = records.request_texts().len();
        let (bundle, run) = operator.create(Some(&path), &operator.env()?)?;
        assert_eq!(run.code, Some(0), "{name}: {}", run.stderr);
        let requests: Vec<String> = records.request_texts().split_off(before);
        if name == "fleet" {
            // The packages not excluded are still asked.
            let asked = records.queries();
            for query in [npm_query(), alpine_query()] {
                assert!(asked.contains(&query), "{query} in {asked:?}");
            }
        }
        for request in requests.iter().filter(|text| text.contains(" /osv/")) {
            holds_none(request, &IN_HOUSE, "a request");
            if name == "ids" {
                holds_none(request, &ANY_PACKAGE, "an ids request");
                ids_requests.push(request.clone());
            }
        }
        let verified = operator.verify(&operator.keys.public, &bundle)?;
        assert_eq!(verified.code, Some(0), "{name}: {}", verified.stderr);
        let tar = entries(&std::fs::read(&bundle)?)?;
        let manifest = manifest(&tar)?;
        assert_eq!(manifest["scope"]["osv_mode"], name);
        let osv = component(&manifest, "osv")?;
        assert_eq!(osv["mode"], name);
        assert_eq!(
            osv["files"][0]["path"],
            format!("components/osv/{name}.zip")
        );
        if name == "ids" {
            let members = zip_members(only_file(&tar, &manifest, "osv")?)?;
            let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(names, ["GO-2026-0001.json"]);
        }
        std::fs::remove_file(&bundle)?;
    }
    // The ids pass asked exactly the scope's IDs, each by a GET.
    ids_requests.sort();
    let expected = ["CVE-2026-0404", "GO-2026-0001"].map(|id| format!("GET /osv/v1/vulns/{id} "));
    assert_eq!(ids_requests, expected);
    Ok(())
}
