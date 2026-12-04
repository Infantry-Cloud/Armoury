-- Sign-in sessions (Story 1.3): the cookie holds a random ID, this table only its SHA-256.
CREATE TABLE public.sessions (
    id_hash bytea PRIMARY KEY CHECK (octet_length(id_hash) = 32),
    user_id text NOT NULL,
    username text NOT NULL,
    role text NOT NULL CHECK (role IN ('admin', 'analyst', 'auditor')),
    created_at timestamptz NOT NULL DEFAULT now(),
    last_seen_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL
);

COMMENT ON TABLE public.sessions IS 'Sign-in sessions: operational, not evidence.';
