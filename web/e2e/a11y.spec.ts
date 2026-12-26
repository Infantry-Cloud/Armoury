// Story 1.7 (UX-DR34, UX-DR35): every (app) route passes axe in Light and Dark, reflows without horizontal
// scroll, and is keyboard operable at each width; the live region, reduced motion, the rail and the stacked layout.
// NOTE: it signs in 1 time per run, through the API; the address limit allows 20 attempts in 15 minutes.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { SESSION_COOKIE as COOKIE, bootstrapAdmin } from './cluster';
import { appRoutes } from './routes';

// NOTE: reading the credential through kubectl can take 10-20 s against a remote cluster; each sweep visits every route.
test.describe.configure({ mode: 'serial', timeout: 600_000 });

const WCAG = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];
const PREFERENCES = '/api/v1/me/preferences';
const ROUTES = appRoutes();
// 320 CSS px is 400% zoom at 1280px; `text` is the browser's default font size (16px at 100%), which every
// type size and breakpoint follows (rem), as a reader's text-size setting does.
const LAYOUTS = [
	{ width: 1440, text: 100 },
	{ width: 1100, text: 100 },
	{ width: 900, text: 100 },
	{ width: 320, text: 100 },
	{ width: 1280, text: 200 }
];
const FOCUSABLE =
	'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), summary, [tabindex]';

let context: BrowserContext;
let page: Page;
let headers: Record<string, string>;

test.beforeAll(async ({ browser, baseURL, request }) => {
	// NOTE: the timeout above does not reach a hook, and this first one reads the credential through kubectl.
	test.setTimeout(120_000);
	const admin = bootstrapAdmin();
	const signedIn = await request.post('/api/v1/sessions', {
		data: { username: admin.username, password: admin.password }
	});
	expect(signedIn.status()).toBe(201);
	const session = new RegExp(`${COOKIE}=([0-9a-f]{64})`).exec(
		signedIn.headers()['set-cookie'] ?? ''
	)?.[1];
	expect(session).toBeDefined();
	headers = { cookie: `${COOKIE}=${session}` };
	context = await browser.newContext();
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
	page = await context.newPage();
});

test.afterAll(async () => {
	await page?.request.delete('/api/v1/sessions/current', { headers });
	await context?.close();
});

/** Opens a route and waits until its surface and any loading panel have rendered; `where` names it in a failure. */
async function visit(path: string, where = path) {
	await page.goto(path);
	await expect(page.locator('main'), where).toBeVisible();
	await expect(page.locator('[aria-busy="true"]'), `${where}: still loading`).toHaveCount(0);
	await expect(page.locator('[data-summary]'), where).toHaveCount(1);
}

/** The axe violations once the theme's 0.16 s colour transitions have settled, so contrast reads the final colours. */
const violations = async () => {
	await page.waitForFunction(() =>
		document.getAnimations().every((animation) => !(animation instanceof CSSTransition))
	);
	return (await new AxeBuilder({ page }).withTags(WCAG).analyze()).violations.map(
		(violation) => `${violation.id}: ${violation.nodes.map((node) => node.target).join(' | ')}`
	);
};

test('the routes come from the file system, every [param] with its samples', () => {
	expect(ROUTES).toEqual(
		expect.arrayContaining(['/', '/findings', '/settings', '/settings/access', '/settings/signals'])
	);
	expect(ROUTES).not.toContain('/settings/[panel]');
	expect(() => appRoutes(undefined, {})).toThrow(/no sample values for \[panel\]/);
});

test('axe finds a seeded violation, so a new one fails the gate', async () => {
	await visit('/');
	await page.evaluate(() => {
		const image = document.createElement('img');
		image.src = '/robots.txt';
		image.id = 'seeded';
		document.querySelector('main')?.append(image);
	});
	expect((await violations()).join('\n')).toContain('image-alt');
	await page.evaluate(() => document.getElementById('seeded')?.remove());
});

test('every route has no WCAG 2.2 AA violation in Light and in Dark, in each layout', async () => {
	const before = await (await page.request.get(PREFERENCES, { headers })).json();
	try {
		for (const theme of ['light', 'dark']) {
			const saved = await page.request.put(PREFERENCES, { headers, data: { ...before, theme } });
			expect(saved.status()).toBe(200);
			// The full sidebar, the icon rail and the stacked columns are separate markup.
			for (const width of [1280, 1100, 900]) {
				await page.setViewportSize({ width, height: 800 });
				for (const path of ROUTES) {
					await visit(path, `${theme} ${path} at ${width}px`);
					await expect(page.locator('html')).toHaveClass(
						theme === 'dark' ? /\bdark\b/ : /^(?!.*\bdark\b)/
					);
					expect(await violations(), `${theme} ${path} at ${width}px`).toEqual([]);
				}
			}
		}
	} finally {
		await page.request.put(PREFERENCES, { headers, data: before });
		await page.setViewportSize({ width: 1280, height: 720 });
	}
});

