-- Evidence hardening (Story 2.1 review): no TRUNCATE, typed history copies, one partition upkeep.
-- NOTE: the per-schema default revoke in 0004 cannot remove PUBLIC's global EXECUTE default, so each
-- migration that creates an evidence function revokes PUBLIC's EXECUTE itself, as this one does at the end.

-- TRUNCATE fires no row trigger, so it would remove entries or versions without a record.
CREATE OR REPLACE FUNCTION evidence.refuse_truncate() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    RAISE EXCEPTION '% keeps evidence: TRUNCATE would remove rows without a record', TG_TABLE_NAME
        USING ERRCODE = 'insufficient_privilege';
END
$$;
CREATE TRIGGER no_truncate BEFORE TRUNCATE ON evidence.ledger
    FOR EACH STATEMENT EXECUTE FUNCTION evidence.refuse_truncate();

-- Copies the closed version column by column with its type: a jsonb round trip would turn JSON null
-- into SQL NULL, and a column that the history table lacks now fails loudly instead of being dropped.
CREATE OR REPLACE FUNCTION evidence.write_history() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    changed_at timestamptz := evidence.clock();
    history text := format('%I.%I', TG_TABLE_SCHEMA, TG_TABLE_NAME || '_history');
    target_columns text;
    old_values text;
BEGIN
    IF TG_OP = 'INSERT' THEN
        NEW.valid_from := changed_at;
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' THEN
        -- A write that changes no content keeps its version, also when it sets `valid_from` itself.
        NEW.valid_from := OLD.valid_from;
        IF NEW::text IS NOT DISTINCT FROM OLD::text THEN
            RETURN NEW;
        END IF;
        NEW.valid_from := changed_at;
    END IF;
    -- By column name, so the history table's column order may differ from the table's.
    SELECT string_agg(quote_ident(a.attname), ', ' ORDER BY a.attnum),
           string_agg('($1).' || quote_ident(a.attname), ', ' ORDER BY a.attnum)
    INTO target_columns, old_values
    FROM pg_attribute a WHERE a.attrelid = TG_RELID AND a.attnum > 0 AND NOT a.attisdropped;
    EXECUTE format('INSERT INTO %s (%s, valid_to) SELECT %s, $2', history, target_columns, old_values)
        USING OLD, changed_at;
    RETURN CASE TG_OP WHEN 'DELETE' THEN OLD ELSE NEW END;
END
$$;

-- `armoury migrate` and the daily `armoury maintain` may overlap: the advisory lock runs them one
-- after the other, and the lock timeout stops a run that waits behind a long reader of a parent table.
CREATE OR REPLACE FUNCTION evidence.ensure_partitions(months integer) RETURNS integer
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp SET lock_timeout = '30s' AS $$
DECLARE
    -- The advisory lock key of partition upkeep ('partitio' as ASCII bytes).
    upkeep_lock CONSTANT bigint := 8097879449299872111;
    parent regclass;
    parent_schema name;
    parent_name name;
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
    END LOOP;
    RETURN created;
END
$$;

-- Makes `target` evidence-bearing: `valid_from`, the history table, the triggers and partitions.
CREATE OR REPLACE FUNCTION evidence.enable_history(target regclass) RETURNS void
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    target_schema name;
    target_name name;
    history text;
BEGIN
    SELECT n.nspname, c.relname INTO target_schema, target_name
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.oid = target;
    history := format('%I.%I', target_schema, target_name || '_history');
    -- The default fills existing rows only; the trigger sets every later value.
    EXECUTE format('ALTER TABLE %s ADD COLUMN valid_from timestamptz NOT NULL DEFAULT clock_timestamp()', target);
    EXECUTE format('ALTER TABLE %s ALTER COLUMN valid_from DROP DEFAULT', target);
    EXECUTE format('CREATE TABLE %s (LIKE %s, valid_to timestamptz NOT NULL) PARTITION BY RANGE (valid_to)',
        history, target);
    EXECUTE format('COMMENT ON TABLE %s IS %L', history,
        format('History of %s: versions written only by its trigger, partitioned by month on valid_to.', target));
    EXECUTE format('CREATE TRIGGER append_only BEFORE UPDATE OR DELETE ON %s '
        'FOR EACH ROW EXECUTE FUNCTION evidence.refuse_change()', history);
    EXECUTE format('CREATE TRIGGER no_truncate BEFORE TRUNCATE ON %s '
        'FOR EACH STATEMENT EXECUTE FUNCTION evidence.refuse_truncate()', history);
    EXECUTE format('CREATE TRIGGER history BEFORE INSERT OR UPDATE OR DELETE ON %s '
        'FOR EACH ROW EXECUTE FUNCTION evidence.write_history()', target);
    EXECUTE format('CREATE TRIGGER history_no_truncate BEFORE TRUNCATE ON %s '
        'FOR EACH STATEMENT EXECUTE FUNCTION evidence.refuse_truncate()', target);
    PERFORM evidence.ensure_partitions(3);
END
$$;

REVOKE EXECUTE ON ALL FUNCTIONS IN SCHEMA evidence FROM PUBLIC;
