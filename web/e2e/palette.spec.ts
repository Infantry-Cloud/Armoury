// Story 1.8 (UX-DR6, UX-DR7): the ⌘K palette from a field, the button and `?`; focus return; search, the
// no-match answer and the theme; `g` navigation, its timeout and the switch; J and K in Settings; axe on the palette.
// NOTE: it signs in 1 time per run, through the API; the address limit allows 20 attempts in 15 minutes.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { signInAdmin, signOut, type AdminSession } from './session';

// NOTE: reading the credential through kubectl can take 10-20 s against a remote cluster.
test.describe.configure({ mode: 'serial', timeout: 120_000 });

const WCAG = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];
const PREFERENCES = '/api/v1/me/preferences';
type Preferences = { theme: 'light' | 'dark'; single_key_shortcuts: boolean };

let session: AdminSession;
let page: Page;
let headers: Record<string, string>;
let before: Preferences;

const save = async (preferences: Preferences) => {
	const response = await page.request.put(PREFERENCES, { headers, data: preferences });
	expect(response.status()).toBe(200);
};
const read = async (): Promise<Preferences> => {
	const response = await page.request.get(PREFERENCES, { headers });
	expect(response.status()).toBe(200);
	return response.json();
};

test.beforeAll(async ({ browser, baseURL, request }) => {
	session = await signInAdmin(browser, baseURL, request);
	({ page, headers } = session);
	// The shared admin may hold any saved preferences: start from Light with the shortcuts on.
	before = await read();
	await save({ theme: 'light', single_key_shortcuts: true });
});

test.afterAll(async () => {
	if (before) await save(before);
	await signOut(session);
});

/** Opens a route and waits for its surface and the preferences, which turn the single keys on. */
async function visit(path: string) {
	await Promise.all([
		page.waitForResponse((response) => response.url().endsWith(PREFERENCES)),
		page.goto(path)
	]);
	await expect(page.locator('[data-summary]')).toHaveCount(1);
}

const dialog = () => page.getByRole('dialog', { name: 'Search or jump to' });
const searchButton = () => page.getByRole('button', { name: /Search or jump to/ });
const nav = () => page.getByRole('navigation', { name: 'Main' });

/** Opens the palette with `open` and waits until its input holds focus, so typed keys reach it. */
async function opened(open: () => Promise<void>) {
	await open();
	await expect(dialog().getByRole('combobox')).toBeFocused();
}
const commandK = () => page.keyboard.press('Control+k');
/** True while focus is inside the open palette. */
const focusInDialog = () =>
	page.evaluate(() => document.activeElement?.closest('[data-slot="dialog-content"]') !== null);

// DW-63 (UX-DR36): the palette adds no second lime action beside the view's own; the sidebar's active item is its own job.
test('with the palette open on Connections, the view keeps its one lime action', async () => {
	await visit('/settings/connections');
	await expect(page.getByRole('button', { name: 'Add a connection' })).toBeVisible();
	await opened(commandK);
	const { active, lime, fills } = await page.evaluate(() => {
		const probe = document.createElement('div');
		probe.style.background = 'var(--lime)';
		document.body.append(probe);
		const lime = getComputedStyle(probe).backgroundColor;
		probe.remove();
		const current = document.querySelector('nav[aria-label="Main"] [aria-current="page"]');
		return {
			active: current ? getComputedStyle(current).backgroundColor : '',
			lime,
			fills: [...document.querySelectorAll('body *')].filter(
				(element) =>
					!element.closest('nav[aria-label="Main"]') &&
					getComputedStyle(element).backgroundColor === lime
			).length
		};
	});
	// The control: the active nav item reads as the probe's lime, so a count of 0 cannot pass by mismatch.
	expect(active).toBe(lime);
	expect(fills).toBe(1);
	await page.keyboard.press('Escape');
	await expect(dialog()).toBeHidden();
});

