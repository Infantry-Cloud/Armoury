-- Artifact signature verification (Story 4.10): the fleet-wide signature policy, one row per version,
-- and the current signature check of each artifact; both keep their versions in history.

-- Append-only: each change, from Settings or a changed Helm list at start, is the next version.
CREATE TABLE inventory.signature_policies (
    version bigint PRIMARY KEY CHECK (version > 0),
    source text NOT NULL CHECK (source IN ('settings', 'helm')),
    -- The full signer list of this version, in its order: `{kind: key, public_key, fingerprint}` or
    -- `{kind: keyless, issuer, subject}`.
    signers jsonb NOT NULL CHECK (jsonb_typeof(signers) = 'array'),
    changed_at timestamptz NOT NULL,
    -- The user name of the admin who saved it; NULL for a Helm version.
    changed_by text CHECK (changed_by <> ''),
    CHECK ((source = 'helm') = (changed_by IS NULL))
);
SELECT evidence.enable_history('inventory.signature_policies'::regclass);

-- The newest check of each artifact; `artifact.signature_checked` records each one in the ledger.
CREATE TABLE inventory.signature_checks (
    artifact_id uuid PRIMARY KEY REFERENCES inventory.artifacts (id),
    state text NOT NULL CHECK (state IN ('verified', 'not_signed', 'untrusted', 'failed')),
    -- A key's `sha256:` fingerprint, or `<subject> (<issuer>)`; only for `verified`.
    signer text CHECK (signer <> ''),
    policy_version bigint NOT NULL REFERENCES inventory.signature_policies (version),
    cosign_version text NOT NULL CHECK (cosign_version <> ''),
    checked_at timestamptz NOT NULL,
    reason text CHECK (reason <> ''),
    CHECK ((state = 'verified') = (signer IS NOT NULL)),
    CHECK ((state = 'failed') = (reason IS NOT NULL))
);
SELECT evidence.enable_history('inventory.signature_checks'::regclass);
