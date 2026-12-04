-- The history-table pattern of every evidence-bearing table (Story 2.1) and the month partitions.
-- evidence.enable_history(t) adds `valid_from` to t and makes t_history (t's columns and `valid_to`),
-- partitioned by month on `valid_to`, so a closed version always goes into the current month.

-- Keeps `valid_from` the database's time and copies each changed or deleted row into its history
-- table. The definer rights let a login without INSERT on the history table close a version.
CREATE FUNCTION evidence.write_history() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    changed_at timestamptz := evidence.clock();
    history text := format('%I.%I', TG_TABLE_SCHEMA, TG_TABLE_NAME || '_history');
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
    EXECUTE format('INSERT INTO %s SELECT * FROM jsonb_populate_record(NULL::%s, $1)', history, history)
        USING to_jsonb(OLD) || jsonb_build_object('valid_to', changed_at);
    RETURN CASE TG_OP WHEN 'DELETE' THEN OLD ELSE NEW END;
END
$$;

-- TRUNCATE fires no row trigger, so it would remove rows without closing their versions.
CREATE FUNCTION evidence.refuse_truncate() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    RAISE EXCEPTION '% has history: delete its rows instead of TRUNCATE', TG_TABLE_NAME
        USING ERRCODE = 'insufficient_privilege';
END
$$;

-- The tables that are range-partitioned by month: one timestamptz key, owned by the evidence owner.
CREATE FUNCTION evidence.month_partitioned_tables() RETURNS SETOF regclass
LANGUAGE sql STABLE SET search_path = pg_catalog, pg_temp AS $$
    SELECT p.partrelid::regclass
    FROM pg_partitioned_table p
    JOIN pg_class c ON c.oid = p.partrelid
    JOIN pg_attribute a ON a.attrelid = p.partrelid AND a.attnum = p.partattrs[0]
    WHERE p.partstrat = 'r' AND p.partnatts = 1 AND a.atttypid = 'timestamptz'::regtype
      AND c.relowner = (SELECT nspowner FROM pg_namespace WHERE nspname = 'evidence')
    ORDER BY p.partrelid::regclass::text
$$;

-- True when a partition of `parent` holds the instant `at` (read from the partition bounds).
CREATE FUNCTION evidence.partition_covers(parent regclass, at timestamptz) RETURNS boolean
LANGUAGE sql STABLE SET search_path = pg_catalog, pg_temp AS $$
    SELECT EXISTS (
        SELECT 1 FROM pg_inherits i
        JOIN pg_class c ON c.oid = i.inhrelid
        CROSS JOIN LATERAL regexp_match(pg_get_expr(c.relpartbound, c.oid),
            $re$FROM \('([^']+)'\) TO \('([^']+)'\)$re$) AS bound
        WHERE i.inhparent = parent AND bound[1]::timestamptz <= at AND at < bound[2]::timestamptz)
$$;

-- The first instant (UTC) of the month `ahead` months after the current one.
CREATE FUNCTION evidence.month_start(now_at timestamptz, ahead integer) RETURNS timestamptz
LANGUAGE sql IMMUTABLE SET search_path = pg_catalog, pg_temp AS $$
    SELECT (date_trunc('month', now_at AT TIME ZONE 'UTC') + make_interval(months => ahead)) AT TIME ZONE 'UTC'
$$;

-- Creates each missing partition from the current month to `months` months ahead, for every
-- month-partitioned table. `armoury migrate` and the daily `armoury maintain` run it as the owner.
CREATE FUNCTION evidence.ensure_partitions(months integer) RETURNS integer
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    parent regclass;
    parent_schema name;
    parent_name name;
    first_instant timestamptz;
    created integer := 0;
    now_at timestamptz := evidence.clock();
BEGIN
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

-- How far ahead each month-partitioned table has partitions without a gap (the health warning).
CREATE FUNCTION evidence.partition_runway() RETURNS TABLE (parent regclass, covered_until timestamptz)
LANGUAGE sql STABLE SET search_path = pg_catalog, pg_temp AS $$
    SELECT t.parent, (
        SELECT evidence.month_start(now(), ahead) FROM generate_series(0, 120) AS ahead
        WHERE NOT evidence.partition_covers(t.parent,
            greatest(now(), evidence.month_start(now(), ahead)))
        ORDER BY ahead LIMIT 1)
    FROM evidence.month_partitioned_tables() AS t (parent)
$$;

-- Makes `target` evidence-bearing: `valid_from`, the history table, the triggers and partitions.
CREATE FUNCTION evidence.enable_history(target regclass) RETURNS void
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
    EXECUTE format('CREATE TRIGGER history BEFORE INSERT OR UPDATE OR DELETE ON %s '
        'FOR EACH ROW EXECUTE FUNCTION evidence.write_history()', target);
    EXECUTE format('CREATE TRIGGER history_no_truncate BEFORE TRUNCATE ON %s '
        'FOR EACH STATEMENT EXECUTE FUNCTION evidence.refuse_truncate()', target);
    PERFORM evidence.ensure_partitions(3);
END
$$;
