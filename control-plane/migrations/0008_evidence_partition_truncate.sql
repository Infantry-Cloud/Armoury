-- Evidence hardening (Story 2.1 code review): TRUNCATE of one month partition is refused too.
-- NOTE: PostgreSQL copies only row triggers to partitions, so the `no_truncate` statement trigger of a
-- parent does not fire for `TRUNCATE <partition>`; partition upkeep gives each partition its own.
CREATE OR REPLACE FUNCTION evidence.ensure_partitions(months integer) RETURNS integer
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp SET lock_timeout = '30s' AS $$
DECLARE
    -- The advisory lock key of partition upkeep ('partitio' as ASCII bytes).
    upkeep_lock CONSTANT bigint := 8097879449299872111;
    parent regclass;
    parent_schema name;
    parent_name name;
    unguarded regclass;
    first_instant timestamptz;
    created integer := 0;
    now_at timestamptz := evidence.clock();
BEGIN
    PERFORM pg_advisory_xact_lock(upkeep_lock);
    FOR parent IN SELECT evidence.month_partitioned_tables() LOOP
        SELECT n.nspname, c.relname INTO parent_schema, parent_name
        FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.oid = parent;
        FOR ahead IN 0..months LOOP
            first_instant := evidence.month_start(now_at, ahead);
            CONTINUE WHEN evidence.partition_covers(parent, first_instant);
            EXECUTE format('CREATE TABLE %I.%I PARTITION OF %s FOR VALUES FROM (%L) TO (%L)',
                parent_schema,
                left(parent_name, 50) || to_char(first_instant AT TIME ZONE 'UTC', '"_y"YYYY"m"MM'),
                parent, first_instant, evidence.month_start(now_at, ahead + 1));
            created := created + 1;
        END LOOP;
        -- Every partition without the guard: the new ones, and those made before this migration.
        FOR unguarded IN
            SELECT i.inhrelid::regclass FROM pg_inherits i
            WHERE i.inhparent = parent AND NOT EXISTS (
                SELECT 1 FROM pg_trigger g WHERE g.tgrelid = i.inhrelid AND g.tgname = 'no_truncate')
        LOOP
            EXECUTE format('CREATE TRIGGER no_truncate BEFORE TRUNCATE ON %s '
                'FOR EACH STATEMENT EXECUTE FUNCTION evidence.refuse_truncate()', unguarded);
        END LOOP;
    END LOOP;
    RETURN created;
END
$$;
