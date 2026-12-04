-- "not evidence" markers (Story 2.1, rule 2) on the operational tables made before the ledger:
-- the sqlx migration record, the River queue tables and the AGE graph's label tables.
COMMENT ON TABLE public._sqlx_migrations IS 'Applied schema migrations: operational, not evidence.';

DO $$
DECLARE
    marked record;
BEGIN
    FOR marked IN
        SELECT c.oid::regclass AS name, n.nspname
        FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname IN ('river', 'armoury') AND c.relkind IN ('r', 'p') AND NOT c.relispartition
    LOOP
        EXECUTE format('COMMENT ON TABLE %s IS %L', marked.name, CASE marked.nspname
            WHEN 'river' THEN 'Job queue (River): operational, not evidence.'
            ELSE 'Graph label table (AGE): operational, not evidence.' END);
    END LOOP;
END
$$;
