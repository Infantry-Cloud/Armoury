// Story 5.7 (AC 2, AC 3, FR15): Settings → Sources → Vendor statements (VEX): the document goes as its own bytes, the answer and each refusal in words, who can import, the documents and what each states.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { User } from '$lib/auth/session';
import { text } from '$lib/design/rendered';
import { vendorVex } from '$lib/messages/sources';
import Harness from '../../query-harness.svelte';
import Page from './+page.svelte';
import VendorStatements from './VendorStatements.svelte';
import {
	VEX_CAP,
	documentsKey,
	importDocument,
	loadDocuments,
	loadStatements,
	statementsKey,
	vexImportMutation,
	type VexDocument,
	type VexDocumentList,
	type VexStatement
} from './vendor-vex';

// Node's Request needs an absolute URL; the browser resolves the client's relative paths itself.
class OriginRequest extends Request {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(typeof input === 'string' ? new URL(input, 'http://armoury.test') : input, init);
	}
}
beforeEach(() => vi.stubGlobal('Request', OriginRequest));
afterEach(() => vi.unstubAllGlobals());

const DOCUMENT: VexDocument = {
	id: '019b4f3a-0000-7000-8000-000000000007',
	vendor: 'Acme Security',
	format: 'openvex',
	document_id: 'https://acme.example/vex/7',
	version: 2,
	issued_at: '2026-11-12T09:00:00Z',
	digest: `sha256:${'7'.repeat(64)}`,
	statements: 12,
	imported_at: '2026-12-25T10:00:00Z',
	imported_by: 'priya'
};
const file = (content = '{"a": 1}\n') => new File([content], 'vex.json');

/** A fetch that keeps each request and answers `status` with `body`. */
function answering(status: number, body: string) {
	const requests: Request[] = [];
	const fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
		requests.push(input instanceof Request ? input : new OriginRequest(String(input), init));
		return new Response(body, { status, headers: { 'content-type': 'application/json' } });
	}) as typeof globalThis.fetch;
	return { requests, fetch };
}
const refusal = (code: string, message: string) => JSON.stringify({ error: { code, message } });

test('the document goes as its own bytes and gives what was stored', async () => {
	const stored = { document: DOCUMENT, matched: 3 };
	const { requests, fetch } = answering(201, JSON.stringify(stored));
	expect(await importDocument(fetch, file(' {"é": 1}\n\n'))).toEqual(stored);
	const [request] = requests;
	expect([request.method, new URL(request.url).pathname]).toEqual([
		'POST',
		'/api/v1/vex-documents'
	]);
	expect(request.headers.get('content-type')).toBe('application/json');
	expect(await request.text()).toBe(' {"é": 1}\n\n');
});

test('a refusal says why, and a lost answer sends the reader to the list', async () => {
	const said = async (status: number, body: string) =>
		importDocument(answering(status, body).fetch, file()).catch((error: Error) => error.message);
	expect(await said(422, refusal('invalid_vex', 'The document has no statement.'))).toBe(
		'Nothing was imported. The document has no statement.'
	);
	expect(await said(409, refusal('vex_not_newer', 'Not newer.'))).toBe(
		'Nothing was imported. Not newer.'
	);
	expect(await said(504, '<html>Gateway Timeout</html>')).toBe(vendorVex.lostAnswer);
	expect(await said(201, '<html>')).toBe(vendorVex.lostAnswer);
	const reset = (async () => {
		throw new TypeError('network error');
	}) as typeof globalThis.fetch;
	await expect(importDocument(reset, file())).rejects.toThrow(vendorVex.lostAnswer);

	const { requests, fetch } = answering(201, '{}');
	const large = file();
	Object.defineProperty(large, 'size', { value: VEX_CAP + 1 });
	await expect(importDocument(fetch, large)).rejects.toThrow(
		'Nothing was imported. This document is larger than 10 MiB, the most an import takes.'
	);
	expect(requests).toHaveLength(0);
});

test('any outcome reads the documents, the claims of each finding and the audit trail again, and not the lists', async () => {
	const client = new QueryClient();
	const stale = [
		documentsKey(),
		statementsKey(DOCUMENT.id, 'c'),
		['findings', 'detail', 'a'],
		['evidence', 'entries', null]
	];
	const kept = ['findings', 'list', 'a'];
	for (const key of [...stale, kept]) client.setQueryData(key, {});
	await vexImportMutation(client, globalThis.fetch).onSettled();
	for (const key of stale) expect(client.getQueryState(key)?.isInvalidated, String(key)).toBe(true);
	// A claim never changes a status or a count.
	expect(client.getQueryState(kept)?.isInvalidated).toBe(false);
});

test('the lists ask for 25 a page after the cursor', async () => {
	const { requests, fetch } = answering(200, '{"items":[],"page":{"total":0}}');
	await loadDocuments(fetch);
	await loadDocuments(fetch, 'c1');
	await loadStatements(fetch, DOCUMENT.id, 'c2');
	expect(requests.map(({ url }) => url.replace('http://armoury.test/api/v1/', ''))).toEqual([
		'vex-documents?limit=25',
		'vex-documents?limit=25&cursor=c1',
		`vex-documents/${DOCUMENT.id}/statements?limit=25&cursor=c2`
	]);
});

