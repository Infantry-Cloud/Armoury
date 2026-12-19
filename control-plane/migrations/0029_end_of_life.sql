-- End-of-life data (Story 4.9): the endoflife.date release cycles of each covered package purl;
-- packages join them at read time, so nothing is stored per package.

ALTER TABLE enrichment.snapshots DROP CONSTRAINT snapshots_source_check,
    ADD CONSTRAINT snapshots_source_check
        CHECK (source IN ('kev', 'epss', 'cve_list', 'osv', 'end_of_life'));

-- The cycles of the current snapshot, one row per purl key, product and cycle; activation deletes the older snapshot's.
CREATE TABLE enrichment.end_of_life (
    snapshot_id bigint NOT NULL REFERENCES enrichment.snapshots (id),
    -- `pkg:<type>/<namespace>/<name>`: type in lower case, namespace and name percent-decoded.
    purl text NOT NULL CHECK (purl LIKE 'pkg:%/%'),
    product text NOT NULL CHECK (product <> ''),
    cycle text NOT NULL CHECK (cycle <> ''),
    eol_from date,
    is_eol boolean NOT NULL
);
CREATE INDEX end_of_life_purl ON enrichment.end_of_life (snapshot_id, purl);
COMMENT ON TABLE enrichment.end_of_life IS
    'End-of-life cycles: not evidence; each snapshot''s checksum is in its enrichment.end_of_life.activated entry.';
