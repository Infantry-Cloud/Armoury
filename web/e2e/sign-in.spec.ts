// Story 1.3: the bootstrap admin signs in on the sign-in page and signs out; a wrong credential
// gets one generic message; the API answers 401 with the error envelope without a session.
// It signs in 3 times per run: the address limit allows 20 attempts in 15 minutes.
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { SESSION_COOKIE as COOKIE, bootstrapAdmin } from './cluster';

// NOTE: reading the credential through kubectl can take 10-20 s against a remote cluster.
test.describe.configure({ timeout: 90_000 });

async function signIn(page: Page, username: string, password: string): Promise<void> {
	await page.goto('/sign-in');
	await page.getByLabel('Username').fill(username);
	await page.getByLabel('Password').fill(password);
	await page.getByRole('button', { name: 'Sign in' }).click();
}

// GET /api/v1/me with an explicit cookie, outside the browser.
const me = (request: APIRequestContext, session?: string) =>
	request.get('/api/v1/me', { headers: session ? { cookie: `${COOKIE}=${session}` } : {} });

async function expectUnauthenticated(response: Awaited<ReturnType<typeof me>>): Promise<void> {
	expect(response.status()).toBe(401);
	const body = await response.json();
	expect(body.error.code).toBe('unauthenticated');
	expect(typeof body.error.message).toBe('string');
}

test('the bootstrap admin signs in and signs out', async ({ page, context, request }) => {
	const admin = bootstrapAdmin();

	// A visitor without a session lands on the sign-in page.
	await page.goto('/');
	await expect(page).toHaveURL(/\/sign-in$/);
	await signIn(page, admin.username, admin.password);
	await expect(page).toHaveURL(/\/$/);
	await expect(page.getByText(admin.username).first()).toBeVisible();
	await expect(page.getByRole('button', { name: 'Sign out' })).toBeVisible();

	const cookies = (await context.cookies()).filter((cookie) => cookie.name === COOKIE);
	expect(cookies).toHaveLength(1);
	const [session] = cookies;
	expect(session).toMatchObject({ httpOnly: true, secure: true, sameSite: 'Strict', path: '/' });
	expect(session.value).toMatch(/^[0-9a-f]{64}$/);

	// No token in JavaScript-readable storage or cookies.
	const visible = await page.evaluate(() => ({
		cookie: document.cookie,
		stored: [localStorage, sessionStorage].flatMap((storage) =>
			Object.keys(storage).map((key) => `${key}=${storage.getItem(key)}`)
		)
	}));
	expect(visible.cookie).not.toContain(COOKIE);
	expect(visible.stored.filter((entry) => entry.includes(session.value))).toEqual([]);

	const user = await me(request, session.value);
	expect(user.status()).toBe(200);
	expect(await user.json()).toMatchObject({ username: admin.username, role: 'admin' });

	await page.getByRole('button', { name: 'Sign out' }).click();
	await expect(page).toHaveURL(/\/sign-in$/);
	expect((await context.cookies()).filter((cookie) => cookie.name === COOKIE)).toEqual([]);
	await expectUnauthenticated(await me(request, session.value));
});

test('a wrong credential gets one generic message', async ({ page, context }) => {
	const admin = bootstrapAdmin();
	const messages: string[] = [];
	for (const [username, password] of [
		[admin.username, `${admin.password}-wrong`],
		[`unknown-${Date.now()}`, admin.password]
	]) {
		await signIn(page, username, password);
		const alert = page.getByRole('alert');
		await expect(alert).toBeVisible();
		messages.push((await alert.innerText()).trim());
		await expect(page).toHaveURL(/\/sign-in$/);
	}
	expect(messages[0]).not.toBe('');
	expect(messages[1]).toBe(messages[0]);
	expect((await context.cookies()).filter((cookie) => cookie.name === COOKIE)).toEqual([]);
});

test('the API answers 401 with the error envelope without a session', async ({ request }) => {
	await expectUnauthenticated(await me(request));
	await expectUnauthenticated(await request.delete('/api/v1/sessions/current'));
});
