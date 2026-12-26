// Opens a page with a session of the bootstrap admin, which signed in through the API.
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

// NOTE: the spec files of a worker share one session: the address limit allows 20 sign-ins in 15 minutes.
let shared: string | undefined;

async function signIn(request: APIRequestContext): Promise<string> {
	const admin = bootstrapAdmin();
	const signedIn = await request.post('/api/v1/sessions', {
		data: { username: admin.username, password: admin.password }
	});
	expect(signedIn.status()).toBe(201);
	const session = new RegExp(`${COOKIE}=([0-9a-f]{64})`).exec(
		signedIn.headers()['set-cookie'] ?? ''
	)?.[1];
	expect(session).toBeDefined();
	return session ?? '';
}

export async function openAdmin(
	browser: Browser,
	baseURL: string | undefined,
	request: APIRequestContext
): Promise<AdminSession> {
	shared ??= await signIn(request);
	const context = await browser.newContext();
	// The Secure flag only where the origin is https; the server reads the value alone.
	const url = new URL(baseURL ?? '');
	await context.addCookies([
		{
			name: COOKIE,
			value: shared,
			url: url.origin,
			httpOnly: true,
			secure: url.protocol === 'https:',
			sameSite: 'Strict'
		}
	]);
	const page = await context.newPage();
	await page.setViewportSize({ width: 1280, height: 800 });
	return { context, page, headers: { cookie: `${COOKIE}=${shared}` } };
}

/** Closes the context only: the next spec file uses the same session. */
export async function closeAdmin(session: AdminSession | undefined) {
	await session?.context.close();
}
