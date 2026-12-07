-- OCI artifacts beyond container images (Story 2.8): their media type, and the `unsupported` SBOM.

-- History tables have no CHECKs (0014), so only the live tables change; history gets the column.
ALTER TABLE inventory.artifacts
    DROP CONSTRAINT artifacts_artifact_type_check,
    ADD CONSTRAINT artifacts_artifact_type_check
        CHECK (artifact_type IN ('image', 'package', 'oci_artifact')),
    -- NULL for a package, and for an image whose manifest was not read (before 2.8, or unreadable).
    ADD COLUMN media_type text CHECK (media_type <> ''),
    ADD CONSTRAINT artifacts_oci_artifact_check
        CHECK (artifact_type <> 'oci_artifact' OR media_type IS NOT NULL),
    ADD CONSTRAINT artifacts_package_media_type_check
        CHECK (artifact_type <> 'package' OR media_type IS NULL),
    DROP CONSTRAINT artifacts_image_digest_check,
    ADD CONSTRAINT artifacts_image_digest_check
        CHECK (artifact_type = 'package' OR digest ~ '^sha256:');
ALTER TABLE inventory.artifacts_history ADD COLUMN media_type text;

-- `unsupported`: Syft cannot catalogue the artifact's type; a coverage gap, never retried.
-- `sboms_check1` is 0010's reason CHECK (the second unnamed table CHECK).
ALTER TABLE inventory.sboms
    DROP CONSTRAINT sboms_status_check,
    ADD CONSTRAINT sboms_status_check CHECK (status IN ('done', 'sbom_failed', 'unsupported')),
    DROP CONSTRAINT sboms_check1,
    ADD CONSTRAINT sboms_reason_check CHECK (status NOT IN ('sbom_failed', 'unsupported')
        OR (failure_reason IS NOT NULL AND failed_at IS NOT NULL));
