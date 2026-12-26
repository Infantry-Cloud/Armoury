// Story 1.6: the shell after one sign-in: the sidebar and its active item, the user menu by keyboard,
// Settings → Personal and Access, the loading and error states, the auditor view and sign-out.
// NOTE: it signs in 1 time per run; the address limit allows 20 attempts in 15 minutes.
import { expect, test, type Page } from '@playwright/test';
import { SESSION_COOKIE as COOKIE, bootstrapAdmin } from './cluster';

// NOTE: reading the credential through kubectl can take 10-20 s against a remote cluster.
test.describe.configure({ timeout: 120_000 });

const PREFERENCES = '/api/v1/me/preferences';
const SURFACES: [label: string, path: string][] = [
	['Home', '/'],
	['Software', '/software'],
	['Findings', '/findings'],
	['Exposure', '/exposure'],
	['Reports', '/reports/audit-trail'],
	['Settings', '/settings'],
	['Help', '/help']
];
const PANELS = ['Connections', 'Sources', 'Policy', 'Access', 'Signals', 'Personal'];
const failure = (message: string) => ({
	status: 500,
	json: { error: { code: 'internal', message } }
});

/** The preferences API with the session cookie passed explicitly, as in theme.spec.ts. */
async function preferencesApi(page: Page) {
	const session = (await page.context().cookies()).find((cookie) => cookie.name === COOKIE);
	expect(session).toBeDefined();
	const headers = { cookie: `${COOKIE}=${session?.value}` };
	return {
		read: async () => (await page.request.get(PREFERENCES, { headers })).json(),
		save: async (preferences: object) => {
			const response = await page.request.put(PREFERENCES, { headers, data: preferences });
			expect(response.status()).toBe(200);
		}
	};
}

const isDark = (page: Page) =>
	page.evaluate(() => document.documentElement.classList.contains('dark'));

/** No issue needs attention, so each nav item has its plain name; home.spec.ts covers the Findings badge. */
const GROUPS = { licence: 0, critical: 0, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 };
const STATUSES = { untriaged: 0, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 };
const NO_ISSUES = {
	items: [],
	page: {
		total: 0,
		counts: {
			groups: GROUPS,
			exploited: 0,
			statuses: STATUSES,
			open: 0,
			reviewed: 0,
			decided: 0,
			needs_attention: 0
		},
		matching: {
			groups: GROUPS,
			kinds: { all: 0, vulnerability: 0, licence: 0 },
			statuses: STATUSES,
			decided: 0
		}
	}
};

