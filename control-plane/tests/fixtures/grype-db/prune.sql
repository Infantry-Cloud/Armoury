-- Keeps only the GitHub and NVD records of the five known-vulnerable test packages.
PRAGMA foreign_keys = OFF;
DELETE FROM vulnerability_handles WHERE NOT (provider_id IN ('github', 'nvd') AND name IN (
    'GHSA-jfh8-c2jp-5v3q', 'CVE-2021-44228',
    'GHSA-35jh-r3h4-6jhm', 'CVE-2021-23337',
    'GHSA-9wx4-h78v-vm56', 'CVE-2024-35195',
    'GHSA-wcg3-cvx6-7396', 'CVE-2020-26235',
    'GHSA-ppp9-7jff-5vj2', 'CVE-2021-38561'));
DELETE FROM affected_package_handles WHERE vulnerability_id NOT IN (SELECT id FROM vulnerability_handles);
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
