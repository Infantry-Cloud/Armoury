-- Software list and detail (Story 2.11): when an image was built, its direct packages, and each
-- artifact's audit trail. SBOMs stored before this show Built "Unknown" and no split until rechecked.

-- History copies by column name (0007), so both tables get each column; history has no CHECKs (0014).
ALTER TABLE inventory.sboms
    -- The image config `created` time; NULL when the SBOM has no image config.
    ADD COLUMN built_at timestamptz,
    -- Packages no other package depends on (`dependency-of`); NULL when the SBOM records no such relationship.
    ADD COLUMN direct_count integer CHECK (direct_count >= 0);
ALTER TABLE inventory.sboms_history ADD COLUMN built_at timestamptz, ADD COLUMN direct_count integer;

-- The audit trail of one subject, newest first.
CREATE INDEX ledger_subject ON evidence.ledger (subject, recorded_at DESC);