test('Ctrl+K opens the palette from a text field, and Esc returns focus there', async () => {
	await visit('/');
	await page.evaluate(() => {
		const field = document.createElement('input');
		field.id = 'probe';
		field.setAttribute('aria-label', 'Probe');
		document.querySelector('main')?.append(field);
	});
	await page.locator('#probe').focus();
	await page.keyboard.press('Control+k');
	await expect(dialog()).toBeVisible();
	await expect(dialog().getByRole('combobox')).toBeFocused();
	// The page behind is dimmed and focus stays in the dialog.
	await expect(page.locator('[data-slot="dialog-overlay"]')).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(dialog()).toHaveCount(0);
	await expect(page.locator('#probe')).toBeFocused();
	await page.evaluate(() => document.getElementById('probe')?.remove());
});

test('the sidebar button opens the palette; Esc closes it with focus on the button', async () => {
	await visit('/');
	await searchButton().click();
	await expect(dialog()).toBeVisible();
	expect((await dialog().boundingBox())?.width).toBe(660);
	await expect(dialog()).toContainText('Also finds CVE IDs, package@version and fingerprints');
	await page.keyboard.press('Escape');
	await expect(dialog()).toHaveCount(0);
	await expect(searchButton()).toBeFocused();
});

test('typing "fin" puts Go to Findings first with "Fin" underlined, announces it, and ↵ opens it', async () => {
	await visit('/');
	await opened(() => searchButton().click());
	await page.keyboard.type('fin');
	const options = dialog().getByRole('option');
	await expect(options).toHaveText(['Go to Findings']);
	await expect(options.first()).toHaveAttribute('aria-selected', 'true');
	await expect(options.first().locator('.underline')).toHaveText('Fin');
	await expect(dialog().getByRole('group')).toHaveAccessibleName(/^Actions\s*1$/);
	await expect(dialog().getByRole('status')).toHaveText('1 result');
	// Nothing navigates until ↵.
	await expect(page).toHaveURL(/\/$/);
	await page.keyboard.press('Enter');
	await expect(page).toHaveURL(/\/findings$/);
	await expect(dialog()).toHaveCount(0);
});

test('no match shows the sentence and the four common actions', async () => {
	await visit('/');
	await opened(commandK);
	await page.keyboard.type('zzz');
	const sentence = 'No matches. Try a CVE ID, package@version or fingerprint.';
	await expect(dialog()).toContainText(sentence);
	await expect(dialog().getByRole('status')).toHaveText(sentence);
	await expect(dialog().getByRole('option')).toHaveText([
		'Go to Findings',
		'Go to Software',
		'Go to Exposure',
		'Switch theme…'
	]);
	await expect(dialog().getByRole('group')).toHaveAccessibleName(/^Common actions\s*4$/);
	await page.keyboard.press('Escape');
});

test('several results are announced in the plural; Tab and Shift+Tab keep focus in the dialog', async () => {
	await visit('/');
	await opened(commandK);
	await page.keyboard.type('go');
	await expect(dialog().getByRole('status')).toHaveText('7 results');
	for (const key of ['Tab', 'Tab', 'Tab', 'Shift+Tab', 'Shift+Tab', 'Shift+Tab', 'Shift+Tab']) {
		await page.keyboard.press(key);
		expect(await focusInDialog(), key).toBe(true);
	}
	await page.keyboard.press('Escape');
	await expect(dialog()).toHaveCount(0);
});

test('Ctrl+K closes the open palette with focus returned; a click on the scrim closes it', async () => {
	await visit('/');
	await opened(() => searchButton().click());
	await commandK();
	await expect(dialog()).toHaveCount(0);
	await expect(searchButton()).toBeFocused();
	await opened(() => searchButton().click());
	await page.mouse.click(1270, 790);
	await expect(dialog()).toHaveCount(0);
	await expect(searchButton()).toBeFocused();
});

test('the rail search button opens the palette; Esc returns focus to it', async () => {
	try {
		await page.setViewportSize({ width: 1100, height: 800 });
		await visit('/');
		const rail = searchButton();
		await rail.click();
		await expect(dialog()).toBeVisible();
		await page.keyboard.press('Escape');
		await expect(dialog()).toHaveCount(0);
		await expect(rail).toBeFocused();
	} finally {
		await page.setViewportSize({ width: 1280, height: 800 });
	}
});

