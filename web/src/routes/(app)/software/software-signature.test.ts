// Story 4.10 (AC 5; FR32, NFR8, UX-DR25, O7, O10): the Signed row of the Software detail reads "Yes" only for a verified signature and plain words for every other state, with the signer and the check in its technical details, and never a severity colour.
import { afterAll, beforeAll, describe, expect, test, vi } from 'vitest';
import { text } from '$lib/design/rendered';
import type { ArtifactDetail } from '$lib/software/software';
import { AS_OF, auditor, section } from '../home-fixtures';
import { DETAIL, softwareView } from './software-fixtures';

type Signature = ArtifactDetail['signature'];

// The check time reads from the fixtures' noon.
beforeAll(() => {
	vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(AS_OF) });
});
afterAll(() => {
	vi.useRealTimers();
});

const FINGERPRINT = `sha256:${'5e'.repeat(32)}`;
const KEYLESS =
	'https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1 (https://token.actions.githubusercontent.com)';
/** A check under policy version 47 with cosign 3.1.6, five minutes before noon. */
const CHECKED = { policy_version: 47, cosign_version: '3.1.6', checked_at: '2026-12-07T11:55:00Z' };
const REASON = 'Get "https://registry.acme.internal/v2/": connection refused';
/** The check time in any of the forms that the app writes a time in. */
const CHECK_TIME = /5 min ago|7 Dec|2026-12-07/;
/** No severity colour, in any state (NFR8, O13): no utility of a severity or status token. */
const SEVERITY =
	/\b(?:text|bg|border|fill|stroke|ring|outline|decoration)-(?:clay|amber|red|crimson|critical|high|medium|low|lime|forest|slate|sage|destructive|warning|success)\b|var\(--(?:clay|amber|lime|forest|slate|sage|destructive)\b/;
/** D3: the words of each state are in `text-2` (the details in `text-3`), never the accent of a state. */
const WORDS_COLOUR = /<span class="text-text-2" data-signature-state=/;

const withSignature = (signature: Signature, more: Partial<ArtifactDetail> = {}): ArtifactDetail =>
	({ ...DETAIL, ...more, signature }) as ArtifactDetail;

/** The value of the Signed row: its HTML, its words without the disclosure, and the disclosure. */
function signed(signature: Signature, more: Partial<ArtifactDetail> = {}) {
	const body = softwareView(auditor, { detail: withSignature(signature, more) });
	const info = section(body, 'data-software-info').split('</section>')[0];
	const row = info.match(/<dt[^>]*>\s*Signed\s*<\/dt>\s*<dd[^>]*>([\s\S]*?)<\/dd>/);
	if (!row) throw new Error('Info has no Signed row');
	const [, html] = row;
	const details = html.match(/<details\b[^>]*>([\s\S]*?)<\/details>/);
	return {
		html,
		words: text(details ? html.replace(details[0], '') : html),
		summary: details
			? text(details[1].match(/<summary\b[^>]*>([\s\S]*?)<\/summary>/)?.[1] ?? '')
			: null,
		details: details ? text(details[1]) : null
	};
}

describe('the Signed row', () => {
	test.each([
		['verified', { signer: FINGERPRINT, ...CHECKED }, 'Yes'],
		['not_signed', CHECKED, 'No signature found'],
		['untrusted', CHECKED, 'Signed, but not by a trusted signer'],
		['failed', { reason: REASON, ...CHECKED }, 'Could not check the signature'],
		['not_checked', {}, 'Not checked for this type of software'],
		['no_policy', {}, 'Not checked: no trusted signers are set'],
		['pending', {}, 'Not checked yet']
	] as const)('%s reads its plain words', (state, result, words) => {
		const cell = signed({ state, ...result });
		expect(cell.words).toBe(words);
		// A missing or failed signature is shown, and never in a severity colour.
		expect(cell.html).not.toMatch(SEVERITY);
		expect(cell.html).toMatch(WORDS_COLOUR);
	});

	test('only a verified signature reads "Yes"', () => {
		for (const state of [
			'not_signed',
			'untrusted',
			'failed',
			'not_checked',
			'no_policy',
			'pending'
		] as const) {
			expect(signed({ state, ...CHECKED }).words, state).not.toMatch(/\bYes\b/);
		}
	});

	test('a type that is not checked says so, and never "No"', () => {
		const source = {
			kind: 'npm',
			host: 'registry.npmjs.org',
			connection_id: DETAIL.source.connection_id
		};
		const cell = signed({ state: 'not_checked' }, {
			type: 'package',
			source
		} as Partial<ArtifactDetail>);
		expect(cell.words).toBe('Not checked for this type of software');
		expect(cell.words).not.toMatch(/\bNo\b/);
		expect(cell.details).toBeNull();
	});
});

describe('the technical details under the Signed row', () => {
	test('a verified signature names its signer, the check time, the policy version and the cosign version', () => {
		const cell = signed({ state: 'verified', signer: FINGERPRINT, ...CHECKED });
		expect(cell.summary).toBe('Technical details');
		expect(cell.details).toContain(FINGERPRINT);
		expect(cell.details).toMatch(CHECK_TIME);
		expect(cell.details).toContain('47');
		expect(cell.details).toContain('3.1.6');
	});

	test('a keyless signer reads as its subject and issuer', () => {
		const cell = signed({ state: 'verified', signer: KEYLESS, ...CHECKED });
		expect(cell.details).toContain(KEYLESS);
	});

	test('a failed check gives its reason; a signature that is missing or not trusted gives its check', () => {
		const failed = signed({ state: 'failed', reason: REASON, ...CHECKED });
		expect(failed.summary).toBe('Technical details');
		expect(failed.details).toContain(REASON);
		expect(failed.details).toMatch(CHECK_TIME);
		for (const state of ['not_signed', 'untrusted'] as const) {
			const cell = signed({ state, ...CHECKED });
			expect(cell.details, state).toMatch(CHECK_TIME);
			expect(cell.details, state).toContain('47');
			expect(cell.details, state).toContain('3.1.6');
			expect(cell.details, state).not.toContain(FINGERPRINT);
		}
	});

	test('a state without a check has no technical details', () => {
		for (const state of ['not_checked', 'no_policy', 'pending'] as const) {
			expect(signed({ state }).details, state).toBeNull();
		}
	});
});
