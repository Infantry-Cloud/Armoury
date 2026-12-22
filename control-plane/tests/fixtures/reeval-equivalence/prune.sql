-- a.tar.zst and b.tar.zst: the pinned Grype DBs A and B of perf/reeval/databases.json (2026-12-09 and
-- 2026-12-16) after this script. Keeps only the records of the vulnerabilities that the SBOMs of sboms.json have on DB A or on DB B.
PRAGMA foreign_keys = OFF;
DELETE FROM vulnerability_handles WHERE name NOT IN (
    'CVE-2024-6119', 'CVE-2024-6345', 'CVE-2025-24970', 'CVE-2026-111423',
    'CVE-2026-111483', 'CVE-2026-116591', 'CVE-2026-119374', 'CVE-2026-124249',
    'CVE-2026-125700', 'CVE-2026-137201', 'CVE-2026-145576', 'CVE-2026-148636',
    'CVE-2026-47242', 'CVE-2026-53613', 'CVE-2026-95519', 'CVE-2026-97047',
    'GHSA-46q3-7gv7-qmgg', 'GHSA-4g8c-wm8x-jfhw', 'GHSA-cx63-2mw6-8hw5', 'GHSA-fpmh-frq8-7rj8',
    'GHSA-rfgr-cjwv-66j6', 'GO-2026-6865', 'GO-2026-7052');
-- Only the packages that Grype matches the SBOMs on: their own name or their source package.
DELETE FROM affected_package_handles WHERE vulnerability_id NOT IN (SELECT id FROM vulnerability_handles)
    OR package_id NOT IN (SELECT id FROM packages WHERE name IN ('perl', 'util-linux', 'sqlite3', 'curl', 'rpm', 'krb5',
        'openssl', 'semver', 'net-imap', 'stdlib', 'github.com/klauspost/compress', 'io.netty:netty-handler', 'setuptools'));
DELETE FROM unaffected_package_handles WHERE vulnerability_id NOT IN (SELECT id FROM vulnerability_handles);
DELETE FROM affected_cpe_handles WHERE vulnerability_id NOT IN (SELECT id FROM vulnerability_handles);
DELETE FROM unaffected_cpe_handles WHERE vulnerability_id NOT IN (SELECT id FROM vulnerability_handles);
DELETE FROM vulnerability_aliases WHERE name NOT IN (SELECT name FROM vulnerability_handles)
    AND alias NOT IN (SELECT name FROM vulnerability_handles);
DELETE FROM packages WHERE id NOT IN (SELECT package_id FROM affected_package_handles WHERE package_id IS NOT NULL
    UNION SELECT package_id FROM unaffected_package_handles WHERE package_id IS NOT NULL);
DELETE FROM package_cpes WHERE package_id NOT IN (SELECT id FROM packages);
DELETE FROM cpes WHERE id NOT IN (SELECT cpe_id FROM affected_cpe_handles WHERE cpe_id IS NOT NULL
    UNION SELECT cpe_id FROM unaffected_cpe_handles WHERE cpe_id IS NOT NULL
    UNION SELECT cpe_id FROM package_cpes);
DELETE FROM known_exploited_vulnerability_handles WHERE cve NOT IN (SELECT name FROM vulnerability_handles);
DELETE FROM epss_handles WHERE cve NOT IN (SELECT name FROM vulnerability_handles);
DELETE FROM cwe_handles WHERE cve NOT IN (SELECT name FROM vulnerability_handles);
DELETE FROM ssvc_handles WHERE cve NOT IN (SELECT name FROM vulnerability_handles);
DELETE FROM blobs WHERE id NOT IN (
    SELECT blob_id FROM vulnerability_handles WHERE blob_id IS NOT NULL
    UNION SELECT blob_id FROM affected_package_handles WHERE blob_id IS NOT NULL
    UNION SELECT blob_id FROM unaffected_package_handles WHERE blob_id IS NOT NULL
    UNION SELECT blob_id FROM affected_cpe_handles WHERE blob_id IS NOT NULL
    UNION SELECT blob_id FROM unaffected_cpe_handles WHERE blob_id IS NOT NULL
    UNION SELECT blob_id FROM known_exploited_vulnerability_handles WHERE blob_id IS NOT NULL);
DELETE FROM sqlite_stat1;
DELETE FROM sqlite_stat4;
VACUUM;