test('the shell, Settings, the auditor view and sign-out', async ({ page }) => {
	await page.route('**/api/v1/findings?*', (route) => route.fulfill({ json: NO_ISSUES }));
	const admin = bootstrapAdmin();
	await page.goto('/sign-in');
	await page.getByLabel('Username').fill(admin.username);
	await page.getByLabel('Password').fill(admin.password);
	await page.getByRole('button', { name: 'Sign in' }).click();
	await expect(page).toHaveURL(/\/$/);

	// Nav order, the sizes, the active item on each route, the title and no top banner.
	const nav = page.getByRole('navigation', { name: 'Main' });
	await expect(nav.getByRole('link')).toHaveText(SURFACES.map(([label]) => label));
	await expect(page.getByRole('button', { name: /Search or jump to/ })).toBeVisible();
	expect(await nav.evaluate((element) => element.parentElement?.offsetWidth)).toBe(252);
	for (const link of await nav.getByRole('link').all()) {
		expect((await link.boundingBox())?.height).toBe(54);
	}
	const look = (label: string) =>
		nav.getByRole('link', { name: label, exact: true }).evaluate((element) => {
			const style = getComputedStyle(element);
			return { background: style.backgroundColor, weight: style.fontWeight };
		});
	// DESIGN.md lime #C8F169 with weight 600 on the active item only.
	expect(await look('Home')).toEqual({ background: 'rgb(200, 241, 105)', weight: '600' });
	expect((await look('Software')).weight).toBe('400');
	// Home last, so that the sidebar link back to / is exercised too.
	for (const [label, path] of [...SURFACES.slice(1), SURFACES[0]]) {
		await nav.getByRole('link', { name: label, exact: true }).click();
		await expect(page).toHaveURL(new RegExp(`^https?://[^/]+${path}$`));
		await expect(page.getByRole('heading', { level: 1 })).toHaveText(label);
		await expect(page).toHaveTitle(`${label} · Armoury`);
		await expect(nav.locator('[aria-current="page"]')).toHaveText([label]);
		await expect(page.getByRole('banner')).toHaveCount(0);
	}
	const panels = page.getByRole('navigation', { name: 'Settings panels' });
	await page.goto('/settings/access');
	await expect(nav.locator('[aria-current="page"]')).toHaveText(['Settings']);
	await expect(panels.getByRole('link')).toHaveText(PANELS);
	await expect(panels.locator('[aria-current="page"]')).toHaveText(['Access']);
	await page.goto('/settings/nope');
	await expect(page.getByText('There is no such settings panel.')).toBeVisible();
	await expect(panels.getByRole('link')).toHaveText(PANELS);
	await expect(nav).toBeVisible();

	// The user menu by keyboard: Enter opens it, arrows move, Esc closes and returns focus.
	await page.goto('/');
	// In the sidebar only: a vendor document row in Settings → Sources names the person who imported it.
	const userMenu = nav.locator('..').getByRole('button', { name: admin.username });
	await userMenu.focus();
	await page.keyboard.press('Enter');
	const menu = page.getByRole('menu');
	await expect(menu).toBeVisible();
	await expect(menu).toContainText('Admin');
	const focusedItem = page.locator('[role="menuitem"]:focus');
	const focusedBefore = await page.evaluate(() => document.activeElement?.textContent?.trim());
	await page.keyboard.press('ArrowDown');
	await expect(focusedItem).toHaveCount(1);
	expect((await focusedItem.textContent())?.trim()).not.toBe(focusedBefore);
	await page.keyboard.press('Escape');
	await expect(menu).toHaveCount(0);
	await expect(userMenu).toBeFocused();
	await page.keyboard.press('Space');
	await expect(menu).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(menu).toHaveCount(0);
	await expect(userMenu).toBeFocused();
	await userMenu.click();
	await page.getByRole('menuitem', { name: 'Personal settings' }).click();
	await expect(page).toHaveURL(/\/settings\/personal$/);
	await expect(panels.locator('[aria-current="page"]')).toHaveText(['Personal']);

	// Personal: a failed save keeps Dark pressed and the theme; Try again saves; Dark persists.
	const api = await preferencesApi(page);
	const before = await api.read();
	try {
		await api.save({ ...before, theme: 'light' });
		await page.reload();
		const theme = page.getByRole('group', { name: 'Theme' });
		const dark = theme.getByRole('button', { name: 'Dark' });
		await expect(theme.getByRole('button', { name: 'Light' })).toHaveAttribute(
			'aria-pressed',
			'true'
		);
		await page.route(`**${PREFERENCES}`, (route) =>
			route.request().method() === 'PUT'
				? route.fulfill(failure('Your theme was not saved: the database did not answer.'))
				: route.continue()
		);
		await dark.click();
		const alert = page.getByRole('alert');
		await expect(alert).toContainText('Your theme was not saved: the database did not answer.');
		await expect(dark).toHaveAttribute('aria-pressed', 'true');
		expect(await isDark(page)).toBe(false);
		await page.unroute(`**${PREFERENCES}`);
		await alert.getByRole('button', { name: 'Try again' }).click();
		await expect(page.locator('html')).toHaveClass(/\bdark\b/);
		await expect(alert).toHaveCount(0);
		await page.reload();
		await expect(dark).toHaveAttribute('aria-pressed', 'true');
		await expect(page.locator('html')).toHaveClass(/\bdark\b/);
		expect((await api.read()).theme).toBe('dark');

		// The single-key shortcut switch saves the same way and keeps the theme.
		const shortcuts = page.getByRole('group', { name: 'Single-key shortcuts' });
		await shortcuts.getByRole('button', { name: 'Off' }).click();
		await expect(shortcuts.getByRole('button', { name: 'Off' })).toHaveAttribute(
			'aria-pressed',
			'true'
		);
		await expect
			.poll(api.read)
			.toEqual(expect.objectContaining({ theme: 'dark', single_key_shortcuts: false }));
	} finally {
		await page.unroute(`**${PREFERENCES}`);
		await api.save(before);
	}

	// Access: the admin and OIDC off; a slow load shows the skeleton, a failure the envelope message.
	await page.goto('/settings/access');
	await expect(page.getByText(`${admin.username} (bootstrap admin)`)).toBeVisible();
	await expect(page.getByText('Off', { exact: true })).toBeVisible();
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));
	await page.route('**/api/v1/auth/config', async (route) => {
		await held;
		await route.continue();
	});
	await page.reload();
	await expect(page.locator('[data-slot="skeleton"]').first()).toBeVisible();
	release();
	await expect(page.getByText(`${admin.username} (bootstrap admin)`)).toBeVisible();
	await page.unroute('**/api/v1/auth/config');
	await page.route('**/api/v1/auth/config', (route) =>
		route.fulfill(failure('Armoury cannot read its auth settings.'))
	);
	await page.reload();
	await expect(page.getByRole('alert')).toContainText('Armoury cannot read its auth settings.');
	await page.unroute('**/api/v1/auth/config');
	await page.getByRole('button', { name: 'Try again' }).click();
	await expect(page.getByText(`${admin.username} (bootstrap admin)`)).toBeVisible();

	// An auditor sees every surface and panel with no disabled control.
	await page.route('**/api/v1/me', (route) =>
		route.fulfill({ json: { username: admin.username, role: 'auditor' } })
	);
	const paths = [
		...SURFACES.map(([, path]) => path),
		...PANELS.map((panel) => `/settings/${panel.toLowerCase()}`)
	];
	for (const path of paths) {
		await page.goto(path);
		await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
		await expect(userMenu).toContainText('Auditor');
		// Personal and Access load first; the check needs their controls on the page.
		await expect(page.locator('[aria-busy="true"]')).toHaveCount(0);
		await expect(page.locator('[disabled], [aria-disabled="true"]')).toHaveCount(0);
	}
	await page.unroute('**/api/v1/me');

	// A failed sign-out shows an alert in the sidebar foot; then sign-out returns to Light.
	await page.goto('/');
	await page.route('**/api/v1/sessions/current', (route) => route.fulfill(failure('No.')));
	await userMenu.click();
	await page.getByRole('menuitem', { name: 'Sign out' }).click();
	await expect(page.getByRole('alert')).toContainText('Sign-out did not work.');
	await expect(page).toHaveURL(/\/$/);
	await page.unroute('**/api/v1/sessions/current');
	await userMenu.click();
	await page.getByRole('menuitem', { name: 'Sign out' }).click();
	await expect(page).toHaveURL(/\/sign-in$/);
	expect(await isDark(page)).toBe(false);
});
