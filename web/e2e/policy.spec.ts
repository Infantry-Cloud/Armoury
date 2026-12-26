// Story 4.10 (AC 2, D3): Settings → Policy saves each add and remove at once with the version it replaces, shows the
// saved list, and shows a refusal inline, then reads the policy again. Every policy answer is a stub through
// `page.route`, so the cluster's policy does not change.
import { expect, test, type Page, type Route } from '@playwright/test';
import { closeAdmin, openAdmin, type AdminSession } from './session';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const POLICY = '**/api/v1/signature-policy';
const PEM =
	'-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE\n-----END PUBLIC KEY-----\n';
const FINGERPRINT = `sha256:${'5e'.repeat(32)}`;
const ISSUER = 'https://token.actions.githubusercontent.com';
const SUBJECT = 'https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1';
const OTHER = 'https://github.com/acme/other/.github/workflows/release.yml@refs/tags/v2';
const THIRD = 'https://github.com/acme/third/.github/workflows/release.yml@refs/tags/v3';
const CHANGED = 'Another admin changed the signature policy. Read it again, then save.';

type Signer = {
	kind: string;
	public_key?: string;
	fingerprint?: string;
	issuer?: string;
	subject?: string;
};
type Policy = { version: number; source: string; signers: Signer[]; changed_by?: string };

let session: AdminSession;
let page: Page;
/** What the stubbed API holds, and each `PUT` body in order. */
let stored: Policy;
let saves: { version: number; signers: Signer[] }[];
/** The next `PUT` answers 409 and another admin's policy becomes the stored one. */
let refuseNext: Policy | undefined;

const keyless = (subject: string): Signer => ({ kind: 'keyless', issuer: ISSUER, subject });
const escaped = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

test.beforeAll(async ({ browser, baseURL, request }) => {
	session = await openAdmin(browser, baseURL, request);
	page = session.page;
	stored = { version: 0, source: 'settings', signers: [] };
	saves = [];
	await page.route(POLICY, (route: Route) => {
		if (route.request().method() !== 'PUT') return route.fulfill({ json: stored });
		const body = route.request().postDataJSON() as (typeof saves)[number];
		saves.push(body);
		if (refuseNext) {
			stored = refuseNext;
			refuseNext = undefined;
			return route.fulfill({
				status: 409,
				json: { error: { code: 'policy_changed', message: CHANGED } }
			});
		}
		// As the API does: the next version, each key with its fingerprint.
		const signers = body.signers.map((signer) =>
			signer.kind === 'key' ? { ...signer, fingerprint: FINGERPRINT } : signer
		);
		stored = { version: body.version + 1, source: 'settings', signers, changed_by: 'admin' };
		return route.fulfill({ json: stored });
	});
	await page.goto('/settings/policy');
});

test.afterAll(async () => {
	await closeAdmin(session);
});

const form = (title: string) => page.locator('form', { hasText: title });
const empty = () => page.locator('[data-policy-empty]');
const signers = () => page.getByRole('list', { name: 'Trusted signers' }).getByRole('listitem');

test('each add is saved at once with the version that it replaces', async () => {
	await expect(empty()).toContainText('No trusted signers.');
	await form('Add a public key').getByLabel('Public key (PEM)').fill(PEM);
	await form('Add a public key').getByRole('button', { name: 'Add' }).click();
	await expect(signers()).toHaveText([new RegExp(FINGERPRINT)]);
	await expect(page.getByText(/Version 1\b/)).toBeVisible();
	expect(saves).toEqual([{ version: 0, signers: [{ kind: 'key', public_key: PEM }] }]);

	// The second save replaces version 1, the answer of the first: the stored list, then the new signer.
	await form('Add a keyless signer').getByLabel('OIDC issuer').fill(ISSUER);
	await form('Add a keyless signer').getByLabel('Subject').fill(SUBJECT);
	await form('Add a keyless signer').getByRole('button', { name: 'Add' }).click();
	await expect(signers()).toHaveCount(2);
	await expect(page.getByText(/Version 2\b/)).toBeVisible();
	expect(saves[1]).toEqual({
		version: 1,
		signers: [{ kind: 'key', public_key: PEM }, keyless(SUBJECT)]
	});
});

test('a refused save shows its reason and reads the policy again', async () => {
	// Another admin replaced the list first: this remove is refused.
	refuseNext = {
		version: 3,
		source: 'settings',
		signers: [keyless(OTHER), keyless(THIRD)],
		changed_by: 'grace'
	};
	await page.getByRole('button', { name: `Remove ${FINGERPRINT}` }).click();
	await expect(page.getByRole('alert')).toHaveText(CHANGED);
	// The clicked signer, and only it, leaves the list that this save replaces.
	expect(saves[2]).toEqual({ version: 2, signers: [keyless(SUBJECT)] });
	await expect(signers()).toHaveText([new RegExp(escaped(OTHER)), new RegExp(escaped(THIRD))]);
	await expect(page.getByText(/Version 3\b/)).toBeVisible();

	// The next save replaces the version that was read again; the last signer, not the first, leaves.
	await page.getByRole('button', { name: `Remove ${THIRD} (${ISSUER})`, exact: true }).click();
	await expect(signers()).toHaveText([new RegExp(escaped(OTHER))]);
	await expect(page.getByText(/Version 4\b/)).toBeVisible();
	await expect(page.getByRole('alert')).toHaveCount(0);
	expect(saves[3]).toEqual({ version: 3, signers: [keyless(OTHER)] });

	await page.getByRole('button', { name: `Remove ${OTHER} (${ISSUER})`, exact: true }).click();
	await expect(empty()).toContainText('No trusted signers.');
	expect(saves[4]).toEqual({ version: 4, signers: [] });
});
