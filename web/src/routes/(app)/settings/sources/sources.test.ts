// Story 4.6 (AC 1, FR10): Settings → Sources imports an offline bundle: the file goes as the request body, the
// answer lists each component, a refusal shows the API reason, and only an admin gets the import control.
// Story 4.7 (AC 3, UX-DR15): every role reads each feed's versions, last success and last failure; DW-175.
// Story 4.9 (AC 7): the end-of-life data is listed as "End-of-life data (endoflife.date)".
// Story 4.13 (AC 2): the OSV feed says whether OSV adds findings of its own in this instance's mode.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import { text } from '$lib/design/rendered';
import { ApiError } from '$lib/envelope';
import { componentLine } from '$lib/messages/sources';
import { postureKey } from '$lib/posture/posture';
import Harness from '../../query-harness.svelte';
import Page from './+page.svelte';
import FeedStatus from './FeedStatus.svelte';
import ImportResult from './ImportResult.svelte';
import {
	BUNDLE_CAP,
	type FeedBundleImport,
	type FeedList,
	feedsKey,
	importBundle,
	importMutation
} from './sources';

const IMPORTED: FeedBundleImport = {
	manifest_digest: `sha256:${'a'.repeat(64)}`,
	created_at: '2026-12-17T09:00:00Z',
	components: [
		{ name: 'grype_db', version: 'v6.1.10_2026-12-16T06:20:24Z', outcome: 'activated' },
		{ name: 'kev', version: '2026.12.16', outcome: 'activated' },
		{ name: 'epss', version: '2026-12-16', outcome: 'activated' },
		{ name: 'cve_list', version: '2026-12-17', outcome: 'unchanged' },
		{ name: 'osv', version: '2026-12-16T08:00:00Z', outcome: 'activated' },
		{ name: 'end_of_life', version: '2026-12-16T00:07:21Z', outcome: 'activated' }
	]
};

/** A fetch that records each request and answers `status` with `body`. */
function answering(status: number, body: unknown) {
	const requests: Request[] = [];
	const fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
		// The app calls a path on its own origin; Node's Request needs an absolute URL.
		requests.push(new Request(new URL(String(input), 'http://localhost'), init));
		return new Response(JSON.stringify(body), {
			status,
			headers: { 'content-type': 'application/json' }
		});
	};
	return { requests, fetch: fetch as typeof globalThis.fetch };
}

test('the import sends the file itself as the body and gives each component', async () => {
	const { requests, fetch } = answering(201, IMPORTED);
	const file = new File([new Uint8Array([1, 2, 3, 250])], 'fleet.tar');
	expect(await importBundle(file, fetch)).toEqual(IMPORTED);
	expect(requests).toHaveLength(1);
	const [request] = requests;
	expect(request.method).toBe('POST');
	expect(new URL(request.url, 'http://localhost').pathname).toBe('/api/v1/feed-bundles');
	expect(request.headers.get('content-type')).toBe('application/octet-stream');
	expect([...new Uint8Array(await request.arrayBuffer())]).toEqual([1, 2, 3, 250]);
});

test('a refused import throws the API reason', async () => {
	const message = 'This bundle is not newer than the active feeds';
	const { fetch } = answering(409, { error: { code: 'bundle_not_newer', message } });
	const refused = importBundle(new File([new Uint8Array([1])], 'old.tar'), fetch);
	await expect(refused).rejects.toBeInstanceOf(ApiError);
	await expect(refused).rejects.toMatchObject({ status: 409, message });
});

/** The Sources page for `user`. */
function page(user: User): string {
	const { body } = render(Harness, {
		props: {
			client: new QueryClient(),
			page: Page as unknown as Component<{ data: unknown }>,
			data: { user }
		}
	});
	return body;
}

test('only an admin gets the bundle file input and its Import', () => {
	// The vendor statements have their own import, for an analyst too (Story 5.7).
	const bundle = (role: User['role']) => {
		const body = page({ username: 'ada', role });
		const from = body.indexOf('aria-labelledby="bundle-title"');
		return body.slice(from, body.indexOf('</section>', from));
	};
	const admin = bundle('admin');
	expect(admin).toMatch(/<input[^>]*type="file"/);
	expect(admin).toMatch(
		/<button\b[^>]*>\s*(?:<!--[^>]*-->\s*)*Import\s*(?:<!--[^>]*-->\s*)*<\/button>/
	);
	for (const role of ['analyst', 'auditor'] as const) {
		expect(bundle(role), role).toContain('An admin imports offline feed bundles.');
		expect(bundle(role), role).not.toMatch(/<input|<button/);
	}
});

