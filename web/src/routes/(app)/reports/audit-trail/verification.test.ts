// Story 5.5 (AC 3, O16): the verification says "Chain intact" only for an intact answer, a broken chain names its first broken entry, and the checkpoint has its offline command.
import type { CreateQueryResult } from '@tanstack/svelte-query';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import { ApiError } from '$lib/envelope';
import { limeFills } from '$lib/theme/lime';
import { entry } from '$lib/trail/trail-fixtures';
import {
	zonedTimeWords,
	type AuditEntryDetail,
	type Verification as Report
} from '$lib/trail/trail';
import { section } from '../../home-fixtures';
import Verification from './Verification.svelte';

const ID = entry().id;
const MINUTE = 60_000;
const MADE_AT = '2026-12-24T08:31:00Z';
const CHECKPOINT = {
	id: ID,
	seq: 41,
	head_seq: 1_040,
	made_at: MADE_AT,
	object_key: 'ledger/checkpoints/2026-12-24T08:31:00.123456Z.json'
};
const INTACT: Report = {
	status: 'intact',
	entries: 1_043,
	uncovered_entries: 2,
	latest_checkpoint: CHECKPOINT
};
const BROKEN: Report = {
	...INTACT,
	status: 'broken',
	first_broken: { id: ID, seq: 1_012, reason: 'hash does not match the entry’s content' }
};

type Query<T> = { data?: T; error?: Error; isFetching?: boolean; minutes?: number };
function query<T>({ data, error, isFetching = false, minutes = 0 }: Query<T>) {
	const dataUpdatedAt = Date.now() - minutes * MINUTE;
	const state = { data, error: error ?? null, isError: Boolean(error), isFetching, dataUpdatedAt };
	return state as unknown as CreateQueryResult<T, Error>;
}
const NOT_FOUND = new ApiError(404, 'not found', 'GET entry');

function view(verification: Query<Report>, first: Query<AuditEntryDetail> = {}) {
	const props = { verification: query(verification), first: query(first), filters: {} };
	const { body } = render(Verification, { props });
	return {
		body,
		verification: section(body, 'data-verification').split('</section>')[0],
		checkpoint: section(body, 'data-checkpoint').split('</section>')[0]
	};
}

test('an intact chain says how many entries and how old the verification is', () => {
	const { verification } = view({ data: INTACT, minutes: 4.2 });
	expect(text(verification)).toBe('Verification Chain intact — 1,043 entries, verified 4 min ago');
	expect(verification).not.toContain('data-error-band');
});

test('nothing claims an intact chain while it runs, also again, or after it failed', () => {
	const error = new Error('no answer');
	const first = view({ isFetching: true });
	expect(text(first.verification)).toBe('Verification Verifying the audit trail…');
	expect(first.checkpoint).not.toContain('No checkpoint');
	const again = view({ data: INTACT, isFetching: true });
	expect(text(again.verification)).toBe('Verification Verifying the audit trail…');
	const failed = view({ error });
	const failedAgain = view({ data: INTACT, error, minutes: 6 });
	for (const { verification } of [failed, failedAgain]) {
		expect(verification).toContain('role="alert"');
		expect(controls(verification)).toEqual(['button:Try again']);
	}
	for (const { body } of [first, again, failed, failedAgain])
		expect(body).not.toContain('Chain intact');
	// A status that this version does not know is not an intact one.
	const odd = view({ data: { ...INTACT, status: 'odd' as Report['status'] } });
	expect(odd.body).not.toContain('Chain intact');
	expect(odd.verification).toContain('data-error-band');
});

test('a broken chain names its first broken entry with a link, and has no action of its own', () => {
	const { body, verification } = view({ data: BROKEN }, { data: { entry: entry() } });
	expect(text(verification)).toBe(
		'Verification The audit trail does not verify ' +
			'Entry 1,012: Checked for findings · payments-api 3.4.1 Open entry 1,012 ' +
			'The entries before it verify. Do not rely on it, or on newer ones, until someone has explained the difference. ' +
			'Nothing is hidden: every entry stays readable. ' +
			'A database restore or a changed signing key can also cause this. The operator guide says how to record both. ' +
			'hash does not match the entry’s content'
	);
	expect(verification).toContain(`href="/reports/audit-trail?entry=${ID}"`);
	expect(verification).toContain('role="alert"');
	expect(controls(verification)).toEqual(['a:Open entry 1,012']);
	expect(limeFills(body)).toBe(0);
	expect(body).not.toContain('Chain intact');
});

test('a first broken entry that the ledger lacks is named as missing, without a link', () => {
	const { verification } = view({ data: BROKEN }, { error: NOT_FOUND });
	expect(text(verification)).toContain('Entry 1,012 is not in the audit trail.');
	expect(controls(verification)).toEqual([]);
	// An entry that could not be read is not called missing.
	const unread = view({ data: BROKEN }, { error: new Error('no answer') });
	expect(controls(unread.verification)).toEqual(['a:Open entry 1,012']);
});

test('the checkpoint has its time, what it covers and the offline command; before the first there is none', () => {
	const { checkpoint } = view({ data: INTACT });
	expect(text(checkpoint)).toContain(
		`Latest signed checkpoint Made ${zonedTimeWords(MADE_AT)} Covers Every entry up to entry 1,040 ` +
			'2 newer entries are not covered by a checkpoint yet.'
	);
	expect(checkpoint).toContain("--bundle '2026-12-24T08:31:00.123456Z.json.sigstore.json' \\");
	expect(controls(checkpoint)).toEqual(['a:See the recorded signing keys', 'button:Copy']);
	expect(checkpoint).toContain('href="/reports/audit-trail?type=signing.public_key_added"');

	const none = view({ data: { status: 'intact', entries: 1, uncovered_entries: 1 } });
	expect(text(none.checkpoint)).toBe('Latest signed checkpoint No checkpoint yet.');
	const unverified = view({ data: { ...BROKEN, latest_checkpoint: undefined } });
	expect(text(unverified.checkpoint)).toBe('Latest signed checkpoint No checkpoint verifies.');
});
