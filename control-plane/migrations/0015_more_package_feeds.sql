-- More package feeds (Story 2.7): Maven, Cargo and Go module connections and their artifacts.

-- History tables have no CHECKs (0014), so only the live tables change. Digest forms stay:
-- Maven `.jar.sha1`/`.pom.sha1` as sha1, Cargo `cksum` and the Go module zip as sha256.
ALTER TABLE inventory.connections
    DROP CONSTRAINT connections_kind_check,
    ADD CONSTRAINT connections_kind_check
        CHECK (kind IN ('registry', 'npm', 'pypi', 'maven', 'cargo', 'go'));
ALTER TABLE inventory.artifacts
    DROP CONSTRAINT artifacts_ecosystem_check,
    ADD CONSTRAINT artifacts_ecosystem_check
        CHECK (ecosystem IN ('npm', 'pypi', 'maven', 'cargo', 'go'));
