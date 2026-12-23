-- Since Story 4.15 a run re-checks every stored SBOM in scope, so a scan that a `full` run did not select
-- was out of scope: it keeps its own DB and time. Only a run of the earlier `delta` mode speaks for the
-- software that it left out as unaffected.
CREATE OR REPLACE VIEW scan.evaluations AS
SELECT sc.artifact_id,
    CASE WHEN r.version IS NULL OR r.mode = 'full' OR own.built >= r.built OR sc.evaluated_at > r.started_at
        OR s.artifact_id IS NOT NULL THEN sc.db_version ELSE r.version END AS db_version,
    CASE WHEN r.version IS NULL OR r.mode = 'full' OR own.built >= r.built OR sc.evaluated_at > r.started_at
        OR s.artifact_id IS NOT NULL THEN sc.evaluated_at ELSE r.finished_at END AS evaluated_at
FROM scan.scans sc
JOIN feeds.grype_databases own ON own.version = sc.db_version
LEFT JOIN LATERAL (SELECT run.version, run.mode, run.started_at, run.finished_at, d.built
    FROM reeval.runs run JOIN feeds.grype_databases d ON d.version = run.version
    WHERE run.outcome = 'evaluated' ORDER BY run.finished_at DESC, d.built DESC LIMIT 1) r ON true
LEFT JOIN reeval.selected s ON s.version = r.version AND s.artifact_id = sc.artifact_id
WHERE sc.status = 'done';
