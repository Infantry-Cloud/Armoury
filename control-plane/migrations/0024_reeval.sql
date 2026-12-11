-- Feed-delta re-evaluation (Story 4.2): the match keys of each stored SBOM, the runs that follow
-- the current Grype DB, the findings a new DB resolved and the effective evaluation of each scan.

-- The keys Grype can match an SBOM's packages on, normalised (`inventory::sbom::keys`).
CREATE TABLE inventory.sbom_match_keys (
    artifact_id uuid PRIMARY KEY REFERENCES inventory.sboms (artifact_id) ON DELETE CASCADE,
    keys text[] NOT NULL
);
COMMENT ON TABLE inventory.sbom_match_keys IS
    'SBOM match keys: not evidence; rebuildable from the stored SBOM, whose digest is in the ledger.';
CREATE INDEX sbom_match_keys_keys ON inventory.sbom_match_keys USING gin (keys);

CREATE SCHEMA reeval;
COMMENT ON SCHEMA reeval IS 'Re-evaluation: runs of stored SBOMs against each new Grype DB (Story 4.2).';

-- One run per activated DB version; unaffected scans read their evaluation from the latest evaluated one.
CREATE TABLE reeval.runs (
    version text PRIMARY KEY REFERENCES feeds.grype_databases (version),
    -- The DB the delta is from; NULL for a `full` run.
    previous_version text REFERENCES feeds.grype_databases (version),
    mode text NOT NULL CHECK (mode IN ('delta', 'full')),
    selected integer NOT NULL DEFAULT 0 CHECK (selected >= 0),
    started_at timestamptz NOT NULL,
    finished_at timestamptz,
    outcome text CHECK (outcome IN ('evaluated', 'superseded')),
    -- Selected software whose rescan did not finish against this version.
    not_reevaluated integer CHECK (not_reevaluated >= 0),
    -- The `grype db diff -o json` output, content-addressed (ARCH32).
    diff_key text CHECK (diff_key ~ '^sha256/[0-9a-f]{64}$'),
    CHECK ((mode = 'full') = (previous_version IS NULL)),
    CHECK ((finished_at IS NULL) = (outcome IS NULL)),
    CHECK (outcome IS DISTINCT FROM 'evaluated' OR not_reevaluated IS NOT NULL)
);
COMMENT ON TABLE reeval.runs IS
    'Re-evaluation runs: not evidence; each finished run is a reeval.fleet_evaluated ledger entry.';
CREATE INDEX runs_finished ON reeval.runs (finished_at DESC) WHERE outcome = 'evaluated';

-- The software a run rescans; the rest of the fleet reads the run's version once it finishes.
CREATE TABLE reeval.selected (
    version text NOT NULL REFERENCES reeval.runs (version),
    artifact_id uuid NOT NULL REFERENCES inventory.artifacts (id),
    PRIMARY KEY (version, artifact_id)
);
COMMENT ON TABLE reeval.selected IS
    'The software each re-evaluation run selected: not evidence; its rescans are scan.reevaluated entries.';

-- A finding that a new DB no longer matched: resolved by that version (FR8); append-only, and
-- `scan.reevaluated` records it in the ledger.
CREATE TABLE scan.resolved_findings (
    artifact_id uuid NOT NULL REFERENCES scan.scans (artifact_id),
    vulnerability_id text NOT NULL,
    package_id text NOT NULL,
    package_name text NOT NULL,
    package_version text NOT NULL,
    -- The DB version of the last scan that matched it.
    previous_version text NOT NULL REFERENCES feeds.grype_databases (version),
    resolved_by text NOT NULL REFERENCES feeds.grype_databases (version),
    resolved_at timestamptz NOT NULL,
    PRIMARY KEY (artifact_id, vulnerability_id, package_id, resolved_by)
);
SELECT evidence.enable_history('scan.resolved_findings'::regclass);

-- The effective evaluation of each done scan after the latest evaluated run R: its own DB and time
-- when its DB is not older than R's, when R selected it or when it was scanned after R started;
-- otherwise R's version and finish time (ARCH32 rule 1: no history version for unaffected scans).
-- NOTE: `reeval::store::select` applies the same rule with the latest started run.
CREATE VIEW scan.evaluations AS
SELECT sc.artifact_id,
    CASE WHEN r.version IS NULL OR own.built >= r.built OR sc.evaluated_at > r.started_at
        OR s.artifact_id IS NOT NULL THEN sc.db_version ELSE r.version END AS db_version,
    CASE WHEN r.version IS NULL OR own.built >= r.built OR sc.evaluated_at > r.started_at
        OR s.artifact_id IS NOT NULL THEN sc.evaluated_at ELSE r.finished_at END AS evaluated_at
FROM scan.scans sc
JOIN feeds.grype_databases own ON own.version = sc.db_version
LEFT JOIN LATERAL (SELECT run.version, run.started_at, run.finished_at, d.built
    FROM reeval.runs run JOIN feeds.grype_databases d ON d.version = run.version
    WHERE run.outcome = 'evaluated' ORDER BY run.finished_at DESC, d.built DESC LIMIT 1) r ON true
LEFT JOIN reeval.selected s ON s.version = r.version AND s.artifact_id = sc.artifact_id
WHERE sc.status = 'done';