test('Esc on the pages reached through Keyboard shortcuts and Switch theme… returns focus to the opener', async () => {
	await visit('/');
	for (const query of ['keyboard', 'switch']) {
		await opened(() => searchButton().click());
		await page.keyboard.type(query);
		await page.keyboard.press('Enter');
		await expect(dialog().getByRole('combobox')).toBeFocused();
		await page.keyboard.press('Escape');
		await expect(dialog()).toHaveCount(0);
		await expect(searchButton(), query).toBeFocused();
	}
});

test('a click on a page action keeps the input focused, so typing searches', async () => {
	await visit('/');
	await opened(() => searchButton().click());
	await dialog().getByRole('option', { name: 'Keyboard shortcuts' }).click();
	await expect(dialog().getByRole('heading', { name: 'Lists' })).toBeVisible();
	await expect(dialog().getByRole('combobox')).toBeFocused();
	await expect(dialog()).toContainText('esc close');
	await expect(dialog()).not.toContainText('↵ open');
	await page.keyboard.type('help');
	await expect(dialog().getByRole('option')).toHaveText(['Go to Help']);
	await page.keyboard.press('Escape');
});

test('Switch theme… → Dark applies and saves; a failed save keeps the palette open with Try again', async () => {
	await visit('/');
	try {
		await page.route(`**${PREFERENCES}`, (route) =>
			route.request().method() === 'PUT'
				? route.fulfill({ status: 500, json: { error: { code: 'internal', message: 'No.' } } })
				: route.fallback()
		);
		await opened(() => searchButton().click());
		await page.keyboard.type('switch');
		await page.keyboard.press('Enter');
		const options = dialog().getByRole('option');
		await expect(options).toHaveText(['Light Current', 'Dark']);
		await options.filter({ hasText: 'Dark' }).click();
		await expect(dialog().getByRole('alert')).toContainText('No.');
		await expect(dialog()).toBeVisible();
		await page.unroute(`**${PREFERENCES}`);
		await dialog().getByRole('button', { name: 'Try again' }).click();
		await expect(dialog()).toHaveCount(0);
		await expect(searchButton()).toBeFocused();
		await expect(page.locator('html')).toHaveClass(/\bdark\b/);
		expect((await read()).theme).toBe('dark');
	} finally {
		await page.unroute(`**${PREFERENCES}`);
		await save({ theme: 'light', single_key_shortcuts: true });
	}
});

test('Esc during a save: a later success leaves a reopened palette open; a failure shows on the theme page', async () => {
	await visit('/');
	/** Holds the next PUT until the returned function answers it with `status`. */
	const holdPut = async () => {
		let answer: (status: number) => void = () => {};
		const answered = new Promise<number>((resolve) => (answer = resolve));
		await page.route(`**${PREFERENCES}`, async (route) => {
			if (route.request().method() !== 'PUT') return route.fallback();
			const status = await answered;
			if (status === 200) return route.continue();
			return route.fulfill({ status, json: { error: { code: 'internal', message: 'No.' } } });
		});
		return answer;
	};
	const toTheme = async () => {
		await page.keyboard.type('switch');
		await page.keyboard.press('Enter');
		await expect(dialog().getByRole('option')).toHaveCount(2);
	};
	try {
		let answer = await holdPut();
		await opened(commandK);
		await toTheme();
		await dialog().getByRole('option', { name: 'Dark' }).click();
		await page.keyboard.press('Escape');
		await expect(dialog()).toHaveCount(0);
		await opened(commandK);
		answer(200);
		await expect(page.locator('html')).toHaveClass(/\bdark\b/);
		await page.waitForTimeout(300);
		await expect(dialog()).toBeVisible();
		await page.keyboard.press('Escape');
		await page.unroute(`**${PREFERENCES}`);

		answer = await holdPut();
		await opened(commandK);
		await toTheme();
		await dialog().getByRole('option', { name: 'Light' }).click();
		await page.keyboard.press('Escape');
		answer(500);
		await page.waitForTimeout(300);
		await opened(commandK);
		await toTheme();
		await expect(dialog().getByRole('alert')).toContainText('No.');
		await page.keyboard.press('Escape');
	} finally {
		await page.unroute(`**${PREFERENCES}`);
		await save({ theme: 'light', single_key_shortcuts: true });
	}
});

