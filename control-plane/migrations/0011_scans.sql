-- The Grype databases that `feeds` activated, and one Grype scan with its findings per stored SBOM (Story 2.4).
CREATE SCHEMA feeds;
COMMENT ON SCHEMA feeds IS 'Feeds: the vulnerability databases that scans use (Story 2.4).';

-- One row per activated DB folder (`<feeds-dir>/grype/<version>/`); Armoury never reads the DB itself.
CREATE TABLE feeds.grype_databases (
    -- `<schemaVersion>_<built>` from `grype db status`, for example `v6.1.10_2026-12-05T06:20:24Z`.
    version text PRIMARY KEY CHECK (version ~ '^v[0-9]+\.[0-9]+\.[0-9]+_[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+Z$'),
    schema_version text NOT NULL CHECK (schema_version <> ''),
    built timestamptz NOT NULL,
    -- The listing URL that Grype downloaded it from.
    source text NOT NULL CHECK (source <> ''),
    activated_at timestamptz NOT NULL
);
SELECT evidence.enable_history('feeds.grype_databases'::regclass);

CREATE SCHEMA scan;
COMMENT ON SCHEMA scan IS 'Scan: Grype scans of stored SBOMs and their findings (Story 2.4).';

CREATE TABLE scan.scans (
    artifact_id uuid PRIMARY KEY REFERENCES inventory.artifacts (id),
    status text NOT NULL CHECK (status IN ('done', 'no_database', 'scan_failed')),
    sbom_digest text CHECK (sbom_digest ~ '^sha256:[0-9a-f]{64}$'),
    grype_version text CHECK (grype_version <> ''),
    db_version text CHECK (db_version <> ''),
    finding_count integer CHECK (finding_count >= 0),
    -- Grype's whole output, content-addressed (ARCH32).
    output_key text CHECK (output_key ~ '^sha256/[0-9a-f]{64}$'),
    -- The last evaluation of every finding of this artifact (FR6, FR8).
    evaluated_at timestamptz,
    failure_reason text,
    failed_at timestamptz,
    CHECK (status <> 'done' OR (sbom_digest IS NOT NULL AND grype_version IS NOT NULL
        AND db_version IS NOT NULL AND finding_count IS NOT NULL AND output_key IS NOT NULL
        AND evaluated_at IS NOT NULL AND failure_reason IS NULL AND failed_at IS NULL)),
    CHECK (status = 'done' OR (failure_reason IS NOT NULL AND failed_at IS NOT NULL))
);
SELECT evidence.enable_history('scan.scans'::regclass);

-- One match on one artifact; the key ID is Grype's `--by-cve` ID (architecture "Aliases, key ID and severity").
CREATE TABLE scan.findings (
    artifact_id uuid NOT NULL REFERENCES scan.scans (artifact_id),
    -- The package's ID in the SBOM.
    package_id text NOT NULL CHECK (package_id <> ''),
    vulnerability_id text NOT NULL CHECK (vulnerability_id <> ''),
    -- The key ID and every related ID, sorted and without duplicates.
    aliases text[] NOT NULL CHECK (vulnerability_id = ANY (aliases)),
    severity text NOT NULL CHECK (severity IN ('critical', 'high', 'medium', 'low', 'negligible', 'unrated')),
    -- The record whose severity this is; NULL when no record is rated.
    severity_source text,
    description text,
    package_name text NOT NULL,
    package_version text NOT NULL,
    package_type text NOT NULL,
    purl text,
    fix_state text NOT NULL,
    fix_versions text[] NOT NULL,
    PRIMARY KEY (artifact_id, vulnerability_id, package_id),
    CHECK (severity = 'unrated' OR severity_source IS NOT NULL)
);
SELECT evidence.enable_history('scan.findings'::regclass);
CREATE INDEX findings_aliases ON scan.findings USING gin (aliases);
CREATE INDEX findings_vulnerability_purl ON scan.findings (vulnerability_id, purl);
