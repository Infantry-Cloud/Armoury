//! Story 4.12 OSV privacy tests (`test-db` step, served binary, the OSV stub): by default OSV is asked
//! by vulnerability ID only; `fleet` mode never sends a package on the exclusion list, nor logs it.

use serde_json::json;
use sqlx::{PgConnection, PgPool};

use crate::{
    blackbox::{
        Server, TestResult, assert_log_holds_none, becomes_true,
        findings::get,
        logged_line,
        records_stub::{RecordsStub, osv_record},
        software::packages,
    },
    enrichment_osv::{REMOVED_ALIAS, fleet},
    enrichment_records::{WITHIN, recorded, served_with, snapshots_become},
};

/// What an in-house package shows in a request: names, namespaces, hosts and versions.
pub(crate) const IN_HOUSE: [&str; 5] = ["acme", "billing", "corp.internal", "2.3.1", "team/svc"];
/// What any package shows in a request (the fleet's public packages).
const ANY_PACKAGE: [&str; 5] = ["pkg:", "musl", "lib@", "thing@", "\"purl\""];

/// The fleet of `enrichment_osv::fleet`, plus an in-house npm package (its scope percent-encoded)
/// and an internal Go module on artifact 1.
pub(crate) async fn fleet_with_in_house(sql: &mut PgConnection) -> TestResult {
    fleet(sql).await?;
    packages(
        sql,
        1,
        &[
            (
                "@acme/billing",
                "2.3.1",
                "npm",
                Some("pkg:npm/%40acme/billing@2.3.1"),
            ),
            (
                "git.corp.internal/team/svc",
                "v1.0.0",
                "go-module",
                Some("pkg:golang/git.corp.internal/team/svc@v1.0.0"),
            ),
        ],
    )
    .await
}

/// Publishes `GO-2026-0001` (a finding's own ID) and records that the in-house packages would list.
fn publish(stub: &RecordsStub) {
    stub.publish_osv(
        osv_record(
            "GO-2026-0001",
            "2026-12-08T08:00:00Z",
            &["CVE-2026-0042"],
            "Go.",
        ),
        &[],
    );
    stub.publish_osv(
        osv_record("GHSA-aaaa-bbbb-cccc", "2026-12-10T08:00:00Z", &[], "Lib."),
        &[json!({ "package": { "purl": "pkg:npm/lib@1.0.0" } })],
    );
    stub.publish_osv(
        osv_record("GHSA-acme-acme-acme", "2026-12-11T08:00:00Z", &[], "Acme."),
        &[json!({ "package": { "purl": "pkg:npm/%40acme/billing@2.3.1" } })],
    );
}

/// The full text of each request to the OSV API.
fn osv_requests(stub: &RecordsStub) -> Vec<String> {
    stub.request_texts()
        .into_iter()
        .filter(|text| text.contains(" /osv/"))
        .collect()
}

/// How many OSV checks ended unchanged so far.
fn unchanged_checks(server: &Server) -> usize {
    server
        .log()
        .lines()
        .filter(|line| line.contains("\"feed\":\"osv\"") && line.contains("is current"))
        .count()
}

/// Writes the fleet in one transaction, waits for its first OSV snapshot, then for `more` checks.
async fn checked_after(sql: &mut PgConnection, server: &Server, more: usize) -> TestResult {
    let mut transaction = sqlx::Connection::begin(&mut *sql).await?;
    fleet_with_in_house(&mut transaction).await?;
    transaction.commit().await?;
    assert!(snapshots_become(sql, "osv", 1).await?, "{}", server.log());
    let seen = unchanged_checks(server);
    let ran = becomes_true(WITHIN, || Ok(unchanged_checks(server) >= seen + more))?;
    assert!(ran, "{}", server.log());
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn by_default_osv_is_asked_by_vulnerability_id_only(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    publish(&stub);
    // ARMOURY_OSV_MODE and ARMOURY_OSV_EXCLUDE unset: the chart default and an upgraded instance.
    let (store, server, auditor) = served_with(&superuser, "osvids", &stub, &[], false).await?;
    assert!(logged_line(&server, &["\"osv_mode\":\"ids\""])?);
    let mut sql = store.sql().await?;
    checked_after(&mut sql, &server, 2).await?;

    // Every OSV request is a GET of a finding alias in scope; none holds a package.
    let requests = osv_requests(&stub);
    let allowed = ["GO-2026-0001", "CVE-2026-0404"].map(|id| format!("GET /osv/v1/vulns/{id} "));
    for request in &requests {
        assert!(allowed.contains(request), "{request} in {requests:?}");
        for part in IN_HOUSE.iter().chain(&ANY_PACKAGE).chain(&[REMOVED_ALIAS]) {
            assert!(!request.contains(part), "{part} in {request}");
        }
    }
    assert!(stub.queries().is_empty(), "no querybatch: {requests:?}");

    let rows = recorded(&mut sql, "osv").await?;
    let (_, _, entries, payload, same) = &rows[0];
    assert_eq!(*entries, 1, "only the alias's record: {payload}");
    assert!(*same && payload["mode"] == "ids", "{payload}");
    // The record joins its finding as before (ARCH38).
    let issues = get(&server, "/api/v1/findings", &auditor)?;
    let joined = issues["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["vulnerability_id"] == "GO-2026-0001")
        .ok_or("no GO-2026-0001 issue")?;
    assert_eq!(joined["details"]["osv"]["id"], "GO-2026-0001", "{joined}");
    Ok(())
}

#[sqlx::test(migrations = false)]
async fn fleet_mode_leaves_out_the_exclusion_list(superuser: PgPool) -> TestResult {
    let stub = RecordsStub::start()?;
    publish(&stub);
    // Alpine becomes an ecosystem query, so it must be left out before that; `pkg:go/` matches nothing.
    let exclude =
        r#"["pkg:npm/@acme/", "PKG:golang/git.corp.internal/", "pkg:apk/alpine/", "pkg:go/x/"]"#;
    let env = [
        ("ARMOURY_OSV_MODE", Some("fleet".to_owned())),
        ("ARMOURY_OSV_EXCLUDE", Some(exclude.to_owned())),
    ];
    let (store, server, _) = served_with(&superuser, "osvexclude", &stub, &env, false).await?;
    let mut sql = store.sql().await?;
    checked_after(&mut sql, &server, 2).await?;

    // The other packages are queried as before; no request holds an excluded package.
    let queries = stub.queries();
    let lib = json!({ "package": { "purl": "pkg:npm/lib@1.0.0" } });
    assert!(queries.contains(&lib), "{queries:?}");
    let requests = osv_requests(&stub);
    for request in &requests {
        for part in IN_HOUSE.iter().chain(&["musl", "alpine"]) {
            assert!(
                !request.to_ascii_lowercase().contains(part),
                "{part} in {request}"
            );
        }
    }
    let rows = recorded(&mut sql, "osv").await?;
    assert_eq!(rows[0].3["mode"], "fleet", "{}", rows[0].3);
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM enrichment.osv_records ORDER BY id")
        .fetch_all(&mut sql)
        .await?;
    assert_eq!(ids, ["GHSA-aaaa-bbbb-cccc", "GO-2026-0001"]);

    // The log counts the packages left out and never names them or the list.
    let counted = ["exclusion list", "\"excluded\":3", "\"unused_prefixes\":1"];
    assert!(logged_line(&server, &counted)?);
    assert!(logged_line(&server, &["\"osv_excluded_prefixes\":4"])?);
    let names = ["acme", "billing", "corp.internal"];
    assert_log_holds_none(&server, &names, "fleet mode with an exclusion list");
    Ok(())
}