test('g then f opens Findings with the letters shown after g; after 2 s nothing happens', async () => {
	await visit('/');
	const hints = nav().locator('[data-key-hint]');
	await page.keyboard.press('g');
	await expect(hints).toHaveText(['h', 's', 'f', 'e', 'r', 't', 'p']);
	await page.keyboard.press('f');
	await expect(page).toHaveURL(/\/findings$/);
	await expect(hints).toHaveCount(0);

	await page.keyboard.press('g');
	await page.waitForTimeout(2_000);
	await expect(hints).toHaveCount(0);
	await page.keyboard.press('h');
	await page.waitForTimeout(300);
	await expect(page).toHaveURL(/\/findings$/);

	// The icon rail shows the same letters.
	await page.setViewportSize({ width: 1100, height: 800 });
	await page.keyboard.press('g');
	await expect(hints).toHaveCount(7);
	await page.keyboard.press('Escape');
	await expect(hints).toHaveCount(0);
	await page.setViewportSize({ width: 1280, height: 800 });
});

test('g then i, the old letter of Findings, changes neither the page nor the focus', async () => {
	await visit('/reports');
	const link = nav().getByRole('link', { name: 'Reports' });
	await link.focus();
	await page.keyboard.press('g');
	await expect(nav().locator('[data-key-hint]')).toHaveCount(7);
	await page.keyboard.press('i');
	await expect(nav().locator('[data-key-hint]')).toHaveCount(0);
	await page.waitForTimeout(300);
	await expect(page).toHaveURL(/\/reports\/audit-trail$/);
	await expect(link).toBeFocused();
});

test('? opens the palette on Keyboard shortcuts; typing returns to search', async () => {
	await visit('/');
	await opened(() => page.keyboard.press('?'));
	for (const heading of ['Go to', 'Lists', 'Actions']) {
		await expect(dialog().getByRole('heading', { name: heading })).toBeVisible();
	}
	await expect(dialog()).toContainText(
		'Single-key shortcuts can be turned off in Settings → Personal.'
	);
	await page.keyboard.type('help');
	await expect(dialog().getByRole('option')).toHaveText(['Go to Help']);
	await page.keyboard.press('Escape');
});

test('J and K step through the Settings panels and stop at the ends', async () => {
	await visit('/settings/access');
	await page.keyboard.press('J');
	await expect(page).toHaveURL(/\/settings\/signals$/);
	await page.keyboard.press('K');
	await expect(page).toHaveURL(/\/settings\/access$/);
	await visit('/settings/connections');
	await page.keyboard.press('K');
	await page.waitForTimeout(300);
	await expect(page).toHaveURL(/\/settings\/connections$/);
});

test('Settings lists Next panel and Previous panel in the palette; they leave with Settings', async () => {
	await visit('/settings/access');
	await opened(commandK);
	const options = dialog().getByRole('option');
	await expect(options.filter({ hasText: /^Next panel$/ })).toHaveCount(1);
	await expect(options.filter({ hasText: /^Previous panel$/ })).toHaveCount(1);
	await page.keyboard.press('Escape');
	// A surface without a list: Findings has J and K of its own (Story 5.2).
	await nav().getByRole('link', { name: 'Reports' }).click();
	await expect(page).toHaveURL(/\/reports\/audit-trail$/);
	await page.keyboard.press('J');
	await page.waitForTimeout(300);
	await expect(page).toHaveURL(/\/reports\/audit-trail$/);
	await opened(commandK);
	await page.keyboard.type('panel');
	await expect(dialog()).toContainText('No matches. Try a CVE ID, package@version or fingerprint.');
	await page.keyboard.press('Escape');
});

