//! Story 4.5 `armoury bundle scope` test (`test-db` step; the application login of an air-gapped
//! instance): the scope manifest of architecture "Offline feed bundles" item 5 lists vulnerability IDs
//! and package coordinates only, and `bundle create` asks OSV for exactly what it lists.

use jiff::Timestamp;
use serde_json::{Value, json};
use sqlx::{PgPool, query, query_scalar};

use crate::{
    blackbox::{
        TestResult,
        bundle::{
            KeyPair, Workspace,
            archive::{entries, manifest},
            bundle, bundle_with_database,
            sources::{Sources, UNKNOWN_ID, alpine_query, npm_query},
        },
        database::Store,
        feed_archives::sha256_hex,
        findings::{Finding, checked, finding},
        posture::digest,
        secret,
    },
    enrichment_osv::{A, REMOVED_ALIAS, fleet},
};

const FIELDS: [&str; 7] = [
    "created_at",
    "cve_list_base",
    "format",
    "format_version",
    "osv_mode",
    "packages",
    "vulnerability_ids",
];

/// A finding alias in scope that breaks the scope's ID rule (a space and a slash).
const UNSAFE_ALIAS: &str = "BAD ID/1";
/// The finding alias of software whose connection was deleted: out of scope.
const ORPHAN_ALIAS: &str = "CVE-2026-0777";

/// The scope manifest that stdout holds, and nothing else, after its own fields were checked.
fn scope_of(stdout: &str) -> TestResult<Value> {
    let scope: Value = serde_json::from_str(stdout)
        .map_err(|error| format!("stdout is not one JSON document ({error}):\n{stdout}"))?;
    let mut fields: Vec<&str> = scope
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.keys().map(String::as_str))
        .collect();
    fields.sort_unstable();
    assert_eq!(fields, FIELDS);
    assert_eq!(scope["format"], "armoury-bundle-scope");
    assert_eq!(scope["format_version"], 1);
    let created = scope["created_at"].as_str().unwrap_or_default();
    assert!(created.parse::<Timestamp>().is_ok(), "{scope}");
    Ok(scope)
}

