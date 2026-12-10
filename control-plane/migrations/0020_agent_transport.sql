-- The transport of each cluster's last heartbeat (Story 3.4): the gRPC report stream or the HTTPS
-- long-poll fallback. Rows from before this migration came over gRPC, the only transport then.
ALTER TABLE agentgw.heartbeats
    ADD COLUMN transport text NOT NULL DEFAULT 'grpc' CHECK (transport IN ('grpc', 'long_poll'));
-- Each heartbeat names its transport from now on.
ALTER TABLE agentgw.heartbeats ALTER COLUMN transport DROP DEFAULT;
