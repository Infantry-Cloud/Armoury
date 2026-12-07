// Signs the bootstrap admin in through the API and opens a page with its session cookie (palette and Home specs).
import {
	expect,
	type APIRequestContext,
	type Browser,
	type BrowserContext,
	type Page
} from '@playwright/test';
import { SESSION_COOKIE as COOKIE, bootstrapAdmin } from './cluster';

export type AdminSession = {
	context: BrowserContext;
	page: Page;
	/** The session cookie as a request header, for `page.request` calls. */
	headers: Record<string, string>;
};

export async function signInAdmin(
	browser: Browser,
	baseURL: string | undefined,
	request: APIRequestContext
): Promise<AdminSession> {
	const admin = bootstrapAdmin();
	const signedIn = await request.post('/api/v1/sessions', {
		data: { username: admin.username, password: admin.password }
	});
	expect(signedIn.status()).toBe(201);
	const session = new RegExp(`${COOKIE}=([0-9a-f]{64})`).exec(
		signedIn.headers()['set-cookie'] ?? ''
	)?.[1];
	expect(session).toBeDefined();
	const context = await browser.newContext();
	// The Secure flag only where the origin is https; the server reads the value alone.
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
	const page = await context.newPage();
	await page.setViewportSize({ width: 1280, height: 800 });
	return { context, page, headers: { cookie: `${COOKIE}=${session}` } };
}

/** Signs the session out and closes its context. */
export async function signOut(session: AdminSession | undefined) {
	await session?.page.request.delete('/api/v1/sessions/current', { headers: session.headers });
	await session?.context.close();
}
