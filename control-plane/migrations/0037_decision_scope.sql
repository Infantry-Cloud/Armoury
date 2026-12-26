-- The scope of a decision (Story 5.8): every place, or one piece of software, whose own decision
-- overrides the finding-wide one there. Existing rows are `all_places` and stay as they are.
ALTER TABLE triage.decisions ADD COLUMN artifact_id uuid REFERENCES inventory.artifacts (id);
-- History copies by column name (0007), so both tables get the column.
ALTER TABLE triage.decisions_history ADD COLUMN artifact_id uuid;
ALTER TABLE triage.decisions DROP CONSTRAINT decisions_scope_check;
ALTER TABLE triage.decisions
    ADD CONSTRAINT decisions_scope_check CHECK (scope IN ('all_places', 'artifact')),
    ADD CONSTRAINT decisions_artifact_check CHECK ((scope = 'artifact') = (artifact_id IS NOT NULL));