/// The scope's packages as text, sorted.
fn packages(scope: &Value) -> Vec<String> {
    let mut packages: Vec<String> = scope["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(Value::to_string)
        .collect();
    packages.sort();
    packages
}

#[sqlx::test(migrations = false)]
async fn the_scope_lists_only_vulnerability_ids_and_package_coordinates(
    superuser: PgPool,
) -> TestResult {
    let mut store = Store::create(&superuser, "bundlescope").await?;
    // The scope comes from the air-gapped instance.
    store.settings.air_gapped = true;
    let mut sql = store.sql().await?;
    let work = Workspace::create("scope")?;
    let sources = Sources::published()?;
    let fleet_mode = [("ARMOURY_OSV_MODE".to_owned(), "fleet".to_owned())];
    // A manifest time is rounded to the nearest second.
    let second = jiff::SignedDuration::from_secs(1);
    let started = Timestamp::now() - second;
    let exported = |args: &[&str], env: &[(String, String)]| {
        bundle_with_database(&store.settings, &work.path, args, env)
    };

    // An instance with no software and no CVE List yet: no base and two empty lists.
    let run = exported(&["scope"], &fleet_mode)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let empty = scope_of(&run.stdout)?;
    assert_eq!(empty["cve_list_base"], Value::Null);
    assert_eq!(empty["packages"], json!([]));
    assert_eq!(empty["vulnerability_ids"], json!([]));

    fleet(&mut sql).await?;
    finding(&mut sql, 1, &Finding::new(UNSAFE_ALIAS, "high")).await?;
    // DW-165: software whose connection was deleted is out of scope.
    let db: String = query_scalar("SELECT version FROM feeds.grype_databases")
        .fetch_one(&mut sql)
        .await?;
    checked(&mut sql, &db, &[(3, A, false)]).await?;
    query("UPDATE inventory.artifacts SET connection_id = NULL WHERE digest = $1")
        .bind(digest(3))
        .execute(&mut sql)
        .await?;
    finding(&mut sql, 3, &Finding::new(ORPHAN_ALIAS, "high")).await?;
    let base = sources.day(2)?.to_string();
    query(
        "INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ('cve_list', $1, $1::date::timestamptz, now(), 'sha256:' || repeat('0', 64), 0)",
    )
    .bind(&base)
    .execute(&mut sql)
    .await?;
    // A stored OSV record covers a scope ID: the scope still lists it (the online fleet mode asks again).
    query(
        "WITH s AS (INSERT INTO enrichment.snapshots (source, version, published, retrieved_at, checksum, entries) \
         VALUES ('osv', '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z', now(), 'sha256:' || repeat('0', 64), 1) \
         RETURNING id) \
         INSERT INTO enrichment.osv_records (id, snapshot_id, keys, modified, severity, affected) \
         SELECT 'GO-2026-0001', id, ARRAY['GO-2026-0001'], '2026-12-01T00:00:00Z', '[]', '[]' FROM s",
    )
    .execute(&mut sql)
    .await?;
    let run = exported(&["scope"], &fleet_mode)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let scope = scope_of(&run.stdout)?;
    let created: Timestamp = scope["created_at"].as_str().unwrap_or_default().parse()?;
    let latest = Timestamp::now() + second;
    assert!(
        started <= created && created <= latest,
        "created_at {created} within the test, from {started} to {latest}"
    );
    assert_eq!(scope["osv_mode"], "fleet");
    assert_eq!(scope["cve_list_base"], base);

    // The OSV query of each package in scope: the purl without qualifiers and subpath, Alpine by its
    // release; never a malformed purl or a removed artifact's package. The aliases of findings in scope.
    let generic = json!({ "package": { "purl": "pkg:generic/thing@1" } });
    let mut expected =
        [alpine_query(), generic.clone(), npm_query()].map(|query| query.to_string());
    expected.sort();
    assert_eq!(packages(&scope), expected);
    let mut ids: Vec<&str> = scope["vulnerability_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, [UNKNOWN_ID, "GO-2026-0001"]);
    // The alias that is no safe ID is left out, and a warning counts it without naming it.
    let warned = run
        .stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .any(|line| line["level"] == "WARN" && line["fields"]["dropped_ids"] == 1);
    assert!(warned, "a warning with dropped_ids 1:\n{}", run.stderr);
    // Nothing else: no registry host, qualifier, subpath or credential, in the manifest or the log.
    let settings = &store.settings;
    let hidden = [
        UNSAFE_ALIAS,
        "registry-a.example",
        "arch=",
        "distro=",
        "#sub",
        "%zz",
        "gone",
        REMOVED_ALIAS,
        ORPHAN_ALIAS,
        settings.db_password.as_str(),
        settings.s3_secret_access_key.as_str(),
    ];
    for (position, hidden) in hidden.into_iter().enumerate() {
        let found = run.stdout.contains(hidden) || run.stderr.contains(hidden);
        // NOTE: two entries are secrets, so the message gives the position and no output.
        assert!(
            !found,
            "the scope or the log holds entry {position} of the hidden list"
        );
    }

    // `--out` writes the same manifest to a file.
    let file = work.path.join("scope.json");
    let run = exported(
        &["scope", "--out", &file.display().to_string()],
        &fleet_mode,
    )?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let bytes = std::fs::read(&file)?;
    let mut written = scope_of(std::str::from_utf8(&bytes)?)?;
    written["created_at"] = scope["created_at"].clone();
    assert_eq!(written, scope);
    // To a folder that is not there: one reason line that names the file, and nothing on stdout.
    let missing = work
        .path
        .join("missing")
        .join("scope.json")
        .display()
        .to_string();
    let run = exported(&["scope", "--out", &missing], &fleet_mode)?;
    assert!(run.refused(), "{:?}\n{}", run.code, run.stderr);
    assert!(run.reason_holds(&[&missing]), "{}", run.stderr);
    assert_eq!(run.stdout, "");

    // A full mirror needs no lists.
    let full = [("ARMOURY_OSV_MODE".to_owned(), "full".to_owned())];
    let run = exported(&["scope"], &full)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let mirror = scope_of(&run.stdout)?;
    assert_eq!(mirror["osv_mode"], "full");
    // DW-165: a full mirror still names the base, so `create` carries the deltas from it.
    assert_eq!(mirror["cve_list_base"], base);
    assert_eq!(mirror["packages"], json!([]));
    assert_eq!(mirror["vulnerability_ids"], json!([]));

    // On the connected machine, with no database: `create` takes the file and asks OSV for its packages.
    let keys = KeyPair::generate(&work.folder("keys")?, "operator", &secret())?;
    let out = work.folder("out")?.join("fleet.tar");
    let args = [
        "create",
        "--key",
        &keys.private.display().to_string(),
        "--scope",
        &file.display().to_string(),
        "--out",
        &out.display().to_string(),
    ];
    let run = bundle(&work.path, &args, &sources.env(&keys)?)?;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let mut paged = npm_query();
    paged["page_token"] = json!("page-2");
    let mut asked: Vec<String> = sources
        .records
        .queries()
        .iter()
        .map(Value::to_string)
        .collect();
    asked.sort();
    let mut expected = [alpine_query(), generic, npm_query(), paged].map(|query| query.to_string());
    expected.sort();
    assert_eq!(asked, expected);
    let manifest = manifest(&entries(&std::fs::read(&out)?)?)?;
    assert_eq!(
        manifest["scope"],
        json!({ "checksum": format!("sha256:{}", sha256_hex(&bytes)), "osv_mode": "fleet",
            "cve_list_base": base })
    );
    Ok(())
}
