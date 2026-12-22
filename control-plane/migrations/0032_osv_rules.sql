-- The rules version of an OSV pass (Story 4.14): a release that evaluates more ecosystems or rates
-- records in another way runs one new pass on the same snapshot and mode.
-- Every pass before this story has the rules 1 (npm, PyPI, Go and crates.io).
ALTER TABLE scan.osv_runs ADD COLUMN rules integer NOT NULL DEFAULT 1 CHECK (rules >= 1);
