-- Triage decisions (Story 5.3): one row for each decision, with the ID, order and time of its ledger
-- entry `triage.decision_recorded`. Rows are only inserted; a correction is a new, superseding row.
CREATE SCHEMA triage;
COMMENT ON SCHEMA triage IS 'Review decisions on issues (Story 5.3).';

CREATE TABLE triage.decisions (
    -- The UUIDv7 of the ledger entry.
    id uuid PRIMARY KEY,
    -- The ledger entry's `seq`: the latest decision applies, whatever the clock said.
    entry_seq bigint NOT NULL UNIQUE,
    -- The key ID it was made on; it applies to every issue of the package with this ID as an alias.
    vulnerability_id text NOT NULL CHECK (vulnerability_id <> ''),
    package_type text NOT NULL,
    package_name text NOT NULL,
    package_version text NOT NULL,
    scope text NOT NULL CHECK (scope = 'all_places'),
    status text NOT NULL CHECK (status IN ('not_affected', 'mitigated', 'accepted', 'fix_planned')),
    justification text CHECK (justification <> '' AND char_length(justification) <= 4000),
    -- `user:<id>`, the actor of the ledger entry, and the user name at that time.
    decided_by text NOT NULL CHECK (decided_by <> ''),
    user_name text NOT NULL CHECK (user_name <> ''),
    decided_at timestamptz NOT NULL,
    -- The decision that applied to the issue until this one.
    supersedes uuid REFERENCES triage.decisions (id),
    CHECK (justification IS NOT NULL OR status = 'fix_planned')
);
SELECT evidence.enable_history('triage.decisions'::regclass);
CREATE INDEX decisions_package ON triage.decisions (package_name, package_version, package_type);
