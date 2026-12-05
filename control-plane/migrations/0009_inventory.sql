-- Registry connections, their encrypted credentials, enumeration progress and artifacts (Story 2.2).
CREATE SCHEMA inventory;
COMMENT ON SCHEMA inventory IS 'Inventory: registry connections and the artifacts they enumerate (Story 2.2).';

CREATE TABLE inventory.connections (
    id uuid PRIMARY KEY,
    url text NOT NULL CHECK (url ~ '^https?://'),
    auth_type text NOT NULL CHECK (auth_type IN ('anonymous', 'basic', 'aws', 'google')),
    discovery_mode text NOT NULL CHECK (discovery_mode IN ('catalog', 'provider', 'repository_list')),
    provider text CHECK (provider IN ('ecr', 'artifact_registry', 'docker_hub')),
    repositories text[] NOT NULL DEFAULT '{}',
    created_by text NOT NULL CHECK (created_by <> ''),
    created_at timestamptz NOT NULL DEFAULT now(),
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'ok', 'failing')),
    last_success_at timestamptz,
    last_error_code text CHECK (last_error_code IN ('unreachable', 'unauthorized', 'no_catalog',
        'not_found', 'provider_error', 'credentials_unreadable', 'invalid_response')),
    last_error_message text,
    last_error_at timestamptz,
    next_retry_at timestamptz,
    CHECK ((last_error_code IS NULL) = (last_error_at IS NULL))
);
-- NOTE: no generated column and not partitioned, the two limits of enable_history (DW-77).
SELECT evidence.enable_history('inventory.connections'::regclass);

-- Envelope encryption (ARCH17): the data key wrapped under the master key `key_id`; AAD is the ID.
CREATE TABLE inventory.connection_credentials (
    connection_id uuid PRIMARY KEY REFERENCES inventory.connections (id) ON DELETE CASCADE,
    key_id text NOT NULL CHECK (key_id ~ '^[0-9a-f]{16}$'),
    wrapped_key bytea NOT NULL,
    ciphertext bytea NOT NULL
);
COMMENT ON TABLE inventory.connection_credentials IS
    'Connection credentials (ciphertext only): operational, not evidence; never copied to history.';

-- The last committed page of a running enumeration, so a stopped job resumes there.
CREATE TABLE inventory.enumeration_progress (
    connection_id uuid PRIMARY KEY REFERENCES inventory.connections (id) ON DELETE CASCADE,
    cursor text NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);
COMMENT ON TABLE inventory.enumeration_progress IS 'Enumeration cursors: operational, not evidence.';

CREATE TABLE inventory.artifacts (
    id uuid PRIMARY KEY,
    -- A deleted connection keeps its artifacts, without a connection.
    connection_id uuid REFERENCES inventory.connections (id) ON DELETE SET NULL,
    artifact_type text NOT NULL CHECK (artifact_type IN ('image')),
    repository text NOT NULL CHECK (repository <> ''),
    digest text NOT NULL CHECK (digest ~ '^sha256:[0-9a-f]{64}$'),
    tags text[] NOT NULL DEFAULT '{}',
    discovered_at timestamptz NOT NULL,
    UNIQUE (connection_id, repository, digest)
);
SELECT evidence.enable_history('inventory.artifacts'::regclass);
