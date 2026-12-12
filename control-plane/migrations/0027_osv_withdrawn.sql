-- OSV `withdrawn` (Story 4.4 review): a withdrawn record is kept with its history but joins no issue.

ALTER TABLE enrichment.osv_records ADD COLUMN withdrawn timestamptz;
ALTER TABLE enrichment.osv_records_history ADD COLUMN withdrawn timestamptz;
