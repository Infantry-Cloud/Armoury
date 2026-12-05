-- One SBOM per artifact, made centrally with Syft, and its indexed packages (Story 2.3).

CREATE TABLE inventory.sboms (
    artifact_id uuid PRIMARY KEY REFERENCES inventory.artifacts (id),
    status text NOT NULL CHECK (status IN ('done', 'sbom_failed')),
    -- The content-addressed object (ARCH32) and the same digest as the ledger records it.
    object_key text CHECK (object_key ~ '^sha256/[0-9a-f]{64}$'),
    sbom_digest text CHECK (sbom_digest ~ '^sha256:[0-9a-f]{64}$'),
    syft_version text CHECK (syft_version <> ''),
    package_count integer CHECK (package_count >= 0),
    failure_reason text,
    failed_at timestamptz,
    generated_at timestamptz,
    CHECK (status <> 'done' OR (object_key IS NOT NULL AND sbom_digest IS NOT NULL
        AND syft_version IS NOT NULL AND package_count IS NOT NULL AND generated_at IS NOT NULL
        AND failure_reason IS NULL AND failed_at IS NULL)),
    CHECK (status <> 'sbom_failed' OR (failure_reason IS NOT NULL AND failed_at IS NOT NULL)),
    CHECK (object_key IS NULL OR substr(object_key, 8) = substr(sbom_digest, 8))
);
SELECT evidence.enable_history('inventory.sboms'::regclass);

CREATE TABLE inventory.sbom_packages (
    artifact_id uuid NOT NULL REFERENCES inventory.sboms (artifact_id) ON DELETE CASCADE,
    name text NOT NULL CHECK (name <> ''),
    version text NOT NULL,
    package_type text NOT NULL,
    purl text
);
COMMENT ON TABLE inventory.sbom_packages IS
    'SBOM package index: not evidence; rebuildable from the stored SBOM, whose digest is in the ledger.';
CREATE INDEX sbom_packages_artifact ON inventory.sbom_packages (artifact_id);
CREATE INDEX sbom_packages_name ON inventory.sbom_packages (name);
CREATE INDEX sbom_packages_purl ON inventory.sbom_packages (purl);