/** Tabs from the top of the page; the focus order must be the visible controls in DOM order, each with a 2px outline. */
async function keyboardSweep(where: string) {
	const expected = await page.evaluate((selector) => {
		// A radio group is one Tab stop, its first radio until one is checked; the arrow keys reach the others (Story 5.4).
		const isLaterRadio = (element: HTMLElement) =>
			element instanceof HTMLInputElement &&
			element.type === 'radio' &&
			document.querySelector(`input[type="radio"][name="${element.name}"]`) !== element;
		const controls = [...document.querySelectorAll<HTMLElement>(selector)].filter(
			(element) =>
				element.tabIndex >= 0 &&
				element.checkVisibility({ visibilityProperty: true }) &&
				element.getClientRects().length > 0 &&
				!isLaterRadio(element)
		);
		controls.forEach((element, index) => (element.dataset.sweep = String(index)));
		(document.activeElement as HTMLElement | null)?.blur();
		return controls.length;
	}, FOCUSABLE);
	const reached: string[] = [];
	// A date field holds up to 4 Tab stops: its day, month and year, and its calendar (Story 5.5).
	let parts = 0;
	for (let step = 0; step <= expected; step += 1) {
		await page.keyboard.press('Tab');
		const focus = await page.evaluate(() => {
			const element = document.activeElement as HTMLElement | null;
			if (!element || element === document.body) return null;
			const style = getComputedStyle(element);
			const box = element.getBoundingClientRect();
			return {
				sweep: element.dataset.sweep ?? element.outerHTML.slice(0, 80),
				date: element instanceof HTMLInputElement && element.type === 'date',
				outline: `${style.outlineStyle} ${style.outlineWidth}`,
				inView: box.right > 0 && box.left < document.documentElement.clientWidth
			};
		});
		if (focus?.date && focus.sweep === reached.at(-1) && parts < 3) {
			parts += 1;
			step -= 1;
			continue;
		}
		parts = 0;
		if (!focus || reached.includes(focus.sweep)) break;
		reached.push(focus.sweep);
		expect(focus.outline, `${where}: control ${focus.sweep}`).toBe('solid 2px');
		expect(focus.inView, `${where}: control ${focus.sweep} is on screen`).toBe(true);
	}
	expect(reached, where).toEqual(Array.from({ length: expected }, (_, index) => String(index)));
	expect(expected, where).toBeGreaterThan(0);
}

test('every route reflows with no horizontal scroll and every control is reachable by keyboard', async () => {
	const cdp = await context.newCDPSession(page);
	const textSize = (percent: number) =>
		cdp.send('Page.setFontSizes', {
			fontSizes: { standard: (16 * percent) / 100, fixed: (13 * percent) / 100 }
		});
	for (const { width, text } of LAYOUTS) {
		await page.setViewportSize({ width, height: 800 });
		await textSize(text);
		for (const path of ROUTES) {
			const where = `${path} at ${width}px with ${text}% text`;
			await visit(path);
			expect(
				await page.evaluate(() => getComputedStyle(document.documentElement).fontSize),
				`${where}: text size`
			).toBe(`${(16 * text) / 100}px`);
			const overflow = await page.evaluate(
				() => document.documentElement.scrollWidth - document.documentElement.clientWidth
			);
			expect(overflow, `${where}: horizontal page scroll`).toBeLessThanOrEqual(0);
			// Nothing is cut off inside a box either: scroll areas and ellipses are allowed (visually hidden text is 1px wide).
			const clipped = await page.evaluate(() =>
				[...document.body.querySelectorAll<HTMLElement>('*')]
					.filter((element) => {
						const style = getComputedStyle(element);
						return (
							element.clientWidth > 1 &&
							element.scrollWidth > element.clientWidth + 1 &&
							['hidden', 'clip'].includes(style.overflowX) &&
							style.textOverflow !== 'ellipsis'
						);
					})
					.map((element) => element.outerHTML.slice(0, 120))
			);
			expect(clipped, `${where}: content cut off`).toEqual([]);
			await keyboardSweep(where);
		}
	}
	await textSize(100);
	await page.setViewportSize({ width: 1280, height: 720 });
});