test('each component of the answer reads as its plain words, version and outcome', () => {
	expect(componentLine('cve_list', '2026-12-17', 'unchanged')).toBe(
		'CVE records (CVE List): 2026-12-17, unchanged'
	);
	expect(componentLine('grype_db', 'v6.1.10_2026-12-16T06:20:24Z', 'activated')).toBe(
		'Vulnerability data (Grype DB): v6.1.10_2026-12-16T06:20:24Z, activated'
	);
});

test('the result lists each component with its version and outcome, and no alert', () => {
	const { body } = render(ImportResult, { props: { imported: IMPORTED } });
	const lines = [...body.matchAll(/<li>([\s\S]*?)<\/li>/g)].map(([, inner]) => text(inner));
	expect(lines).toEqual([
		'Vulnerability data (Grype DB): v6.1.10_2026-12-16T06:20:24Z, activated',
		'Exploited list (KEV): 2026.12.16, activated',
		'Exploit prediction (EPSS): 2026-12-16, activated',
		'CVE records (CVE List): 2026-12-17, unchanged',
		'Open source advisories (OSV): 2026-12-16T08:00:00Z, activated',
		'End-of-life data (endoflife.date): 2026-12-16T00:07:21Z, activated'
	]);
	expect(text(body)).toContain('The bundle is imported.');
	expect(body).not.toContain('role="alert"');
});

test('a refused import shows the API reason as an alert, and no result', () => {
	const message = 'signed by a key that this instance does not trust';
	const error = new ApiError(400, message, 'POST /api/v1/feed-bundles');
	const { body } = render(ImportResult, { props: { error } });
	const alert = body.match(/<p[^>]*role="alert"[^>]*>([\s\S]*?)<\/p>/);
	expect(alert && text(alert[1])).toBe(message);
	expect(body).not.toContain('role="status"');
});

test('any outcome of an import refreshes the posture and the feed status', async () => {
	const client = new QueryClient();
	client.setQueryData(postureKey, { as_of: '2026-12-17T09:00:00Z' });
	client.setQueryData(feedsKey, { as_of: '2026-12-17T09:00:00Z' });
	await importMutation(client, globalThis.fetch).onSettled();
	expect(client.getQueryState(postureKey)?.isInvalidated).toBe(true);
	expect(client.getQueryState(feedsKey)?.isInvalidated).toBe(true);
});

test('DW-175: a bundle above 8 GiB is refused before the upload, and a lost answer says the import may finish', async () => {
	const { requests, fetch } = answering(201, IMPORTED);
	const large = new File([], 'big.tar');
	Object.defineProperty(large, 'size', { value: BUNDLE_CAP + 1 });
	await expect(importBundle(large, fetch)).rejects.toMatchObject({
		message: 'This bundle is larger than 8 GiB, the most an import takes.'
	});
	expect(requests).toHaveLength(0);
	const reset = (async () => {
		throw new TypeError('network error');
	}) as typeof globalThis.fetch;
	const lost = importBundle(new File([new Uint8Array([1])], 'b.tar'), reset);
	await expect(lost).rejects.toBeInstanceOf(ApiError);
	await expect(lost).rejects.toMatchObject({
		message: expect.stringContaining('Another import may be running, or the answer was lost')
	});
	const proxy = (async () =>
		new Response('<html>Gateway Timeout</html>', { status: 504 })) as typeof globalThis.fetch;
	await expect(importBundle(new File([new Uint8Array([1])], 'b.tar'), proxy)).rejects.toMatchObject(
		{
			status: 504,
			message: expect.stringContaining('an import that started still finishes')
		}
	);
	const ingress = (async () =>
		new Response('<html>413 Request Entity Too Large</html>', {
			status: 413
		})) as typeof globalThis.fetch;
	const tooLarge = importBundle(new File([new Uint8Array([1])], 'b.tar'), ingress);
	await expect(tooLarge).rejects.toMatchObject({ status: 413 });
	await expect(tooLarge).rejects.not.toMatchObject({
		message: expect.stringContaining('still finishes')
	});
});

