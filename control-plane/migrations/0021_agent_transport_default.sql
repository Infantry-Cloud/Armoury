-- Story 3.4 review: during an upgrade the previous binary still writes heartbeats without a transport
-- (the hook migrates before the new Pod serves, and a rollback runs it again), so the column keeps
-- 'grpc', the only transport of that binary, as its default.
ALTER TABLE agentgw.heartbeats ALTER COLUMN transport SET DEFAULT 'grpc';
