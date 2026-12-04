-- The evidence ledger (Story 2.1): one hash chain of entries, appended only through evidence.append.
-- Hash format (also in control-plane/src/evidence/verify.rs, which recomputes it independently):
--   hash = sha256(prev_hash || field(seq) || field(id) || field(recorded_at) || field(entry_type)
--          || field(subject) || field(payload) || field(payload_digest) || field(tool_versions)
--          || field(actor) || field(supersedes))
--   field(v) = 4-byte big-endian octet length || UTF-8 bytes of the PostgreSQL text form of v,
--              or the 4 bytes ff ff ff ff for NULL; recorded_at is UTC RFC 3339 with microseconds
--              (2026-12-04T21:28:54.123456Z); the first entry's prev_hash is 32 zero bytes.
CREATE SCHEMA evidence;
COMMENT ON SCHEMA evidence IS 'Evidence ledger and the history-table pattern (Story 2.1).';

-- NOTE: functions created here later stay closed too; `armoury migrate` grants the one entry point.
ALTER DEFAULT PRIVILEGES IN SCHEMA evidence REVOKE EXECUTE ON FUNCTIONS FROM PUBLIC;

-- The entry time: the real clock, or the `armoury.clock` setting of a superuser session (tests).
-- ponytail: a superuser-only test clock; a superuser can rewrite every row anyway.
CREATE FUNCTION evidence.clock() RETURNS timestamptz
LANGUAGE sql VOLATILE SET search_path = pg_catalog, pg_temp AS $$
    SELECT CASE
        WHEN (SELECT rolsuper FROM pg_roles WHERE rolname = session_user)
            AND nullif(current_setting('armoury.clock', true), '') IS NOT NULL
        THEN current_setting('armoury.clock')::timestamptz
        ELSE clock_timestamp()
    END
$$;

-- A UUIDv7 with the millisecond time of `at` (RFC 9562).
-- NOTE: the documented minimum is PostgreSQL 15; PostgreSQL 18 has a built-in uuidv7().
CREATE FUNCTION evidence.uuidv7(at timestamptz) RETURNS uuid
LANGUAGE sql VOLATILE SET search_path = pg_catalog, pg_temp AS $$
    -- The 48-bit time over a v4 UUID; bits 52 and 53 turn version 4 (0100) into 7 (0111).
    SELECT encode(set_bit(set_bit(overlay(uuid_send(gen_random_uuid())
        PLACING substring(int8send(floor(extract(epoch FROM at) * 1000)::bigint) FROM 3) FROM 1 FOR 6),
        52, 1), 53, 1), 'hex')::uuid
$$;

-- One length-prefixed field of the hash input (format above).
CREATE FUNCTION evidence.hash_field(value text) RETURNS bytea
LANGUAGE sql IMMUTABLE SET search_path = pg_catalog, pg_temp AS $$
    SELECT CASE WHEN value IS NULL THEN '\xffffffff'::bytea
        ELSE int4send(octet_length(convert_to(value, 'UTF8'))) || convert_to(value, 'UTF8') END
$$;

CREATE TABLE evidence.ledger (
    seq bigint NOT NULL,
    id uuid NOT NULL,
    recorded_at timestamptz NOT NULL,
    entry_type text NOT NULL CHECK (entry_type <> ''),
    subject text NOT NULL CHECK (subject <> ''),
    -- The full content when the event is itself the fact (a triage decision, a connection change).
    payload jsonb,
    -- Large content (SBOMs, scan output) lives in the object store under this digest.
    payload_digest text CHECK (payload_digest ~ '^sha256:[0-9a-f]{64}$'),
    tool_versions jsonb NOT NULL,
    actor text NOT NULL CHECK (actor <> ''),
    supersedes uuid,
    prev_hash bytea NOT NULL CHECK (octet_length(prev_hash) = 32),
    hash bytea NOT NULL CHECK (octet_length(hash) = 32),
    CHECK (payload IS NOT NULL OR payload_digest IS NOT NULL),
    PRIMARY KEY (seq, recorded_at)
) PARTITION BY RANGE (recorded_at);
-- NOTE: no default partition: it would hide a missing month. `evidence.ensure_partitions` makes them.
CREATE INDEX ledger_id ON evidence.ledger (id);
COMMENT ON TABLE evidence.ledger IS
    'Evidence ledger: hash-chained, appended only through evidence.append, partitioned by month.';

-- Not even the owner changes an entry; a correction is a new entry that supersedes it.
CREATE FUNCTION evidence.refuse_change() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    RAISE EXCEPTION '% is append-only: record a correction as a new superseding entry', TG_TABLE_NAME
        USING ERRCODE = 'insufficient_privilege';
END
$$;
CREATE TRIGGER append_only BEFORE UPDATE OR DELETE ON evidence.ledger
    FOR EACH ROW EXECUTE FUNCTION evidence.refuse_change();

-- The one append path: serialised by an advisory lock that holds until the caller commits, so the
-- next caller reads the committed head. The entry commits or rolls back with the caller's data.
CREATE FUNCTION evidence.append(
    entry_type text,
    subject text,
    payload jsonb,
    payload_digest text,
    tool_versions jsonb,
    actor text,
    supersedes uuid DEFAULT NULL
) RETURNS uuid
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    -- The advisory lock key of the ledger chain ('evidence' as ASCII bytes).
    chain_lock CONSTANT bigint := 7311146925001958245;
    head_seq bigint;
    head_hash bytea;
    entry_seq bigint;
    entry_id uuid;
    entry_at timestamptz;
BEGIN
    -- A snapshot transaction would not see the committed head and would fork the chain.
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION 'evidence.append needs READ COMMITTED, not %', current_setting('transaction_isolation')
            USING ERRCODE = 'invalid_transaction_state';
    END IF;
    PERFORM pg_advisory_xact_lock(chain_lock);

    IF append.supersedes IS NOT NULL
        AND NOT EXISTS (SELECT 1 FROM evidence.ledger l WHERE l.id = append.supersedes) THEN
        RAISE EXCEPTION 'evidence.append: the superseded entry % is not in the ledger', append.supersedes
            USING ERRCODE = 'foreign_key_violation';
    END IF;

    SELECT l.seq, l.hash INTO head_seq, head_hash FROM evidence.ledger l ORDER BY l.seq DESC LIMIT 1;
    entry_seq := coalesce(head_seq, 0) + 1;
    head_hash := coalesce(head_hash, '\x0000000000000000000000000000000000000000000000000000000000000000'::bytea);
    entry_at := evidence.clock();
    entry_id := evidence.uuidv7(entry_at);

    INSERT INTO evidence.ledger (seq, id, recorded_at, entry_type, subject, payload, payload_digest,
        tool_versions, actor, supersedes, prev_hash, hash)
    VALUES (entry_seq, entry_id, entry_at, append.entry_type, append.subject, append.payload,
        append.payload_digest, coalesce(append.tool_versions, '{}'::jsonb), append.actor,
        append.supersedes, head_hash,
        sha256(head_hash
            || evidence.hash_field(entry_seq::text)
            || evidence.hash_field(entry_id::text)
            || evidence.hash_field(to_char(entry_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'))
            || evidence.hash_field(append.entry_type)
            || evidence.hash_field(append.subject)
            || evidence.hash_field(append.payload::text)
            || evidence.hash_field(append.payload_digest)
            || evidence.hash_field(coalesce(append.tool_versions, '{}'::jsonb)::text)
            || evidence.hash_field(append.actor)
            || evidence.hash_field(append.supersedes::text)));
    RETURN entry_id;
END
$$;
