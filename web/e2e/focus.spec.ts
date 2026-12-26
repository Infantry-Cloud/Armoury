// Story 5.10 (UX-DR34): in Light and Dark, the focus ring is inside each row, tab, segment and nav item and nothing cuts it off, every other
// control keeps it 2px outside, the active segment and tab have an edge in Dark only, and a link in text is underlined. Every answer is a stub.
import { expect, test, type Locator, type Page, type Route } from '@playwright/test';
import { themeColours } from '../src/lib/theme/design';
import { ENTRIES, auditTrail, reset, serve } from './review-server';
import { closeAdmin, openAdmin, type AdminSession } from './session';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const APP = '01930000-0000-7000-8000-000000000001';
const OTHER_APP = '01930000-0000-7000-8000-000000000002';
const CLEAR = 'rgba(0, 0, 0, 0)';

let session: AdminSession;
let page: Page;

test.beforeAll(async ({ browser, baseURL, request }) => {
	// NOTE: the timeout above does not reach a hook, and kubectl can take 10-20 s for the credential.
	test.setTimeout(120_000);
	session = await openAdmin(browser, baseURL, request);
	page = session.page;
});

test.afterAll(async () => {
	await closeAdmin(session);
});

const answer = (json: object) => (route: Route) => route.fulfill({ json });

/** The review server's 27 findings with one coverage gap and two pieces of software, for a user of `theme`. */
async function stub(theme: 'light' | 'dark') {
	reset();
	await page.unrouteAll({ behavior: 'ignoreErrors' });
	await serve(page, 'admin');
	await auditTrail(page);
	await page.route('**/api/v1/me/preferences', answer({ theme, single_key_shortcuts: true }));
	const coverage = {
		in_scope: 3,
		sbomd: 2,
		scanned: 2,
		failed: 1,
		unsupported: 0,
		no_database: 0,
		waiting: 0
	};
	const provenance = { sources: [], coverage, freshness: [], caveats: [] };
	await page.route(
		'**/api/v1/posture',
		answer({
			as_of: new Date().toISOString(),
			connections: 1,
			checking: { active: false },
			gaps: [{ kind: 'failed', count: 1 }],
			issues_trend: [],
			provenance
		})
	);
	const app = (id: string, name: string) => ({
		id,
		name,
		version: '1.0.0',
		type: 'image',
		source: { kind: 'registry', connection_id: OTHER_APP, host: 'ghcr.io' },
		state: 'checked',
		issues: 2,
		package_count: 3
	});
	const apps = [app(APP, 'payments-api'), app(OTHER_APP, 'billing')];
	await page.route('**/api/v1/artifacts?*', answer({ items: apps, page: { total: 2 } }));
	await page.route(
		'**/api/v1/artifacts/*',
		answer({
			...apps[0],
			digest: `sha256:${'1'.repeat(64)}`,
			tags: ['1.0.0'],
			packages: { count: 3 },
			issues_trend: [],
			provenance,
			signature: { state: 'pending' }
		})
	);
	const none = answer({ items: [], page: { total: 0 } });
	await page.route('**/api/v1/artifacts/*/audit-trail?*', none);
	await page.route('**/api/v1/connections?*', none);
	// Home asks for 10 rows; 2 of the 3 that need attention leave its "1 more" row to show.
	await page.route('**/api/v1/findings?*', (route) => {
		const url = new URL(route.request().url());
		if (url.searchParams.get('limit') === '10') url.searchParams.set('limit', '2');
		return route.fallback({ url: url.href });
	});
}

/** Focuses `item` as the keyboard does and reads its ring, its fill and the ancestors (or the window) that cut the ring off. */
// NOTE: no test may click or move the mouse before this: `:focus-visible` then stays off and a hover fills the row.
async function ring(item: Locator) {
	await item.focus();
	return item.evaluate((element) => {
		const style = getComputedStyle(element);
		const reach = parseFloat(style.outlineOffset) + parseFloat(style.outlineWidth);
		const box = element.getBoundingClientRect();
		const cuts = (left: number, top: number, width: number, height: number) =>
			box.left - reach < left - 0.5 ||
			box.top - reach < top - 0.5 ||
			box.right + reach > left + width + 0.5 ||
			box.bottom + reach > top + height + 0.5;
		const cutBy: string[] = [];
		if (cuts(0, 0, document.documentElement.clientWidth, window.innerHeight)) cutBy.push('window');
		for (let up = element.parentElement; up && up !== document.body; up = up.parentElement) {
			if (getComputedStyle(up).overflow === 'visible') continue;
			const { left, top } = up.getBoundingClientRect();
			if (cuts(left + up.clientLeft, top + up.clientTop, up.clientWidth, up.clientHeight))
				cutBy.push(up.className);
		}
		return {
			shown: element.matches(':focus-visible') && style.outlineStyle === 'solid',
			width: style.outlineWidth,
			offset: style.outlineOffset,
			color: style.outlineColor,
			fill: style.backgroundColor,
			cutBy
		};
	});
}

