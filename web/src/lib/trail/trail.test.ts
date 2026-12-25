// Story 5.5 (D9, UX-DR27): a ledger entry in plain words, its versions, its links to a correction, the calls and the offline command.
import { readdirSync, readFileSync } from 'node:fs';
import { afterEach, expect, test, vi } from 'vitest';
import { ENTRY_WORDS } from '$lib/messages/trail';
import { entry, listOf } from './trail-fixtures';
import {
	agoWords,
	dbWords,
	entriesKey,
	factLine,
	headline,
	linkWords,
	loadEntries,
	offlineCommand,
	timeWords,
	typeWords,
	versionWords,
	zonedTimeWords
} from './trail';

/** Node has no page, so a relative path needs an origin. */
class OriginRequest extends Request {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(new URL(input instanceof Request ? input.url : input, 'http://localhost'), init);
	}
}
afterEach(() => vi.unstubAllGlobals());

const CONTROL_PLANE = new URL('../../../../control-plane/src/', import.meta.url);
/** The Rust sources of the server, without its tests. */
const sources = (folder: URL): string[] =>
	readdirSync(folder, { withFileTypes: true }).flatMap((item) => {
		if (item.isDirectory()) return sources(new URL(`${item.name}/`, folder));
		const isSource = item.name.endsWith('.rs') && item.name !== 'tests.rs';
		return isSource ? [readFileSync(new URL(item.name, folder), 'utf8')] : [];
	});

test('every recorded entry type has its own words, and another type shows as recorded', () => {
	// NOTE: a type that a writer does not name at `entry_type:` (a constant or a parameter) is not found here.
	const recorded = sources(CONTROL_PLANE).flatMap((source) =>
		[...source.matchAll(/entry_type: "([^"]+)"/g)].map((match) => match[1])
	);
	expect(recorded).toContain('triage.decision_recorded');
	for (const type of recorded) expect(Object.keys(ENTRY_WORDS)).toContain(type);
	expect(new Set(Object.values(ENTRY_WORDS)).size).toBe(Object.keys(ENTRY_WORDS).length);
	for (const odd of ['fixture.fact', 'constructor']) expect(typeWords(odd)).toBe(odd);
});

test('the headline has the name of the subject, the policy its kind, and an unknown subject none', () => {
	expect(headline(entry())).toBe('Checked for findings · payments-api 3.4.1');
	const policy = entry({
		entry_type: 'signature.policy.changed',
		subject: 'signature-policy',
		subject_kind: 'signature_policy',
		subject_name: undefined
	});
	expect(headline(policy)).toBe('Signature policy changed · Signature policy');
	expect(headline(entry({ subject_name: undefined }))).toBe('Checked for findings');
});

test('the versions show as technical terms in one order, with the feed that an entry made current', () => {
	expect(dbWords('v6.1.10_2026-12-05T06:20:24Z')).toBe('v6.1.10 (5 Dec)');
	expect(dbWords('odd')).toBe('odd');
	const scan = entry({
		tool_versions: { constructor: '1', grype_db: 'v6.1.10_2026-12-05T06:20:24Z', grype: '0.122.1' }
	});
	expect(versionWords(scan)).toBe('Grype 0.122.1 · Grype DB v6.1.10 (5 Dec) · constructor 1');
	const kev = entry({ entry_type: 'enrichment.kev.activated', feed_version: '2026.12.24' });
	expect(versionWords(kev)).toBe('KEV 2026.12.24');
	expect(versionWords(entry())).toBe('');
});

test('line 2 is who, when in the zone of the reader and the versions', () => {
	expect(timeWords('2026-12-24T23:31:00Z', 'Pacific/Auckland')).toBe('25 Dec 2026, 12:31');
	expect(zonedTimeWords('2026-12-24T23:31:00Z', 'UTC')).toBe('24 Dec 2026, 23:31 UTC');
	expect(factLine(entry({ tool_versions: { syft: '1.57.2' } }), 'UTC')).toBe(
		'armoury · 7 Dec 2026, 11:55 · Syft 1.57.2'
	);
	expect(factLine(entry({ actor: 'ada' }), 'UTC')).toBe('ada · 7 Dec 2026, 11:55');
	const now = Date.parse('2026-12-07T11:59:30Z');
	expect(agoWords('2026-12-07T11:55:00Z', now)).toBe('4 min ago');
	expect(agoWords(now + 5_000, now), 'an answer newer than the clock').toBe('just now');
});

test('an entry and its correction each say so, and one between two says both', () => {
	expect(linkWords(entry())).toEqual([]);
	expect(linkWords(entry({ superseded_by: ['b'] }))).toEqual(['Replaced by a newer entry']);
	expect(linkWords(entry({ supersedes: 'a' }))).toEqual(['Replaces an earlier entry']);
	expect(linkWords(entry({ supersedes: 'a', superseded_by: ['b', 'c'] }))).toEqual([
		'Replaced by a newer entry',
		'Replaces an earlier entry'
	]);
});

test('the list call sends the filters by their API names, and its key has the cursor last', async () => {
	vi.stubGlobal('Request', OriginRequest);
	const asked: string[] = [];
	const answer = listOf([entry()]);
	const local: typeof globalThis.fetch = async (request) => {
		asked.push(new URL((request as Request).url).search);
		return Response.json(answer);
	};
	const filters = { type: 'scan.completed', kind: 'software' as const };
	await expect(loadEntries(local, filters, 'next')).resolves.toEqual(answer);
	expect(asked).toEqual(['?limit=25&cursor=next&entry_type=scan.completed&subject_kind=software']);
	expect(entriesKey(filters, 'next').at(-1)).toBe('next');
	expect(entriesKey(filters).slice(0, -1)).toEqual(entriesKey(filters, 'next').slice(0, -1));
});

test('the offline command names the two real files of the checkpoint', () => {
	expect(offlineCommand('ledger/checkpoints/2026-12-24T08:31:00.123456Z.json')).toEqual({
		folder: 'ledger/checkpoints/',
		command: `cosign verify-blob --key signing.pub \\
  --bundle '2026-12-24T08:31:00.123456Z.json.sigstore.json' \\
  --insecure-ignore-tlog=true \\
  '2026-12-24T08:31:00.123456Z.json'`
	});
});
