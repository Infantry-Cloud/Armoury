// Story 4.10 (AC 2; UX-DR28, UX-DR31, PROC2): Settings → Policy shows the signature policy to every role, only an admin gets the add and remove controls, a policy from the Helm values is read-only for everyone, and a save sends the version that it replaces.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import { controls, text } from '$lib/design/rendered';
import { ApiError } from '$lib/envelope';
import Harness from '../../query-harness.svelte';
import Page from './+page.svelte';
import {
	policyKey,
	savePolicy,
	withSigner,
	withoutSigner,
	type SignaturePolicy as Policy,
	type Signer
} from './policy';

const FINGERPRINT = `sha256:${'5e'.repeat(32)}`;
const ISSUER = 'https://token.actions.githubusercontent.com';
const SUBJECT = 'https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1';
const PEM =
	'-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE\n-----END PUBLIC KEY-----\n';
const NONE: Policy = { version: 0, source: 'settings', signers: [] };
const TWO: Policy = {
	version: 3,
	source: 'settings',
	signers: [
		{ kind: 'key', public_key: PEM, fingerprint: FINGERPRINT },
		{ kind: 'keyless', issuer: ISSUER, subject: SUBJECT }
	],
	changed_at: '2026-12-07T11:55:00Z',
	changed_by: 'ada'
};
const EMPTY_WORDS = 'No trusted signers. Armoury checks no signatures until you add one.';
const HELM_WORDS = 'Set in Helm values (control-plane.signatures.trustedSigners). Change it there.';

/** The Policy panel for `role` with `policy` in the cache. */
async function panel(role: User['role'], policy: Policy): Promise<string> {
	const client = new QueryClient();
	client.setQueryData(policyKey, policy);
	const user: User = { username: 'ada', role };
	const page = Page as unknown as Component<{ data: unknown }>;
	return render(Harness, { props: { client, page, data: { user } } }).body;
}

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

test('with no signer the panel says that nothing is checked, and an admin gets both add forms', async () => {
	const body = await panel('admin', NONE);
	const words = text(body);
	expect(words).toContain('Signature policy');
	expect(words).toContain(EMPTY_WORDS);
	expect(words).toContain('Add a public key');
	expect(words).toContain('Add a keyless signer');
	expect(words).toContain('OIDC issuer');
	expect(words).toContain('Subject');
	// The PEM field, and the issuer and the subject.
	expect(body).toMatch(/<textarea\b/);
	expect(body.match(/<input\b/g)?.length).toBeGreaterThanOrEqual(2);
	expect(words).not.toContain(HELM_WORDS);
});

test('every role reads each signer: a key by its fingerprint, a keyless signer by subject and issuer', async () => {
	for (const role of ['admin', 'analyst', 'auditor'] as const) {
		const words = text(await panel(role, TWO));
		expect(words, role).toContain(FINGERPRINT);
		expect(words, role).toContain(SUBJECT);
		expect(words, role).toContain(ISSUER);
		expect(words, role).not.toContain(EMPTY_WORDS);
	}
});

test('analysts and auditors get no add or remove control; an admin can remove each signer', async () => {
	for (const role of ['analyst', 'auditor'] as const) {
		for (const policy of [NONE, TWO]) {
			const body = await panel(role, policy);
			expect(controls(body), role).toEqual([]);
			expect(text(body), role).not.toContain('Add a public key');
			expect(text(body), role).not.toContain('Add a keyless signer');
		}
		expect(text(await panel(role, NONE)), role).toContain(EMPTY_WORDS);
	}
	const removes = controls(await panel('admin', TWO)).filter((control) =>
		control.startsWith('button:Remove')
	);
	expect(removes).toHaveLength(2);
});

test('a policy from the Helm values is read-only for an admin too, and names the value', async () => {
	const helm: Policy = { ...TWO, source: 'helm', changed_by: undefined };
	for (const role of ['admin', 'analyst', 'auditor'] as const) {
		const body = await panel(role, helm);
		expect(controls(body), role).toEqual([]);
		expect(text(body), role).toContain(HELM_WORDS);
		expect(text(body), role).toContain(FINGERPRINT);
	}
});

test('a save sends the version that it replaces and the full signer list', async () => {
	const saved: Policy = { ...TWO, version: 4, signers: [TWO.signers[1]] };
	const { requests, fetch } = answering(200, saved);
	const signers: Signer[] = [{ kind: 'keyless', issuer: ISSUER, subject: SUBJECT }];
	expect(await savePolicy({ version: 3, signers }, fetch)).toEqual(saved);
	expect(requests).toHaveLength(1);
	const [request] = requests;
	expect(request.method).toBe('PUT');
	expect(new URL(request.url).pathname).toBe('/api/v1/signature-policy');
	expect(request.headers.get('content-type')).toContain('application/json');
	expect(await request.json()).toEqual({ version: 3, signers });
});

test('a refused save throws the API reason, for the inline error', async () => {
	const message = 'Another admin changed the signature policy. Read it again, then save.';
	const { fetch } = answering(409, { error: { code: 'policy_changed', message } });
	const refused = savePolicy({ version: 3, signers: [] }, fetch);
	await expect(refused).rejects.toBeInstanceOf(ApiError);
	await expect(refused).rejects.toMatchObject({ status: 409, message });
});

test('an add sends every signer and the new one; a remove sends every signer but that one', async () => {
	const key = { kind: 'key' as const, public_key: PEM };
	const keyless = { kind: 'keyless' as const, issuer: ISSUER, subject: SUBJECT };
	const other = { kind: 'keyless' as const, issuer: ISSUER, subject: `${SUBJECT}-2` };
	expect(withSigner(TWO.signers, other)).toEqual([key, keyless, other]);
	expect(withoutSigner(TWO.signers, 0)).toEqual([keyless]);
	expect(withoutSigner(TWO.signers, 1)).toEqual([key]);
});
