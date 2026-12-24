//! Story 5.3 (`test-db` step, served binary): which issues a decision covers: the same package version by
//! any alias, after a key ID change, a resolved finding that comes back and software found later.

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, query};

use crate::blackbox::{
    Server, TestResult,
    decisions::{detail, issue_id, recorded, stored},
    findings::{Finding, checked, finding, get, grype_db, resolve, served},
    posture::connection,
};

const A: &str = "00000000-0000-7000-8000-00000000000a";
const GHSA: &str = "GHSA-jfh8-c2jp-5v3q";
const CVE: &str = "CVE-2021-44228";
const SECOND_CVE: &str = "CVE-2021-45046";

/// Artifacts 1 and 2, checked, with no finding; returns the Grype DB version.
async fn fleet(sql: &mut PgConnection) -> TestResult<String> {
    let db = grype_db(sql).await?;
    let ok = "status = 'ok', last_success_at = now()";
    connection(sql, A, "https://registry-a.example", ok).await?;
    checked(sql, &db, &[(1, A, false), (2, A, false)]).await?;
    Ok(db)
}

/// `finding` on artifact `n` with `aliases` beside its key ID.
async fn aliased(
    sql: &mut PgConnection,
    n: u32,
    found: &Finding<'_>,
    aliases: &[&str],
) -> TestResult {
    finding(sql, n, found).await?;
    query(
        "UPDATE scan.findings SET aliases = (SELECT array_agg(DISTINCT alias ORDER BY alias) \
         FROM unnest(aliases || $3) AS alias) WHERE vulnerability_id = $2 \
         AND artifact_id = ('00000000-0000-7000-8000-' || lpad($1::text, 12, '0'))::uuid",
    )
    .bind(n.to_string())
    .bind(found.vulnerability_id)
    .bind(aliases)
    .execute(sql)
    .await?;
    Ok(())
}

/// The status of the issue in the list, which its detail repeats, and its number of decisions.
fn status(server: &Server, session: &str, vulnerability_id: &str) -> TestResult<(String, usize)> {
    let issue = issue_id(server, session, vulnerability_id)?;
    let list = get(server, "/api/v1/findings?limit=100", session)?;
    let listed = list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["id"] == *issue)
        .ok_or("the issue is in the list")?;
    let read = detail(server, session, &issue)?;
    assert_eq!(&read["issue"], listed, "the list and the detail agree");
    let decisions = read["decisions"].as_array().map_or(0, Vec::len);
    assert_eq!(
        listed.get("decision").unwrap_or(&Value::Null),
        read["decisions"].get(0).unwrap_or(&Value::Null),
        "the newest decision applies"
    );
    let status = listed["triage_status"].as_str().unwrap_or_default();
    Ok((status.to_owned(), decisions))
}

fn is(status: &str, decisions: usize) -> (String, usize) {
    (status.to_owned(), decisions)
}

