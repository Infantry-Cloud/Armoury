-- Package feed connections (Story 2.6): a connection kind, package artifacts and SBOM caveats.

-- The kind never changes after a save; history copies by column name, so both tables get it (0007).
ALTER TABLE inventory.connections ADD COLUMN kind text NOT NULL DEFAULT 'registry'
    CHECK (kind IN ('registry', 'npm', 'pypi'));
ALTER TABLE inventory.connections_history ADD COLUMN kind text NOT NULL DEFAULT 'registry';

-- A package version is one artifact: the package name is its repository and the feed checksum of
-- its archive its digest (npm `integrity` sha512, else `shasum` sha1; PyPI sha256).
ALTER TABLE inventory.artifacts
    DROP CONSTRAINT artifacts_artifact_type_check,
    ADD CONSTRAINT artifacts_artifact_type_check CHECK (artifact_type IN ('image', 'package')),
    DROP CONSTRAINT artifacts_digest_check,
    ADD CONSTRAINT artifacts_digest_check
        CHECK (digest ~ '^(sha256:[0-9a-f]{64}|sha512:[0-9a-f]{128}|sha1:[0-9a-f]{40})$'),
    ADD CONSTRAINT artifacts_image_digest_check
        CHECK (artifact_type <> 'image' OR digest ~ '^sha256:'),
    ADD COLUMN ecosystem text CHECK (ecosystem IN ('npm', 'pypi')),
    ADD COLUMN version text CHECK (version <> ''),
    ADD CONSTRAINT artifacts_package_check
        CHECK ((artifact_type = 'package') = (ecosystem IS NOT NULL AND version IS NOT NULL));
ALTER TABLE inventory.artifacts_history ADD COLUMN ecosystem text, ADD COLUMN version text;

-- Why an SBOM is partial, for example `no_lock_file`: its dependency versions are not exact.
ALTER TABLE inventory.sboms ADD COLUMN caveats text[] NOT NULL DEFAULT '{}';
ALTER TABLE inventory.sboms_history ADD COLUMN caveats text[] NOT NULL DEFAULT '{}';