test('a feed failure reason with a long URL wraps on Settings → Sources at 320px (Story 4.7)', async () => {
	const at = new Date().toISOString();
	const reason = `unreachable: the feed did not answer: error sending request for url (https://grype.anchore.io/databases/v6/${'latest'.repeat(4)}.json)`;
	await page.route('**/api/v1/feeds', (route) =>
		route.fulfill({
			json: {
				as_of: at,
				air_gapped: false,
				feeds: [{ feed: 'vulnerability_db', versions: [], last_failure: { at, reason } }]
			}
		})
	);
	try {
		await page.setViewportSize({ width: 320, height: 800 });
		await visit('/settings/sources');
		await expect(page.locator('[data-last-failure]')).toContainText('grype.anchore.io');
		const overflow = await page.evaluate(
			() => document.documentElement.scrollWidth - document.documentElement.clientWidth
		);
		expect(overflow, 'horizontal page scroll').toBeLessThanOrEqual(0);
	} finally {
		await page.unroute('**/api/v1/feeds');
		await page.setViewportSize({ width: 1280, height: 720 });
	}
});

test('the polite live region announces each surface by title and summary', async () => {
	await page.setViewportSize({ width: 1440, height: 800 });
	await visit('/');
	// NOTE: the Checking band has its own polite status line (Story 2.9); the shell's region alone is atomic (DW-154).
	const region = page.locator('[role="status"][aria-live="polite"][aria-atomic="true"]');
	await expect(region).toHaveCount(1);
	await page
		.getByRole('navigation', { name: 'Main' })
		.getByRole('link', { name: 'Findings' })
		.click();
	// The summary depends on the deployment's data; the region says the same words.
	await expect(page.getByRole('heading', { name: 'Findings', level: 1 })).toBeVisible();
	const summary = page.locator('[data-summary]');
	await expect(summary).toBeVisible();
	await expect(region).toHaveText(`Findings — ${await summary.innerText()}`);
	await page
		.getByRole('navigation', { name: 'Main' })
		.getByRole('link', { name: 'Settings' })
		.click();
	await expect(region).toHaveText('Settings — How Armoury is set up, and your own preferences.');
	await page
		.getByRole('navigation', { name: 'Settings panels' })
		.getByRole('link', { name: 'Access' })
		.click();
	await expect(region).toHaveText('Settings — Access');
});

test('reduced motion turns every transition and the skeleton pulse off', async () => {
	const look = async () => {
		let release = () => {};
		const held = new Promise<void>((resolve) => (release = resolve));
		await page.route('**/api/v1/auth/config', async (route) => {
			await held;
			await route.continue();
		});
		await page.goto('/settings/access');
		const skeleton = page.locator('[data-slot="skeleton"]').first();
		await expect(skeleton).toBeVisible();
		const animation = await skeleton.evaluate((element) => getComputedStyle(element).animationName);
		const transition = await page
			.getByRole('navigation', { name: 'Main' })
			.getByRole('link', { name: 'Findings' })
			.evaluate((element) => getComputedStyle(element).transitionDuration);
		release();
		await expect(page.locator('[aria-busy="true"]')).toHaveCount(0);
		await page.unroute('**/api/v1/auth/config');
		return { animation, transition };
	};
	try {
		await page.emulateMedia({ reducedMotion: 'no-preference' });
		expect(await look()).toEqual({ animation: 'pulse', transition: '0.16s' });
		await page.emulateMedia({ reducedMotion: 'reduce' });
		expect(await look()).toEqual({ animation: 'none', transition: '0s' });
	} finally {
		await page.emulateMedia({ reducedMotion: null });
	}
});

