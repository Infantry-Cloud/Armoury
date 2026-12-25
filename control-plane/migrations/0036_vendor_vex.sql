-- Vendor VEX (Story 5.7): each imported document with its ledger entry `triage.vendor_vex_imported`, and
-- its statements and products as read from the stored bytes. Rows are only inserted.
CREATE TABLE triage.vex_documents (
    -- The ID in the entry's subject, `vex_document:<id>`.
    id uuid PRIMARY KEY,
    -- The ledger entry's ID and `seq`; the seq orders the imports, whatever the clock said.
    entry_id uuid NOT NULL UNIQUE,
    entry_seq bigint NOT NULL UNIQUE,
    vendor text NOT NULL CHECK (vendor <> ''),
    format text NOT NULL CHECK (format IN ('openvex', 'cyclonedx')),
    -- The document's own ID, version and time.
    document_id text CHECK (document_id <> ''),
    version bigint NOT NULL CHECK (version >= 1),
    issued_at timestamptz,
    -- The original bytes are the object `sha256/<hex>`.
    digest text NOT NULL UNIQUE CHECK (digest ~ '^sha256:[0-9a-f]{64}$'),
    statement_count integer NOT NULL CHECK (statement_count > 0),
    -- `user:<id>`, the actor of the ledger entry, and the user name at that time.
    imported_by text NOT NULL CHECK (imported_by <> ''),
    user_name text NOT NULL CHECK (user_name <> ''),
    imported_at timestamptz NOT NULL,
    -- The earlier version of the same vendor and ID, whose statements are no longer current.
    supersedes uuid UNIQUE REFERENCES triage.vex_documents (id)
);
SELECT evidence.enable_history('triage.vex_documents'::regclass);

CREATE TABLE triage.vex_statements (
    document_id uuid NOT NULL REFERENCES triage.vex_documents (id),
    position integer NOT NULL,
    -- Every ID that the statement names, the vendor's main one first.
    ids text[] NOT NULL CHECK (cardinality(ids) > 0),
    status text NOT NULL CHECK (status IN ('not_affected', 'affected', 'fixed', 'under_investigation')),
    stated_status text NOT NULL,
    justification text,
    said text,
    -- The statement's own time, else the document's; the import's without one, or when it is later.
    stated_at timestamptz NOT NULL,
    PRIMARY KEY (document_id, position)
);
COMMENT ON TABLE triage.vex_statements IS
    'Vendor VEX statements: not evidence; rebuildable from the stored document, whose digest is in the ledger.';
CREATE INDEX vex_statements_ids ON triage.vex_statements USING gin (ids);

CREATE TABLE triage.vex_products (
    document_id uuid NOT NULL,
    statement integer NOT NULL,
    position integer NOT NULL,
    name text NOT NULL,
    -- SHA-256 digests in hex, canonical purls, and whether it names any digest or hash.
    digests text[] NOT NULL,
    purls text[] NOT NULL,
    hashed boolean NOT NULL,
    -- The component of the product that the statement is about; null for the whole product.
    part_name text,
    part_purls text[],
    part_hashed boolean,
    PRIMARY KEY (document_id, statement, position),
    FOREIGN KEY (document_id, statement) REFERENCES triage.vex_statements (document_id, position),
    CHECK ((part_name IS NULL) = (part_purls IS NULL) AND (part_name IS NULL) = (part_hashed IS NULL))
);
COMMENT ON TABLE triage.vex_products IS
    'Products of vendor VEX statements: not evidence; rebuildable from the stored document.';

-- A purl without version, qualifiers and subpath, as `Purl::base` writes it. Syft keeps the case of a
-- PyPI name, so that one name has one form here (PEP 503).
CREATE FUNCTION inventory.purl_base(purl text) RETURNS text
LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE AS $$
    SELECT CASE WHEN base LIKE 'pkg:pypi/%'
        THEN 'pkg:pypi/' || regexp_replace(lower(substr(base, 10)), '[-_.]+', '-', 'g')
        ELSE base END
    FROM (SELECT split_part(split_part(split_part(purl, '#', 1), '?', 1), '@', 1) AS base) AS parts
$$;
CREATE INDEX sbom_packages_purl_base ON inventory.sbom_packages (inventory.purl_base(purl));