/** The inner edge of an active segment or tab: the colour of its 1px inset shadow, else the whole shadow (`none`). */
const edge = (item: Locator) =>
	item.evaluate((element) => {
		const shadow = getComputedStyle(element).boxShadow;
		return /(rgb\([^)]*\)) 0px 0px 0px 1px inset/.exec(shadow)?.[1] ?? shadow;
	});
const underline = (link: Locator) =>
	link.evaluate((element) => getComputedStyle(element).textDecorationLine);

for (const theme of ['light', 'dark'] as const) {
	test.describe(theme, () => {
		const colour = (role: string) => {
			const channels = themeColours(theme)[role].slice(1).match(/../g) ?? [];
			return `rgb(${channels.map((pair) => parseInt(pair, 16)).join(', ')})`;
		};

		const inside = async (item: Locator, name: string, color: string, fill: string) =>
			expect(await ring(item), name).toEqual({
				shown: true,
				width: '2px',
				offset: '-2px',
				color: colour(color),
				fill: fill === CLEAR ? CLEAR : colour(fill),
				cutBy: []
			});
		const plain = (item: Locator, name: string) => inside(item, name, 'focus', CLEAR);
		const selected = (item: Locator, name: string) => inside(item, name, 'lime', 'forest');
		const outside = async (item: Locator, name: string) =>
			expect(await ring(item), name).toMatchObject({
				shown: true,
				width: '2px',
				offset: '2px',
				cutBy: []
			});
		const activeEdge = async (item: Locator, name: string) =>
			expect(await edge(item), name).toBe(theme === 'dark' ? colour('forest-2') : 'none');

		/** The colour transitions have finished. */
		const settled = () =>
			page.waitForFunction(() =>
				document.getAnimations().every((animation) => !(animation instanceof CSSTransition))
			);
		/** Opens `path` in the theme, with its colour transitions finished. */
		async function open(path: string, ready: Locator) {
			await page.goto(path);
			await expect(ready).toBeVisible();
			await expect(page.locator('html')).toHaveClass(
				theme === 'dark' ? /\bdark\b/ : /^(?!.*\bdark\b)/
			);
			await settled();
		}
		const nav = () => page.getByRole('navigation', { name: 'Main' });
		const rows = () => page.locator('[data-issue-row]');
		const issueTab = () => page.locator('#issue-tab');

		test.beforeAll(async () => {
			await page.setViewportSize({ width: 1280, height: 800 });
			await stub(theme);
		});

		test('Home: the rows, the Overview tab, the sidebar and the links', async () => {
			await open('/', issueTab());
			await expect(rows()).toHaveCount(2);
			await selected(rows().first(), 'the open finding row');
			await plain(rows().nth(1), 'a finding row');
			await plain(page.locator('[data-needs-attention] [data-more]'), '1 more needs attention');
			await plain(page.locator('[data-open-issues] [data-group="critical"] a'), 'a summary row');
			await selected(issueTab(), 'the Overview tab');
			await activeEdge(issueTab(), 'the Overview tab');

			await inside(nav().getByRole('link', { name: 'Home' }), 'the active item', 'ink', 'lime');
			await inside(nav().getByRole('link', { name: 'Software' }), 'a nav item', 'lime', CLEAR);
			await outside(page.getByRole('button', { name: /Search or jump to/ }), 'Search');
			await outside(page.locator('button[aria-haspopup="menu"]'), 'the user menu');

			const seeAll = page.getByRole('link', { name: 'See all', exact: true });
			await outside(seeAll, 'See all');
			expect(await underline(seeAll)).toBe('underline');
			for (const alone of ['See them in Software', 'Sources'])
				expect(await underline(page.getByRole('link', { name: alone })), alone).toBe('none');
		});

		test('the icon rail: the active item and another', async () => {
			await page.setViewportSize({ width: 1100, height: 800 });
			try {
				await open('/', issueTab());
				await inside(nav().getByRole('link', { name: 'Home' }), 'the active item', 'ink', 'lime');
				await inside(nav().getByRole('link', { name: 'Software' }), 'a rail item', 'lime', CLEAR);
			} finally {
				await page.setViewportSize({ width: 1280, height: 800 });
			}
		});

		test('Findings: the rows, the Type filter, the Review tab, the pager and the links', async () => {
			await open('/findings', issueTab());
			await expect(rows()).toHaveCount(25);
			await selected(rows().first(), 'the open finding row');
			await plain(rows().nth(1), 'a finding row');
			await plain(page.locator('[data-more="high"]'), '2 more High');
			const segments = page.getByRole('group', { name: 'Type' }).getByRole('button');
			await selected(segments.first(), 'the active segment');
			await activeEdge(segments.first(), 'the active segment');
			await plain(segments.nth(1), 'a segment');
			expect(await edge(segments.nth(1)), 'a segment').toBe('none');
			await selected(issueTab(), 'the Review tab');
			await activeEdge(issueTab(), 'the Review tab');
			await outside(page.locator('[data-pager] button'), 'the pager');
			expect(await underline(page.getByRole('link', { name: 'See the map' }))).toBe('underline');

			const showAll = page.getByRole('link', { name: 'Show all groups' });
			await open('/findings?group=high', showAll);
			expect(await underline(showAll)).toBe('none');
		});

		test('Reports: the entry rows, the filters and the links (Story 5.5)', async () => {
			const entries = page.locator('[data-entry-row]');
			await open('/reports', entries.first());
			await expect(entries).toHaveCount(3);
			await plain(entries.first(), 'an entry row');
			await outside(page.getByRole('combobox', { name: 'Type' }), 'the Type menu');
			await outside(page.getByLabel('From'), 'the From day');
			await open(
				`/reports/audit-trail?entry=${ENTRIES[0].id}`,
				page.locator('[data-entry-detail]')
			);
			await selected(entries.first(), 'the open entry row');
			const only = page.getByRole('link', { name: 'Show only this subject' });
			await outside(only, 'Show only this subject');
			expect(await underline(only)).toBe('none');
		});

		test('Findings → History: the tabs and the link to Reports (Story 5.5)', async () => {
			await open('/findings', issueTab());
			await issueTab().focus();
			await page.keyboard.press('ArrowRight');
			const historyTab = page.getByRole('tab', { name: 'History' });
			await expect(historyTab).toBeFocused();
			await settled();
			await selected(historyTab, 'the History tab');
			await activeEdge(historyTab, 'the History tab');
			await plain(issueTab(), 'the Review tab');
			const link = page.locator('[data-trail-link]');
			await outside(link, 'See these entries in Reports');
			expect(await underline(link)).toBe('underline');
		});

		test('Software: the rows, the detail tabs and the finding rows', async () => {
			const tabs = page.getByRole('navigation', { name: 'Software details' }).getByRole('link');
			await open(`/software?software=${APP}`, rows().first());
			await selected(page.locator('[data-software-row]').first(), 'the open software row');
			await plain(page.locator('[data-software-row]').nth(1), 'a software row');
			await expect(tabs).toHaveCount(4);
			await selected(tabs.first(), 'the active tab');
			await activeEdge(tabs.first(), 'the active tab');
			for (const at of [1, 2, 3]) await plain(tabs.nth(at), `tab ${at + 1}`);
			expect(await edge(tabs.nth(1)), 'a tab').toBe('none');
			await plain(rows().first(), 'a finding row');
		});

		test('Settings → Sources: a vendor document row, closed and open (Story 5.7)', async () => {
			const document = {
				id: ENTRIES[0].id,
				vendor: 'Acme Security',
				format: 'openvex',
				version: 1,
				digest: `sha256:${'7'.repeat(64)}`,
				statements: 1,
				imported_at: '2026-12-25T10:00:00Z',
				imported_by: 'priya'
			};
			await page.route('**/api/v1/feeds', answer({ as_of: document.imported_at, feeds: [] }));
			await page.route(
				'**/api/v1/vex-documents?*',
				answer({ items: [document], page: { total: 1 } })
			);
			const none = answer({ items: [], page: { total: 0 } });
			await page.route('**/api/v1/vex-documents/*/statements?*', none);
			const row = page.locator('[data-vex-document]');
			await open('/settings/sources', row);
			await plain(row, 'a closed document row');
			await page.keyboard.press('Enter');
			await expect(row).toHaveAttribute('aria-expanded', 'true');
			await plain(row, 'an open document row');
		});

		test('Settings: the panel list and the theme segments', async () => {
			const theirs = page.getByRole('group', { name: 'Theme' });
			await open('/settings/personal', theirs);
			const panels = page.getByRole('navigation', { name: 'Settings panels' });
			await selected(panels.getByRole('link', { name: 'Personal' }), 'the open panel');
			await plain(panels.getByRole('link').first(), 'a panel');
			const [on, off] = theme === 'dark' ? ['Dark', 'Light'] : ['Light', 'Dark'];
			await selected(theirs.getByRole('button', { name: on }), 'the active theme');
			await activeEdge(theirs.getByRole('button', { name: on }), 'the active theme');
			await plain(theirs.getByRole('button', { name: off }), 'the other theme');
		});
	});
}
