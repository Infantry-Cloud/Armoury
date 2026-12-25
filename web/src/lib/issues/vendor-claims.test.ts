// Story 5.7 (FR15, UX-DR16): what vendors say in the Review tab: the vendor, the statement, the reason with its term, the document and the rule, in text and never as a status chip.
import { readFileSync } from 'node:fs';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { text } from '$lib/design/rendered';
import {
	JUSTIFICATION_WORDS,
	MATCH_RULE_WORDS,
	VENDOR_STATUS_WORDS,
	vendorClaims
} from '$lib/messages/review';
import type { FindingGroup, VendorClaim } from './issues';
import { CLAIM } from './vendor-claim-fixture';
import VendorClaims from './VendorClaims.svelte';

const ISSUE = { id: 'd', vulnerability_id: 'CVE-2026-d', places: 14 } as FindingGroup;
const block = (claims: VendorClaim[], issue = ISSUE) =>
	render(VendorClaims, { props: { claims, issue } }).body;
const reader = (file: string) =>
	readFileSync(
		new URL(`../../../../control-plane/src/triage/vendor/${file}`, import.meta.url),
		'utf8'
	);
const lines = (html: string) =>
	[...html.matchAll(/<p\b[^>]*>([\s\S]*?)<\/p>/g)].map(([, inner]) => text(inner));

test('a claim names its vendor and date, its places, its reason, its document, its rule and the ID that the vendor uses', () => {
	const body = block([CLAIM]);
	expect(text(body)).toMatch(/^What vendors say \(VEX\) /);
	expect(lines(body)).toEqual([
		'Not impacted — per ACME VEX, 12 Nov 2026',
		'For 3 of 14 places',
		'The product never runs the vulnerable code. vulnerable_code_not_in_execute_path',
		'&lt;b>ADV-7&lt;/b>: lookup off',
		'https://acme.example/vex/7, version 2 · Matched by image digest · The vendor names it GHSA-d · Imported by priya, 25 Dec 2026',
		'A vendor’s statement never sets the review status. Only a person’s decision does.'
	]);
	expect(body, 'a chip is a person’s decision').not.toContain('data-status-chip');
	expect(body).not.toMatch(/<(button|a|input)\b/);
});

test('each claim of each vendor shows; what a claim does not have leaves no empty line', () => {
	const beta: VendorClaim = {
		...CLAIM,
		vendor: 'Beta',
		status: 'affected',
		stated_status: 'exploitable',
		justification: undefined,
		text: undefined,
		vulnerability_id: ISSUE.vulnerability_id,
		rule: 'purl_without_version',
		places: 14,
		// Without a time of the vendor, the import's stands for it and says so.
		stated_at: CLAIM.document.imported_at,
		document: { ...CLAIM.document, document_id: undefined, version: 1 }
	};
	const body = block([CLAIM, beta]);
	expect(body.match(/data-vendor-claim\b(?!s)/g)).toHaveLength(2);
	expect(lines(body).slice(5)).toEqual([
		'Impacted — per Beta VEX, imported 25 Dec 2026',
		'For all 14 places',
		'A document without an ID, version 1 · Matched by package, any version (purl) · Imported by priya, 25 Dec 2026',
		'A vendor’s statement never sets the review status. Only a person’s decision does.'
	]);
});

test('the words of each status, rule and reason', () => {
	expect(VENDOR_STATUS_WORDS).toEqual({
		not_affected: 'Not impacted',
		affected: 'Impacted',
		fixed: 'Fixed',
		under_investigation: 'Under investigation'
	});
	expect(Object.keys(MATCH_RULE_WORDS).map((rule) => vendorClaims.matched(rule as never))).toEqual([
		'Matched by image digest',
		'Matched by package and version (purl)',
		'Matched by package, any version (purl)'
	]);
	expect(vendorClaims.places(1, 1)).toBe('For the only place');
	// The codes that the readers of the server store: 5 of OpenVEX and 9 of CycloneDX.
	const codes = [
		...(/JUSTIFICATIONS: [^=]+= \[([^\]]+)\]/.exec(reader('openvex.rs'))?.[1] ?? '').matchAll(
			/"(\w+)"/g
		),
		...(/fn code\(self\)[\s\S]+?\n {4}\}/.exec(reader('cyclonedx/source.rs'))?.[0] ?? '').matchAll(
			/"(\w+)"/g
		)
	].map(([, code]) => code);
	expect(codes).toHaveLength(14);
	expect(Object.keys(JUSTIFICATION_WORDS).sort()).toEqual(codes.sort());
	for (const words of Object.values(JUSTIFICATION_WORDS)) expect(words).toMatch(/^[A-Z].*\.$/);
});
