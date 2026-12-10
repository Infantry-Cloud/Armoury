-- Scheduled Grype DB updates (Story 4.1): Armoury downloads each DB archive itself, so each row
-- records the archive's checksum and when it was retrieved.

-- Rows recorded before Story 4.1 have neither; `source` was the listing URL that Grype reported,
-- and from Story 4.1 on it is the archive URL that Armoury downloaded.
-- History copies by column name (0007), so both tables get each column; history has no CHECKs (0014).
ALTER TABLE feeds.grype_databases
    ADD COLUMN checksum text CHECK (checksum ~ '^sha256:[0-9a-f]{64}$'),
    ADD COLUMN retrieved_at timestamptz;
ALTER TABLE feeds.grype_databases_history ADD COLUMN checksum text, ADD COLUMN retrieved_at timestamptz;
COMMENT ON COLUMN feeds.grype_databases.source IS
    'The archive URL Armoury downloaded (Story 4.1); the listing URL Grype reported before.';
