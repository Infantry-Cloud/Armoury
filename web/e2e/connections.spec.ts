// Story 2.2 (AC 1, AC 2): in Settings → Connections an admin tests a registry that does not answer;
// the form names the failure, Save stores nothing, and no credential reaches the page.
// Story 3.1 (AC 3, AC 5): the admin adds a cluster, sees its token one time and revokes it.
// Story 3.2 (AC 6): the token shows in the helm one-liner with the agent address, with Copy ("Copied" for 2 s).
// NOTE: it signs in once per run; the address limit allows 20 attempts in 15 minutes.
import { expect, test } from '@playwright/test';
import type { components } from '../src/lib/api/schema';
import { SESSION_COOKIE as COOKIE, bootstrapAdmin } from './cluster';

// NOTE: reading the credential through kubectl can take 10-20 s against a remote cluster.
test.describe.configure({ timeout: 120_000 });

const CONNECTIONS = '/api/v1/connections';
const CLUSTERS = '/api/v1/clusters';
// `.invalid` never resolves (RFC 2606), so the test fails the same way with or without egress.
const UNREACHABLE = 'https://registry.invalid';
const ONE_LINER =
	'helm install armoury-agent oci://ghcr.io/infantry-cloud/charts/armoury-agent --namespace armoury-agent --create-namespace';
const TRUST =
	'Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own.';

test('an admin tests an unreachable registry, then adds and revokes a cluster', async ({
	browser,
	baseURL,
	request
}) => {
	const admin = bootstrapAdmin();
	const signedIn = await request.post('/api/v1/sessions', {
		data: { username: admin.username, password: admin.password }
	});
	expect(signedIn.status()).toBe(201);
	const session = new RegExp(`${COOKIE}=([0-9a-f]{64})`).exec(
		signedIn.headers()['set-cookie'] ?? ''
	)?.[1];
	expect(session).toBeDefined();
	const headers = { cookie: `${COOKIE}=${session}` };
	// Copy writes to the clipboard, and the test reads it back.
	const context = await browser.newContext({ permissions: ['clipboard-read', 'clipboard-write'] });
	const url = new URL(baseURL ?? '');
	await context.addCookies([
		{
			name: COOKIE,
			value: session ?? '',
			url: url.origin,
			httpOnly: true,
			secure: url.protocol === 'https:',
			sameSite: 'Strict'
		}
	]);
	// NOTE: a cluster row is never deleted, so each run adds one with its own name.
	const cluster = `e2e-${Date.now()}`;
	// A failed assertion must not leave the session or a live token in the deployment.
	try {
		const page = await context.newPage();
		// The page clock flows as real time until the Copy check pauses it.
		await page.clock.install();
		await page.goto('/settings/connections');
		await page.getByRole('button', { name: 'Add a connection' }).click();
		await page.getByLabel('Registry URL').fill(UNREACHABLE);
		await page.getByLabel('Sign-in').selectOption('basic');
		await page.getByLabel('User name').fill('reader');
		const token = `token-${Date.now()}`;
		await page.getByLabel('Password or access token').fill(token);

		await page.getByRole('button', { name: 'Test connection' }).click();
		const failure = page.getByRole('alert');
		await expect(failure).toContainText('Armoury cannot reach the registry', { timeout: 60_000 });
		await page.getByRole('button', { name: 'Save' }).click();
		await expect(failure.filter({ hasText: 'cannot reach' })).toHaveCount(2, { timeout: 60_000 });
		await expect(page.locator('body')).not.toContainText(token);

		const listed = await request.get(CONNECTIONS, { headers });
		expect(listed.status()).toBe(200);
		const urls = ((await listed.json()) as { items: { url: string }[] }).items.map(
			(item) => item.url
		);
		const host = new URL(UNREACHABLE).host;
		expect(urls.some((saved) => new URL(saved).host === host)).toBe(false);

		await page.getByRole('button', { name: 'Add a cluster' }).click();
		await page.getByLabel('Cluster name').fill(cluster);
		await page.getByRole('button', { name: 'Add', exact: true }).click();
		await expect(page.getByText(`Enrolment token for ${cluster}`)).toBeVisible();
		const instance = await request.get('/api/v1/instance', { headers });
		const address = ((await instance.json()) as components['schemas']['Instance']).agent_address;
		expect(address, 'GET /api/v1/instance names the agent address').toMatch(/^[^\s:]+:\d+$/);
		const command = page.locator('code').filter({ hasText: ONE_LINER });
		const filled = `${ONE_LINER} --set controlPlane.address=${address} --set enrollment.token=`;
		// The placeholder form is visible too, so wait for the filled address before one read.
		await expect(command).toContainText(filled);
		await expect(command).toBeVisible();
		const text = (await command.textContent())?.trim() ?? '';
		expect(text.startsWith(filled), `${text} starts with ${filled}`).toBe(true);
		expect(text.slice(filled.length)).toMatch(/^armoury-enroll-v1\.[\w-]+\.[\w-]+$/);
		await expect(page.getByText(TRUST)).toBeVisible();
		const copy = page.getByRole('button', { name: 'Copy the install command' });
		const label = copy.locator('[aria-live="polite"]');
		// A paused page clock measures the 2 s exactly, whatever the load of the runner. The 10 s
		// margin keeps the pause time ahead of the page clock, which runs until the pause.
		await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 10_000);
		await copy.click();
		await expect(label).toHaveText('Copied');
		expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(text);
		await page.clock.runFor(1_999);
		await expect(label, '"Copied" still shows just before 2 s').toHaveText('Copied');
		await page.clock.runFor(1);
		await expect(label, '"Copied" ends at 2 s').toHaveText('Copy');
		await page.clock.resume();
		const row = page.getByRole('listitem', { name: cluster });
		await expect(row).toContainText('Waiting for its agent to enrol');

		await row.getByRole('button', { name: 'Revoke' }).click();
		await expect(row).toContainText('Revoke this cluster?');
		await row.getByRole('button', { name: 'Revoke' }).click();
		await expect(row).toContainText('Revoked');
		await expect(page.getByText(`Enrolment token for ${cluster}`)).toHaveCount(0);
		// A revoked cluster can get a new token, and it stays revoked until an agent enrols.
		await row.getByRole('button', { name: 'New token' }).click();
		await expect(page.getByText(`Enrolment token for ${cluster}`)).toBeVisible();
		await expect(page.locator('code').filter({ hasText: 'armoury-enroll-v1.' })).toBeVisible();
		await expect(row).toContainText('Revoked');
		// The token shows one time: after a reload it is gone.
		await page.reload();
		await expect(page.getByRole('listitem', { name: cluster })).toContainText('Revoked');
		await expect(page.locator('body')).not.toContainText('armoury-enroll-v1.');
	} finally {
		// A revocation withdraws any unused token of the run. It only warns, so it never hides the first failure.
		try {
			const listed = await request.get(CLUSTERS, { headers });
			const list = listed.ok()
				? ((await listed.json()) as components['schemas']['ClusterList'])
				: { items: [] };
			const id = list.items.find((item) => item.name === cluster)?.id;
			if (id !== undefined) {
				const revoked = await request.post(`${CLUSTERS}/${id}/revocations`, { headers });
				if (!revoked.ok())
					console.warn(`cleanup: revoking ${cluster} answered ${revoked.status()}`);
			}
		} finally {
			await request.delete('/api/v1/sessions/current', { headers });
			await context.close();
		}
	}
});
