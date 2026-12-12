// Story 1.5: Light by default whatever the OS says, a saved theme follows the user to another browser,
// signing out returns to Light, and the fonts are the bundled IBM Plex files from the same origin.
// NOTE: it signs in 2 times per run; the address limit allows 20 attempts in 15 minutes.
import { expect, test, type Browser, type BrowserContext, type Page } from '@playwright/test';
import { SESSION_COOKIE as COOKIE, bootstrapAdmin } from './cluster';

// NOTE: reading the credential through kubectl can take 10-20 s against a remote cluster.
test.describe.configure({ timeout: 90_000 });

const PREFERENCES = '/api/v1/me/preferences';
// The DESIGN.md canvas of each theme, as the browser reports a computed colour.
const LIGHT_CANVAS = 'rgb(255, 255, 255)';
const DARK_CANVAS = 'rgb(19, 26, 22)';

type Preferences = { theme: 'light' | 'dark'; single_key_shortcuts: boolean };

// NOTE: one credential read per run: each read is several kubectl calls, 7-8 s each on a slow lab API.
let credential: ReturnType<typeof bootstrapAdmin> | undefined;
const theAdmin = () => (credential ??= bootstrapAdmin());

/** A new browser whose OS asks for `scheme`, signed in as the bootstrap admin on the home page. */
async function signedIn(
	browser: Browser,
	scheme: 'light' | 'dark',
	onFont: (url: string) => void = () => {}
): Promise<Page> {
	const admin = theAdmin();
	const context = await browser.newContext({ colorScheme: scheme });
	context.on('request', (request) => {
		if (request.resourceType() === 'font') onFont(request.url());
	});
	const page = await context.newPage();
	await page.goto('/sign-in');
	await page.getByLabel('Username').fill(admin.username);
	await page.getByLabel('Password').fill(admin.password);
	await page.getByRole('button', { name: 'Sign in' }).click();
	await expect(page.getByRole('button', { name: admin.username })).toBeVisible();
	return page;
}

/** The preferences API with the page's session cookie passed explicitly: the request context
 * does not send a Secure cookie over the plain-http in-cluster URL (as in sign-in.spec.ts). */
async function preferencesApi(page: Page) {
	const session = (await page.context().cookies()).find((cookie) => cookie.name === COOKIE);
	expect(session).toBeDefined();
	const headers = { cookie: `${COOKIE}=${session?.value}` };
	return {
		read: async (): Promise<Preferences> => {
			const response = await page.request.get(PREFERENCES, { headers });
			expect(response.status()).toBe(200);
			return response.json();
		},
		save: async (preferences: Preferences): Promise<void> => {
			const response = await page.request.put(PREFERENCES, { headers, data: preferences });
			expect(response.status()).toBe(200);
		}
	};
}

const canvas = (page: Page) => page.evaluate(() => getComputedStyle(document.body).backgroundColor);

test('the theme is Light under an OS dark scheme and a saved Dark follows the user', async ({
	browser,
	baseURL
}) => {
	// Signed out: Light, and no preferences call.
	const visitor = await browser.newPage({ colorScheme: 'dark' });
	const calls: string[] = [];
	visitor.on('request', (request) => calls.push(new URL(request.url()).pathname));
	await visitor.goto('/sign-in');
	await expect(visitor.getByRole('button', { name: 'Sign in' })).toBeVisible();
	await expect(visitor.locator('html')).not.toHaveClass(/\bdark\b/);
	expect(await canvas(visitor)).toBe(LIGHT_CANVAS);
	expect(calls).not.toContain(PREFERENCES);
	await visitor.context().close();

	const fonts: string[] = [];
	const first = await signedIn(browser, 'dark', (url) => fonts.push(url));
	const api = await preferencesApi(first);
	// The shared admin may hold a saved theme (a developer's own, or an aborted run): start from Light.
	const before = await api.read();
	let second: BrowserContext | undefined;
	try {
		await api.save({ ...before, theme: 'light' });
		// Light is also the theme before the preferences answer, so the check waits for that answer.
		await Promise.all([
			first.waitForResponse((response) => response.url().endsWith(PREFERENCES)),
			first.reload()
		]);
		await expect(first.getByRole('navigation', { name: 'Main' })).toBeVisible();
		await expect(first.locator('html')).not.toHaveClass(/\bdark\b/);
		expect(await canvas(first)).toBe(LIGHT_CANVAS);

		// The body font is the bundled IBM Plex Sans, served by Armoury itself (air-gap safe).
		const page = await first.evaluate(async () => {
			await document.fonts.ready;
			return {
				family: getComputedStyle(document.body).fontFamily,
				loaded: [...document.fonts].some(
					(face) =>
						face.family.replace(/"/g, '') === 'IBM Plex Sans Variable' && face.status === 'loaded'
				),
				numerals: getComputedStyle(document.body).fontVariantNumeric,
				stored: [localStorage, sessionStorage].flatMap((storage) =>
					Object.keys(storage).map((key) => `${key}=${storage.getItem(key)}`)
				),
				cookie: document.cookie
			};
		});
		expect(page.family).toMatch(/^"?IBM Plex Sans Variable"?,/);
		expect(page.loaded).toBe(true);
		expect(page.numerals).toBe('tabular-nums');
		expect(fonts.length).toBeGreaterThan(0);
		for (const url of fonts) expect(new URL(url).origin).toBe(new URL(baseURL ?? '').origin);
		// The server is the only store of the theme (SvelteKit keeps only its scroll and snapshot state).
		expect(page.stored.filter((entry) => /theme|dark|light/i.test(entry))).toEqual([]);
		expect(page.cookie).toBe('');

		await api.save({ ...before, theme: 'dark' });

		// Another browser of the same user, whose OS asks for Light, gets Dark from the server.
		const other = await signedIn(browser, 'light');
		second = other.context();
		await expect(other.locator('html')).toHaveClass(/\bdark\b/);
		expect(await canvas(other)).toBe(DARK_CANVAS);

		// Signing out of that browser returns its sign-in page to Light.
		await other.getByRole('button', { name: theAdmin().username }).click();
		await other.getByRole('menuitem', { name: 'Sign out' }).click();
		await expect(other).toHaveURL(/\/sign-in$/);
		await expect(other.locator('html')).not.toHaveClass(/\bdark\b/);
		expect(await canvas(other)).toBe(LIGHT_CANVAS);
	} finally {
		await api.save(before);
		await second?.close();
		await first.context().close();
	}
});