const FEEDS: FeedList = {
	as_of: '2026-12-17T12:00:00Z',
	air_gapped: true,
	osv_mode: 'ids',
	feeds: [
		{
			feed: 'vulnerability_db',
			versions: [
				{ version: 'v6.1.10_2026-12-16T06:20:24Z', as_of: '2026-12-16T08:00:00Z' },
				{ version: 'v6.1.10_2026-12-15T06:20:24Z', as_of: '2026-12-15T08:00:00Z' }
			],
			last_success: '2026-12-17T11:00:00Z',
			last_failure: { at: '2026-12-17T09:00:00Z', reason: 'the DB archive: its checksum differs' }
		},
		{ feed: 'cve_list', versions: [] },
		{
			feed: 'end_of_life',
			versions: [{ version: '2026-12-16T00:07:21Z', as_of: '2026-12-16T06:00:00Z' }],
			last_success: '2026-12-16T06:00:00Z',
			last_failure: { at: '2026-12-17T11:00:00Z', reason: 'its schema_version "2.0.0" is not 1.x' }
		},
		{
			feed: 'bundle',
			// A re-imported bundle repeats its digest: both rows stay.
			versions: [
				{ version: `sha256:${'a'.repeat(64)}`, as_of: '2026-12-16T09:00:00Z' },
				{ version: `sha256:${'a'.repeat(64)}`, as_of: '2026-12-16T09:00:00Z' }
			]
		}
	]
};

test('the feed status: each feed in words, its last success and failure with the reason, and its versions', () => {
	const { body } = render(FeedStatus, { props: { list: FEEDS } });
	const feeds = [
		...body.matchAll(
			/<li [^>]*data-feed="[^"]*"[^>]*>([\s\S]*?)(?=<li [^>]*data-feed=|<\/ul>\s*(?:<!--[^>]*-->\s*)*$)/g
		)
	].map(([, inner]) => text(inner));
	expect(feeds).toEqual([
		'Vulnerability data (Grype DB) Last success 1 h ago Last failure 3 h ago: the DB archive: its checksum differs v6.1.10_2026-12-16T06:20:24Z · 16 Dec v6.1.10_2026-12-15T06:20:24Z · 15 Dec',
		'CVE records (CVE List) Last success: not since the start Last failure: not since the start No version yet',
		'End-of-life data (endoflife.date) Last success 30 h ago Last failure 1 h ago: its schema_version "2.0.0" is not 1.x 2026-12-16T00:07:21Z · 16 Dec',
		`Offline update (feed bundle) Last success: not since the start Last failure: not since the start sha256:${'a'.repeat(64)} · 16 Dec sha256:${'a'.repeat(64)} · 16 Dec`
	]);
	expect(body).toContain('aria-label="Vulnerability data (Grype DB) versions"');
});

test('every role reads the feed status; it loads with the page', () => {
	for (const role of ['admin', 'analyst', 'auditor'] as const) {
		expect(page({ username: 'ada', role }), role).toContain('Feed status');
	}
});

test('Stories 4.13 and 4.14: the OSV feed says in plain words what its mode adds', () => {
	const osv = { feed: 'osv' as const, versions: [] };
	const note = (osv_mode: FeedList['osv_mode']) => {
		const { body } = render(FeedStatus, { props: { list: { ...FEEDS, osv_mode, feeds: [osv] } } });
		const found = body.match(/<p[^>]*data-osv-mode="[^"]*"[^>]*>([\s\S]*?)<\/p>/);
		return found && text(found[1]);
	};
	expect(note('ids')).toBe(
		'Asks OSV only about vulnerabilities that Grype found, so OSV adds no findings of its own.'
	);
	for (const mode of ['fleet', 'full'] as const) {
		expect(note(mode)).toBe(
			'Also finds vulnerabilities that Grype misses in npm, PyPI, Go, crates.io, Maven, NuGet, RubyGems and Packagist packages.'
		);
	}
	// No other feed carries the note.
	const { body } = render(FeedStatus, { props: { list: FEEDS } });
	expect(body).not.toContain('data-osv-mode');
});