test('at 1100px the icon rail names each item, with a tooltip on focus that Esc closes', async () => {
	await page.setViewportSize({ width: 1100, height: 800 });
	await visit('/');
	const nav = page.getByRole('navigation', { name: 'Main' });
	expect(await nav.evaluate((element) => element.parentElement?.offsetWidth)).toBe(72);
	await expect(nav.locator('[aria-current="page"]')).toHaveAccessibleName('Home');
	// Story 2.10: with issues that need attention, the name also gives the badge count.
	const issues = nav.getByRole('link', { name: /^Findings(?:, [\d,]+ needs? attention)?$/ });
	await issues.focus();
	const tooltip = page.getByRole('tooltip');
	await expect(tooltip).toHaveText('Findings');
	// The label is already the accessible name; a description would repeat it.
	await expect(issues).not.toHaveAttribute('aria-describedby', /.+/);
	await page.keyboard.press('Escape');
	await expect(tooltip).toHaveCount(0);
	await expect(issues).toBeFocused();
	await nav.getByRole('link', { name: 'Reports', exact: true }).hover();
	await expect(tooltip).toHaveText('Reports');
	await expect(page.getByRole('button', { name: 'Search or jump to…' })).toBeVisible();
	const avatar = page.getByRole('button', { name: bootstrapAdmin().username });
	await expect(avatar).toBeVisible();
	// List and detail stay side by side.
	await visit('/settings/access');
	await expect(page.getByRole('navigation', { name: 'Settings panels' })).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Access', level: 2 })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Back' })).toBeHidden();
	// The avatar opens the same menu; a failed sign-out shows its alert beside the rail.
	await page.route('**/api/v1/sessions/current', (route) =>
		route.fulfill({ status: 500, json: { error: { code: 'internal', message: 'No.' } } })
	);
	try {
		await avatar.click();
		await expect(page.getByRole('menuitem', { name: 'Personal settings' })).toBeVisible();
		await page.getByRole('menuitem', { name: 'Sign out' }).click();
		const alert = page.getByRole('alert');
		await expect(alert).toHaveText('Sign-out did not work. Try again.');
		await expect(alert).toBeInViewport();
	} finally {
		await page.unroute('**/api/v1/sessions/current');
	}
});

test('at 900px an open panel shows alone with Back, which shows the list at the same URL', async () => {
	await page.setViewportSize({ width: 900, height: 800 });
	await visit('/settings/access');
	const panels = page.getByRole('navigation', { name: 'Settings panels' });
	const back = page.getByRole('button', { name: 'Back' });
	await expect(panels).toBeHidden();
	await expect(page.getByRole('heading', { name: 'Access', level: 2 })).toBeVisible();
	await expect(back).toBeVisible();
	await back.click();
	await expect(panels).toBeVisible();
	await expect(panels.locator('[aria-current="page"]')).toHaveText('Access');
	await expect(panels.locator('[aria-current="page"]')).toBeFocused();
	await expect(page).toHaveURL(/\/settings\/access$/);
	await expect(back).toBeHidden();
	await panels.getByRole('link', { name: 'Personal' }).click();
	await expect(page).toHaveURL(/\/settings\/personal$/);
	await expect(panels).toBeHidden();
	await expect(page.getByRole('heading', { name: 'Personal', level: 2 })).toBeVisible();
	// The icon rail stays below 1024px.
	const nav = page.getByRole('navigation', { name: 'Main' });
	expect(await nav.evaluate((element) => element.parentElement?.offsetWidth)).toBe(72);
	// After Back, the user menu's link to the open panel shows that panel again.
	await back.click();
	await expect(panels).toBeVisible();
	await page.getByRole('button', { name: bootstrapAdmin().username }).click();
	await page.getByRole('menuitem', { name: 'Personal settings' }).click();
	await expect(panels).toBeHidden();
	await expect(page.getByRole('heading', { name: 'Personal', level: 2 })).toBeVisible();
	// Back from an unknown panel, with no current item, focuses the title.
	await visit('/settings/nope');
	await back.click();
	await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeFocused();
	await page.setViewportSize({ width: 1280, height: 720 });
});

test('stacked, Back returns to the list at the place it was left', async () => {
	await page.setViewportSize({ width: 900, height: 300 });
	await visit('/settings');
	const panels = page.getByRole('navigation', { name: 'Settings panels' });
	await panels.getByRole('link', { name: 'Signals' }).scrollIntoViewIfNeeded();
	const place = await page.evaluate(() => window.scrollY);
	expect(place).toBeGreaterThan(0);
	await panels.getByRole('link', { name: 'Signals' }).click();
	await expect(page).toHaveURL(/\/settings\/signals$/);
	await page.evaluate(() => window.scrollTo({ top: 0 }));
	await page.getByRole('button', { name: 'Back' }).click();
	await expect(panels.locator('[aria-current="page"]')).toBeFocused();
	expect(await page.evaluate(() => window.scrollY)).toBe(place);
	await page.setViewportSize({ width: 1280, height: 720 });
});