test('the outcome of an import in words', () => {
	const says = (all: number, matched: number) => vendorVex.imported('Acme Security', all, matched);
	expect(says(12, 3)).toBe(
		'Imported from Acme Security: 12 statements. 3 match your software, 9 have no fleet match.'
	);
	expect(says(1, 1)).toBe('Imported from Acme Security: 1 statement. 1 matches your software.');
	expect(says(1, 0)).toBe('Imported from Acme Security: 1 statement. 1 has no fleet match.');
});

/** The section on the Sources page for `role`, with `list` as the documents. */
function section(role: User['role'], list: VexDocumentList): string {
	const client = new QueryClient();
	client.setQueryData(documentsKey(), list);
	const { body } = render(Harness, {
		props: {
			client,
			page: Page as unknown as Component<{ data: unknown }>,
			data: { user: { username: 'ada', role } }
		}
	});
	const from = body.indexOf('<section aria-labelledby="vendor-vex-title"');
	return body.slice(from, body.lastIndexOf('</section>'));
}
const NONE: VexDocumentList = { items: [], page: { total: 0 } };

test('an analyst or admin imports; an auditor reads who does', () => {
	for (const role of ['admin', 'analyst'] as const) {
		const body = section(role, NONE);
		expect(body, role).toMatch(/<input[^>]*type="file"/);
		const words = text(body);
		expect(words).toContain('VEX document OpenVEX 0.2.0 or CycloneDX 1.4 to 1.6, as JSON');
		expect(words).toContain('Armoury does not check who signed it. Import');
		expect(words).toContain('No vendor statements yet.');
	}
	const body = section('auditor', NONE);
	expect(body).not.toMatch(/<(input|button)\b/);
	expect(text(body)).toContain('An analyst or admin imports vendor statements.');
});

test('each document is a closed row with its vendor, format, dates, importer and whether it was replaced', () => {
	const older: VexDocument = {
		...DOCUMENT,
		id: '019b4f3a-0000-7000-8000-000000000006',
		format: 'cyclonedx',
		statements: 1,
		issued_at: undefined,
		replaced_by: DOCUMENT.id
	};
	const body = section('auditor', { items: [DOCUMENT, older], page: { total: 26 } });
	const rows = [...body.matchAll(/<button[^>]*data-vex-document[^>]*>([\s\S]*?)<\/button>/g)];
	expect(rows.map(([, inner]) => text(inner))).toEqual([
		'Acme Security 12 statements · OpenVEX · 12 Nov 2026 Imported by priya, 25 Dec 2026',
		'Acme Security 1 statement · CycloneDX Imported by priya, 25 Dec 2026 Replaced by a newer version'
	]);
	for (const [row] of rows) expect(row).toContain('aria-expanded="false"');
	expect(text(body)).toContain('of 26 · page 1 of 2');
});

test('a statement shows its vulnerability, status, products and what they match, or No fleet match', () => {
	const statement = (more: Partial<VexStatement>): VexStatement => ({
		vulnerability_id: 'CVE-2026-1',
		aliases: [],
		status: 'not_affected',
		stated_status: 'not_affected',
		stated_at: '2026-11-12T09:00:00Z',
		products: [{ name: 'pkg:npm/lib@1.0.0' }],
		product_count: 1,
		matches: [],
		...more
	});
	const client = new QueryClient();
	client.setQueryData(statementsKey(DOCUMENT.id), {
		items: [
			statement({
				products: [{ name: 'app 2', component: 'lib 1.0.0' }],
				product_count: 13,
				matches: [
					{ rule: 'image_digest', software: 3 },
					{ rule: 'purl_with_version', software: 1 }
				]
			}),
			statement({ vulnerability_id: 'GHSA-2', status: 'under_investigation' }),
			statement({ products: [], product_count: 0 })
		],
		page: { total: 3 }
	});
	const { body } = render(Harness, {
		props: {
			client,
			page: (($$renderer: never) =>
				(VendorStatements as unknown as (renderer: never, props: object) => void)($$renderer, {
					document: DOCUMENT
				})) as unknown as Component<{ data: unknown }>
		}
	});
	const items = [...body.matchAll(/<li[^>]*data-vex-statement[^>]*>([\s\S]*?)<\/li>/g)];
	expect(items.map(([, inner]) => text(inner))).toEqual([
		'CVE-2026-1 · Not impacted lib 1.0.0 in app 2 and 12 more products 3 pieces of software, matched by image digest 1 piece of software, matched by package and version (purl)',
		'GHSA-2 · Under investigation pkg:npm/lib@1.0.0 No fleet match',
		'CVE-2026-1 · Not impacted The statement names no product. No fleet match'
	]);
	expect(body).not.toContain('data-status-chip');
});