test('single keys do nothing in a text input, a textarea, a select or a contenteditable element', async () => {
	await visit('/');
	await page.evaluate(() => {
		const main = document.querySelector('main');
		for (const tag of ['input', 'textarea', 'select', 'div']) {
			const field = document.createElement(tag);
			field.dataset.probe = tag;
			field.setAttribute('aria-label', `Probe ${tag}`);
			if (tag === 'div') field.contentEditable = 'true';
			if (tag === 'select') field.append(new Option('one'), new Option('two'));
			main?.append(field);
		}
	});
	try {
		for (const tag of ['input', 'textarea', 'select', 'div']) {
			await page.locator(`[data-probe="${tag}"]`).focus();
			for (const key of ['g', 'f', '?', 'j']) await page.keyboard.press(key);
			await page.waitForTimeout(300);
			await expect(page, tag).toHaveURL(/\/$/);
			await expect(dialog(), tag).toHaveCount(0);
			await expect(nav().locator('[data-key-hint]'), tag).toHaveCount(0);
		}
	} finally {
		await page.evaluate(() =>
			document.querySelectorAll('[data-probe]').forEach((field) => field.remove())
		);
	}
});

test('until the preferences load, ? and g f do nothing', async () => {
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));
	await page.route(`**${PREFERENCES}`, async (route) => {
		if (route.request().method() !== 'GET') return route.fallback();
		await held;
		await route.continue().catch(() => {});
	});
	try {
		await page.goto('/');
		await expect(page.locator('[data-summary]')).toHaveCount(1);
		await page.keyboard.press('?');
		await page.keyboard.press('g');
		await page.keyboard.press('f');
		await page.waitForTimeout(300);
		await expect(dialog()).toHaveCount(0);
		await expect(page).toHaveURL(/\/$/);
	} finally {
		release();
		await page.unroute(`**${PREFERENCES}`);
	}
});

test('with the switch off, g f and ? do nothing; ⌘K still opens', async () => {
	try {
		await save({ theme: 'light', single_key_shortcuts: false });
		await visit('/');
		await page.keyboard.press('g');
		await page.keyboard.press('f');
		await page.keyboard.press('?');
		await page.waitForTimeout(300);
		await expect(page).toHaveURL(/\/$/);
		await expect(dialog()).toHaveCount(0);
		await page.keyboard.press('Meta+k');
		await expect(dialog()).toBeVisible();
		await page.keyboard.press('Escape');
	} finally {
		await save({ theme: 'light', single_key_shortcuts: true });
	}
});

test('the open palette has no WCAG 2.2 AA violation in Light and in Dark', async () => {
	try {
		for (const theme of ['light', 'dark'] as const) {
			await save({ theme, single_key_shortcuts: true });
			await visit('/');
			for (const view of ['search', 'shortcuts', 'theme'] as const) {
				await opened(commandK);
				if (view === 'search') await page.keyboard.type('go');
				if (view === 'shortcuts') {
					await page.keyboard.type('keyboard');
					await page.keyboard.press('Enter');
				}
				if (view === 'theme') {
					await page.keyboard.type('switch');
					await page.keyboard.press('Enter');
				}
				await expect(dialog()).toBeVisible();
				await page.waitForFunction(() =>
					document.getAnimations().every((animation) => !(animation instanceof CSSTransition))
				);
				const found = (await new AxeBuilder({ page }).withTags(WCAG).analyze()).violations.map(
					(violation) =>
						`${violation.id}: ${violation.nodes.map((node) => node.target).join(' | ')}`
				);
				expect(found, `${theme} ${view}`).toEqual([]);
				await page.keyboard.press('Escape');
				await expect(dialog()).toHaveCount(0);
			}
		}
	} finally {
		await save({ theme: 'light', single_key_shortcuts: true });
	}
});
