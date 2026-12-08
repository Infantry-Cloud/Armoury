-- Agent enrollment and mTLS identity (Story 3.1): clusters, their single-use tokens and the CA.
CREATE SCHEMA agentgw;
COMMENT ON SCHEMA agentgw IS 'Agent gateway: clusters, enrollment tokens and the agent CA (Story 3.1).';

-- A revocation or a new enrollment raises `generation`, so every earlier certificate is refused.
CREATE TABLE agentgw.clusters (
    id uuid PRIMARY KEY,
    name text NOT NULL UNIQUE CHECK (name <> '' AND char_length(name) <= 63),
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'enrolled', 'revoked')),
    generation bigint NOT NULL DEFAULT 0 CHECK (generation >= 0),
    created_by text NOT NULL CHECK (created_by <> ''),
    created_at timestamptz NOT NULL DEFAULT now(),
    revoked_at timestamptz,
    CHECK ((state = 'revoked') = (revoked_at IS NOT NULL))
);
SELECT evidence.enable_history('agentgw.clusters'::regclass);

-- Only the SHA-256 of the token's random part; the token itself is shown one time and never stored.
CREATE TABLE agentgw.enrollment_tokens (
    hash bytea PRIMARY KEY CHECK (octet_length(hash) = 32),
    cluster_id uuid NOT NULL REFERENCES agentgw.clusters (id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL,
    consumed_at timestamptz
);
CREATE INDEX enrollment_tokens_cluster ON agentgw.enrollment_tokens (cluster_id);
COMMENT ON TABLE agentgw.enrollment_tokens IS
    'Enrollment token hashes: operational, not evidence; never copied to history.';

-- The built-in CA: its certificate, and its key sealed under the master key (AAD: the row ID).
CREATE TABLE agentgw.authority (
    id uuid PRIMARY KEY,
    certificate bytea NOT NULL,
    key_id text NOT NULL CHECK (key_id ~ '^[0-9a-f]{16}$'),
    wrapped_key bytea NOT NULL,
    ciphertext bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
COMMENT ON TABLE agentgw.authority IS
    'Agent CA (sealed key only): operational, not evidence; never copied to history.';
