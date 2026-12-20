-- OSV findings (Story 4.13): each finding's source, the package keys that find an artifact's candidate
-- OSV records, and the passes that evaluate the fleet after each OSV snapshot or mode change.

-- `grype_db`: a Grype scan wrote it (every row before this story); `osv`: the local OSV range evaluation.
-- History copies by column name (0007), so both tables get the column.
ALTER TABLE scan.findings ADD COLUMN source text NOT NULL DEFAULT 'grype_db'
    CHECK (source IN ('grype_db', 'osv'));
ALTER TABLE scan.findings_history ADD COLUMN source text;
CREATE INDEX findings_artifact_source ON scan.findings (artifact_id, source);

-- `<ecosystem>:<name>` of each `affected[]` package, lower-cased with `[-_.]+` as `-`: a coarse
-- prefilter that `scan::osv` repeats exactly, then checks each candidate by its own name rules.
CREATE FUNCTION enrichment.osv_package_keys(affected jsonb) RETURNS text[]
LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE AS $$
    SELECT coalesce(array_agg(DISTINCT lower(e->'package'->>'ecosystem') || ':'
        || regexp_replace(lower(e->'package'->>'name'), '[-_.]+', '-', 'g')), '{}')
    FROM jsonb_array_elements(affected) AS e
    WHERE e->'package'->>'ecosystem' IS NOT NULL AND e->'package'->>'name' IS NOT NULL
$$;
CREATE INDEX osv_records_package_keys ON enrichment.osv_records
    USING gin (enrichment.osv_package_keys(affected));

-- One pass of the OSV follower over the artifacts in scope, for one OSV snapshot and mode.
CREATE TABLE scan.osv_runs (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    snapshot_id bigint NOT NULL REFERENCES enrichment.snapshots (id),
    mode text NOT NULL CHECK (mode IN ('ids', 'fleet', 'full')),
    started_at timestamptz NOT NULL,
    finished_at timestamptz,
    artifacts integer CHECK (artifacts >= 0),
    added integer CHECK (added >= 0),
    removed integer CHECK (removed >= 0),
    -- Candidate (package, record) pairs whose ecosystem, range type, version or bound v1 does not evaluate.
    not_evaluated integer CHECK (not_evaluated >= 0),
    CHECK ((finished_at IS NULL) = (artifacts IS NULL) AND (finished_at IS NULL) = (added IS NULL)
        AND (finished_at IS NULL) = (removed IS NULL) AND (finished_at IS NULL) = (not_evaluated IS NULL))
);
COMMENT ON TABLE scan.osv_runs IS
    'OSV evaluation passes: not evidence; each finished pass is a scan.osv_fleet_evaluated ledger entry.';
CREATE INDEX osv_runs_finished ON scan.osv_runs (snapshot_id, mode) WHERE finished_at IS NOT NULL;
