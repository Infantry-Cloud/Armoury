-- Shipped-vs-running reconciliation (Story 3.5): running rows link to artifacts by digest at query
-- time, never through a stored link, so both sides of the join get a digest index.

-- The match of each running row and the locations of one artifact, ended rows included.
CREATE INDEX containers_digest ON agentgw.containers (digest) WHERE digest IS NOT NULL;
-- The artifacts that a running digest matches.
CREATE INDEX artifacts_digest ON inventory.artifacts (digest);
