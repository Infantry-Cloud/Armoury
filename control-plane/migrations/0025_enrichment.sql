-- KEV and EPSS enrichment (Story 4.3): each validated document is a snapshot with its source,
-- version and retrieval time, and its entries; findings keep the CVSS of their Grype records.

CREATE SCHEMA enrichment;
COMMENT ON SCHEMA enrichment IS 'Enrichment: KEV and EPSS snapshots that issues join on any alias (Story 4.3).';

-- One row per activated document; the current snapshot of a source is its newest row. Rows stay forever.
CREATE TABLE enrichment.snapshots (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    source text NOT NULL CHECK (source IN ('kev', 'epss')),
    -- KEV `catalogVersion`; EPSS the date of its `score_date`.
    version text NOT NULL CHECK (version <> ''),
    -- KEV `dateReleased`; EPSS `score_date`.
    published timestamptz NOT NULL,
    retrieved_at timestamptz NOT NULL,
    -- The SHA-256 of the document as downloaded.
    checksum text NOT NULL CHECK (checksum ~ '^sha256:[0-9a-f]{64}$'),
    entries integer NOT NULL CHECK (entries > 0),
    UNIQUE (source, checksum)
);
SELECT evidence.enable_history('enrichment.snapshots'::regclass);
CREATE INDEX snapshots_current ON enrichment.snapshots (source, id DESC);

-- The entries of the current KEV snapshot; activation deletes the older snapshot's.
CREATE TABLE enrichment.kev (
    snapshot_id bigint NOT NULL REFERENCES enrichment.snapshots (id),
    cve_id text NOT NULL CHECK (cve_id ~ '^CVE-[0-9]{4}-[0-9]{4,}$'),
    date_added date NOT NULL,
    PRIMARY KEY (snapshot_id, cve_id)
);
COMMENT ON TABLE enrichment.kev IS
    'KEV entries: not evidence; each snapshot''s checksum is in its enrichment.kev.activated entry.';

-- The entries of the current EPSS snapshot; activation deletes the older snapshot's.
CREATE TABLE enrichment.epss (
    snapshot_id bigint NOT NULL REFERENCES enrichment.snapshots (id),
    cve_id text NOT NULL CHECK (cve_id ~ '^CVE-[0-9]{4}-[0-9]{4,}$'),
    value numeric NOT NULL CHECK (value >= 0 AND value <= 1),
    PRIMARY KEY (snapshot_id, cve_id)
);
COMMENT ON TABLE enrichment.epss IS
    'EPSS entries: not evidence; each snapshot''s checksum is in its enrichment.epss.activated entry.';

-- Each `cvss[]` entry of the finding's Grype records; NULL: scanned before Story 4.3.
-- History copies by column name (0007), so both tables get the column.
ALTER TABLE scan.findings ADD COLUMN cvss jsonb CHECK (cvss IS NULL OR jsonb_typeof(cvss) = 'array');
ALTER TABLE scan.findings_history ADD COLUMN cvss jsonb;
