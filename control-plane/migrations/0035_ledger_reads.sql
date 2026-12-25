-- Reads of the ledger for the audit trail (Story 5.5): the entries of one subject in ledger order, and
-- the entries that replace another one. The entries, their hashes and the append path stay as they are.
-- The index of migration 0017 has the time order of the read that this story replaces.
DROP INDEX evidence.ledger_subject;
CREATE INDEX ledger_subject ON evidence.ledger (subject, seq);
CREATE INDEX ledger_supersedes ON evidence.ledger (supersedes) WHERE supersedes IS NOT NULL;
