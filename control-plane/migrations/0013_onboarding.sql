-- Continuous onboarding (Story 2.5): digests no longer present, enumeration runs and the pipeline backlog.

-- When an enumeration found the digest gone; NULL while present. History copies by column name (0007).
ALTER TABLE inventory.artifacts ADD COLUMN removed_at timestamptz;
ALTER TABLE inventory.artifacts_history ADD COLUMN removed_at timestamptz;

-- The run that a stored cursor belongs to; a cursor without one restarts from the first page.
ALTER TABLE inventory.enumeration_progress ADD COLUMN run uuid;

-- The repositories with images that a run saw; a finished run removes the artifacts of the others.
CREATE TABLE inventory.repository_visits (
    connection_id uuid NOT NULL REFERENCES inventory.connections (id) ON DELETE CASCADE,
    run uuid NOT NULL,
    repository text NOT NULL CHECK (repository <> ''),
    PRIMARY KEY (connection_id, run, repository)
);
COMMENT ON TABLE inventory.repository_visits IS
    'Repositories that each enumeration run saw with images: operational, not evidence.';

-- The work per stage and a completion estimate, for posture (Story 2.9) and metrics (Epic 8).
-- NOTE: a string body records no dependency on river.river_job, so River's own migrations can still
-- alter its columns (a view or a BEGIN ATOMIC body would block them).
-- ponytail: the estimate is the last 15 min's rate, naive; Story 2.13 checks it against ±25 %.
CREATE FUNCTION scan.backlog()
RETURNS TABLE (stage text, queued bigint, running bigint, failed bigint, completed_recently bigint,
    estimate interval, pipeline_estimate interval)
LANGUAGE sql STABLE SET search_path = pg_catalog, pg_temp AS $$
WITH stages (stage, kind, position) AS (
    VALUES ('enumeration', 'inventory.enumerate', 1), ('sbom', 'inventory.sbom', 2),
        ('scan', 'scan.artifact', 3)
), counts AS (
    SELECT s.stage, s.position,
        count(j.id) FILTER (WHERE j.state IN ('available', 'pending', 'scheduled')) AS queued,
        count(j.id) FILTER (WHERE j.state = 'running') AS running,
        count(j.id) FILTER (WHERE j.state = 'retryable') AS failed,
        count(j.id) FILTER (WHERE j.state = 'completed') AS completed_recently,
        -- The rate's window: from the earliest attempt of those completions, at most 15 min.
        extract(epoch FROM least(now() - min(j.attempted_at) FILTER (WHERE j.state = 'completed'),
            interval '15 minutes'))::float8 AS window_seconds
    FROM stages s
    LEFT JOIN river.river_job j ON j.kind = s.kind
        AND (j.state IN ('available', 'pending', 'scheduled', 'running', 'retryable')
            OR (j.state = 'completed' AND j.finalized_at > now() - interval '15 minutes'))
    GROUP BY s.stage, s.position
), remaining AS (
    -- Each SBOM leads to a scan; enumeration finds work of unknown size, so it has no estimate.
    SELECT c.*, CASE c.stage
            WHEN 'sbom' THEN c.queued + c.running
            WHEN 'scan' THEN c.queued + c.running
                + (SELECT b.queued + b.running FROM counts b WHERE b.stage = 'sbom')
        END AS work
    FROM counts c
), estimates AS (
    SELECT r.*, CASE
            WHEN r.work IS NULL THEN NULL
            WHEN r.work = 0 THEN interval '0'
            WHEN r.completed_recently = 0 THEN NULL
            ELSE make_interval(secs => r.work * r.window_seconds / r.completed_recently)
        END AS estimate
    FROM remaining r
)
SELECT e.stage, e.queued, e.running, e.failed, e.completed_recently, e.estimate,
    CASE WHEN count(e.estimate) FILTER (WHERE e.stage IN ('sbom', 'scan')) OVER () = 2
        THEN max(e.estimate) FILTER (WHERE e.stage IN ('sbom', 'scan')) OVER ()
    END AS pipeline_estimate
FROM estimates e
ORDER BY e.position
$$;
REVOKE EXECUTE ON FUNCTION scan.backlog() FROM PUBLIC;