#[sqlx::test(migrations = false)]
async fn a_decision_stays_on_its_issue_when_the_key_id_changes(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionkey").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    finding(&mut sql, 1, &Finding::new(GHSA, "critical")).await?;
    let old = issue_id(&server, &auditor, GHSA)?;
    let first = server.decided(&analyst, &old, "accepted")?;
    let second = server.decided(&analyst, &old, "mitigated")?;

    // A DB update gives the record two CVE IDs, so a rescan replaces the finding by two.
    resolve(&mut sql, 1, GHSA).await?;
    for cve in [CVE, SECOND_CVE] {
        aliased(&mut sql, 1, &Finding::new(cve, "critical"), &[GHSA]).await?;
    }
    let new = issue_id(&server, &auditor, CVE)?;
    assert_ne!(new, old, "another key is another issue ID");
    let read = detail(&server, &auditor, &new)?;
    assert_eq!(read["decisions"], json!([second, first]));
    assert_eq!(read["issue"]["decision"]["vulnerability_id"], GHSA);
    for cve in [CVE, SECOND_CVE] {
        assert_eq!(status(&server, &auditor, cve)?, is("mitigated", 2), "{cve}");
    }
    let counts = &get(&server, "/api/v1/findings", &auditor)?["page"]["counts"];
    assert_eq!(counts["statuses"]["untriaged"], 0, "{counts}");
    assert_eq!(counts["needs_attention"], 0, "{counts}");

    // A new decision on one of them supersedes the old one there and not on the other.
    server.decided(&analyst, &new, "fix_planned")?;
    assert_eq!(status(&server, &auditor, CVE)?, is("fix_planned", 3));
    assert_eq!(status(&server, &auditor, SECOND_CVE)?, is("mitigated", 2));
    let (rows, ledger) = (stored(&mut sql).await?, recorded(&mut sql).await?);
    assert_eq!(rows[2].supersedes, Some(rows[1].id), "{rows:?}");
    assert_eq!(ledger[2].supersedes, Some(rows[1].id), "{ledger:?}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_finding_that_comes_back_keeps_its_decisions(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionback").await?;
    let mut sql = store.sql().await?;
    fleet(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    finding(&mut sql, 1, &Finding::new(CVE, "critical")).await?;
    let issue = issue_id(&server, &auditor, CVE)?;
    let decision = server.decided(&analyst, &issue, "not_affected")?;

    resolve(&mut sql, 1, CVE).await?;
    let gone = server.with_session("GET", &format!("/api/v1/findings/{issue}"), &auditor)?;
    assert_eq!(gone.status, 404, "{}", gone.body);

    finding(&mut sql, 1, &Finding::new(CVE, "critical")).await?;
    let read = detail(&server, &auditor, &issue)?;
    assert_eq!(read["issue"]["triage_status"], "not_affected");
    assert_eq!(read["decisions"], json!([decision]));
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn a_decision_covers_software_found_later(superuser: PgPool) -> TestResult {
    let (store, server, auditor) = served(&superuser, "decisionlater").await?;
    let mut sql = store.sql().await?;
    let db = fleet(&mut sql).await?;
    let analyst = store.session_for("analyst").await?;
    finding(&mut sql, 1, &Finding::new(CVE, "critical")).await?;
    let issue = issue_id(&server, &auditor, CVE)?;
    server.decided(&analyst, &issue, "accepted")?;

    // Software found later has the same issue.
    checked(&mut sql, &db, &[(3, A, false)]).await?;
    finding(&mut sql, 3, &Finding::new(CVE, "critical")).await?;
    let read = detail(&server, &auditor, &issue)?;
    assert_eq!(read["issue"]["places"], 2);
    assert_eq!(read["issue"]["triage_status"], "accepted");
    let of_new = "/api/v1/findings?artifact_id=00000000-0000-7000-8000-000000000003";
    let list = get(&server, of_new, &auditor)?;
    assert_eq!(list["items"][0]["triage_status"], "accepted", "{list}");

    // Another version, name or type, or another vulnerability of the package, is another issue.
    let base = Finding::new(CVE, "critical");
    for other in [
        Finding {
            version: "1.0.1",
            ..base
        },
        Finding {
            name: "lib2",
            ..base
        },
        Finding {
            package_type: "deb",
            ..base
        },
        Finding::new(SECOND_CVE, "critical"),
    ] {
        finding(&mut sql, 2, &other).await?;
        let list = get(&server, "/api/v1/findings?status=untriaged", &auditor)?;
        assert_eq!(list["page"]["total"], 1, "{other:?}: {list}");
        let found = &list["items"][0];
        assert_eq!(found["package"]["name"], other.name);
        assert_eq!(found["package"]["version"], other.version);
        assert_eq!(found["package"]["type"], other.package_type);
        assert_eq!(found["vulnerability_id"], other.vulnerability_id);
        assert_eq!(found.get("decision"), None, "{found}");
        let id = found["id"].as_str().unwrap_or_default();
        assert_eq!(detail(&server, &auditor, id)?["decisions"], json!([]));
        resolve(&mut sql, 2, other.vulnerability_id).await?;
    }

    // An alias at one place attaches the decision to the issue, and only while it is in scope.
    let ghsa = Finding::new(GHSA, "critical");
    finding(&mut sql, 1, &ghsa).await?;
    aliased(&mut sql, 2, &ghsa, &[CVE]).await?;
    assert_eq!(status(&server, &auditor, GHSA)?, is("accepted", 1));
    query("UPDATE inventory.artifacts SET removed_at = now() WHERE id = '00000000-0000-7000-8000-000000000002'")
        .execute(&mut sql)
        .await?;
    assert_eq!(status(&server, &auditor, GHSA)?, is("untriaged", 0));
    Ok(())
}
