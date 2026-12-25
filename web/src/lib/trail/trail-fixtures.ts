// Shared fixtures of the audit trail tests: one ledger entry with what a test changes, and a page of entries.
import type { AuditEntry, AuditEntryList } from './trail';

export const PAYMENTS = 'artifact:01930000-0000-7000-8000-000000000001';

export const entry = (more: Partial<AuditEntry> = {}): AuditEntry => ({
	id: '019b0000-0000-7000-8000-000000000012',
	seq: 12,
	recorded_at: '2026-12-07T11:55:00Z',
	entry_type: 'scan.completed',
	subject: PAYMENTS,
	subject_kind: 'software',
	subject_name: 'payments-api 3.4.1',
	actor: 'armoury',
	tool_versions: {},
	superseded_by: [],
	...more
});

export const listOf = (items: AuditEntry[], total = items.length): AuditEntryList => ({
	items,
	page: { total }
});
