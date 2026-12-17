// Story 4.6 (AC 1, FR10): Settings → Sources imports an offline bundle: the file goes as the request body, the
// answer lists each component, a refusal shows the API reason, and only an admin gets the import control.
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
import ImportResult from './ImportResult.svelte';
import { type FeedBundleImport, importBundle, importMutation } from './sources';

const IMPORTED: FeedBundleImport = {
	manifest_digest: `sha256:${'a'.repeat(64)}`,
	created_at: '2026-12-17T09:00:00Z',
	components: [
		{ name: 'grype_db', version: 'v6.1.10_2026-12-16T06:20:24Z', outcome: 'activated' },
		{ name: 'kev', version: '2026.12.16', outcome: 'activated' },
		{ name: 'epss', version: '2026-12-16', outcome: 'activated' },
		{ name: 'cve_list', version: '2026-12-17', outcome: 'unchanged' },
		{ name: 'osv', version: '2026-12-16T08:00:00Z', outcome: 'activated' }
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

test('only an admin gets the file input and Import', () => {
	const admin = page({ username: 'ada', role: 'admin' });
	expect(admin).toMatch(/<input[^>]*type="file"/);
	expect(admin).toMatch(
		/<button\b[^>]*>\s*(?:<!--[^>]*-->\s*)*Import\s*(?:<!--[^>]*-->\s*)*<\/button>/
	);
	for (const role of ['analyst', 'auditor'] as const) {
		const body = page({ username: 'ada', role });
		expect(body, role).not.toMatch(/<input[^>]*type="file"/);
		expect(body, role).not.toMatch(/<button\b[^>]*>[^<]*Import/);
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
		'Open source advisories (OSV): 2026-12-16T08:00:00Z, activated'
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

test('any outcome of an import refreshes the posture', async () => {
	const client = new QueryClient();
	client.setQueryData(postureKey, { as_of: '2026-12-17T09:00:00Z' });
	await importMutation(client, globalThis.fetch).onSettled();
	expect(client.getQueryState(postureKey)?.isInvalidated).toBe(true);
});
