-- Running inventory (Story 3.2): each cluster's running containers as its agent reports them, and
-- the time of its last heartbeat. Rows are never deleted: a container that stops gets `ended_at`.

-- One row per sighting of a container; a container that runs again opens a new row.
CREATE TABLE agentgw.containers (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    cluster_id uuid NOT NULL REFERENCES agentgw.clusters (id),
    pod_uid text NOT NULL CHECK (pod_uid <> ''),
    namespace text NOT NULL,
    workload_kind text NOT NULL,
    workload_name text NOT NULL,
    pod text NOT NULL,
    container text NOT NULL,
    image text NOT NULL,
    -- NULL exactly when the runtime gave no digest (`unresolved`).
    digest text CHECK (digest ~ '^sha256:[0-9a-f]{64}$'),
    unresolved boolean NOT NULL,
    first_seen_at timestamptz NOT NULL DEFAULT now(),
    ended_at timestamptz,
    CHECK (unresolved = (digest IS NULL)),
    CHECK (ended_at IS NULL OR ended_at >= first_seen_at)
);
-- One open row per container of a pod; ended rows keep their interval.
CREATE UNIQUE INDEX containers_open ON agentgw.containers (cluster_id, pod_uid, container)
    WHERE ended_at IS NULL;
-- The keyset order of `listClusterContainers`.
CREATE INDEX containers_listed ON agentgw.containers (cluster_id, namespace, pod, container, id)
    WHERE ended_at IS NULL;
COMMENT ON TABLE agentgw.containers IS
    'Running inventory from cluster agents: operational, not evidence; re-derived from each snapshot.';

CREATE TABLE agentgw.heartbeats (
    cluster_id uuid PRIMARY KEY REFERENCES agentgw.clusters (id),
    last_heartbeat_at timestamptz NOT NULL
);
COMMENT ON TABLE agentgw.heartbeats IS
    'The last heartbeat of each cluster agent: operational, not evidence.';
