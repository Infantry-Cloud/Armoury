-- CVE List v5 and OSV records (Story 4.4): each record keeps the snapshot that last wrote its content,
-- and its history keeps every earlier version, so a correction supersedes and stays explainable.

ALTER TABLE enrichment.snapshots DROP CONSTRAINT snapshots_source_check,
    ADD CONSTRAINT snapshots_source_check CHECK (source IN ('kev', 'epss', 'cve_list', 'osv'));
-- A CVE List delta advances the version even when it holds no record.
ALTER TABLE enrichment.snapshots DROP CONSTRAINT snapshots_entries_check,
    ADD CONSTRAINT snapshots_entries_check CHECK (entries > 0 OR source = 'cve_list');
-- Two daily deltas can be the same bytes (no record), so the version is part of the key.
ALTER TABLE enrichment.snapshots DROP CONSTRAINT snapshots_source_checksum_key,
    ADD CONSTRAINT snapshots_source_version_checksum_key UNIQUE (source, version, checksum);
COMMENT ON SCHEMA enrichment IS
    'Enrichment: KEV and EPSS snapshots, CVE List and OSV records that issues join on any alias (Stories 4.3, 4.4).';

-- The CVE List v5 record of each CVE ID: its CNA container's description, CVSS and affected data.
CREATE TABLE enrichment.cve_records (
    cve_id text PRIMARY KEY CHECK (cve_id ~ '^CVE-[0-9]{4}-[0-9]{4,}$'),
    -- The snapshot that wrote this content.
    snapshot_id bigint NOT NULL REFERENCES enrichment.snapshots (id),
    state text NOT NULL CHECK (state IN ('PUBLISHED', 'REJECTED')),
    -- `assignerShortName`, else `assignerOrgId`.
    assigner text,
    date_updated timestamptz,
    -- The CNA's first English description.
    description text,
    -- Each CNA `cvssV*` metric as {version, vector, base_score}.
    cvss jsonb NOT NULL CHECK (jsonb_typeof(cvss) = 'array'),
    -- The CNA `affected` array as given; NULL when the record has none.
    affected jsonb CHECK (affected IS NULL OR jsonb_typeof(affected) = 'array')
);
SELECT evidence.enable_history('enrichment.cve_records'::regclass);
CREATE INDEX cve_records_snapshot ON enrichment.cve_records (snapshot_id);

-- The OSV record of each OSV ID; it joins an issue on any of its keys.
CREATE TABLE enrichment.osv_records (
    id text PRIMARY KEY CHECK (id <> ''),
    snapshot_id bigint NOT NULL REFERENCES enrichment.snapshots (id),
    -- The ID, its `aliases` and its `upstream` IDs, sorted.
    keys text[] NOT NULL CHECK (id = ANY (keys)),
    modified timestamptz NOT NULL,
    summary text,
    details text,
    -- `severity[]` as {type, score}.
    severity jsonb NOT NULL CHECK (jsonb_typeof(severity) = 'array'),
    -- `affected[]` as {package, ranges}, without the `versions` lists.
    affected jsonb NOT NULL CHECK (jsonb_typeof(affected) = 'array')
);
SELECT evidence.enable_history('enrichment.osv_records'::regclass);
CREATE INDEX osv_records_keys ON enrichment.osv_records USING gin (keys);
CREATE INDEX osv_records_snapshot ON enrichment.osv_records (snapshot_id);
