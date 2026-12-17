-- Offline bundle imports (Story 4.6): one row per activated bundle, written in the import's transaction
-- with its `feed.bundle.imported` entry. Rows are never changed; posture reads the newest.

CREATE TABLE feeds.bundle_imports (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- `sha256:<hex>` of the bundle's `manifest.json` bytes.
    manifest_digest text NOT NULL CHECK (manifest_digest ~ '^sha256:[0-9a-f]{64}$'),
    -- The manifest's `created_at` and `created_by`: the bundle's age, not the import's.
    created_at timestamptz NOT NULL,
    created_by text NOT NULL CHECK (created_by <> ''),
    -- `user:<id>` of the admin who imported it.
    imported_by text NOT NULL CHECK (imported_by <> ''),
    imported_at timestamptz NOT NULL DEFAULT now(),
    -- Each component's name, version and outcome (`activated` or `unchanged`), in manifest order.
    components jsonb NOT NULL CHECK (jsonb_typeof(components) = 'array')
);
CREATE INDEX bundle_imports_newest ON feeds.bundle_imports (created_at DESC);
COMMENT ON TABLE feeds.bundle_imports IS
    'Bundle imports: not evidence; each import''s manifest digest is in its feed.bundle.imported entry.';
