// Story 5.2 (UX-DR9, UX-DR26, UX-DR38, UX-DR45): Findings in a browser. One number on Home, the summary, the menu and the badge; J, K and a click
// select, announce and cross the pages; the filters and `/` ask the server; a Software row opens its issue; axe passes. Every answer is a stub.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page, type Request, type Route } from '@playwright/test';
import { closeAdmin, openAdmin, type AdminSession } from './session';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const WCAG = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];
const PREFERENCES = '/api/v1/me/preferences';
const SOFTWARE = '01930000-0000-7000-8000-000000000001';

let session: AdminSession;
let page: Page;
let before: object;

/** 27 issues: 3 critical, the first exploited, and 24 high; two pages. */
const ISSUES = Array.from({ length: 27 }, (_, at) => ({
	id: `i${at + 1}`,
	vulnerability_id: `CVE-2026-${1000 + at}`,
	package: { name: at === 0 ? 'log4j-core' : `pkg-${at + 1}`, version: '1.0.0', type: 'npm' },
	group: at < 3 ? 'critical' : 'high',
	kev: at === 0,
	places: 1,
	first_place: { name: 'payments-api', version: '3.4.1' },
	triage_status: 'untriaged',
	mixed: 0,
	own_decisions: 0,
	needs_attention: at < 3,
	fix: { state: 'not-fixed', versions: [] },
	sources: ['grype_db'],
	details: { aliases: [`CVE-2026-${1000 + at}`] }
}));
const GROUPS = { licence: 0, critical: 0, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 };
const STATUSES = { untriaged: 0, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 };
const groupsOf = (list: typeof ISSUES) => ({
	...GROUPS,
	critical: list.filter((issue) => issue.group === 'critical').length,
	high: list.filter((issue) => issue.group === 'high').length
});

/** The findings call as the server filters it, over `ISSUES`; `asked` keeps each query of the Findings list. */
let asked: string[] = [];
function findings(route: Route) {
	const params = new URL(route.request().url()).searchParams;
	const limit = Number(params.get('limit') ?? 25);
	if (limit === 25) asked.push(params.toString());
	const q = params.get('q') ?? '';
	const searched = ISSUES.filter((issue) =>
		`${issue.package.name} ${issue.vulnerability_id}`.toLowerCase().includes(q.toLowerCase())
	);
	const typed = params.get('kind') === 'licence' ? [] : searched;
	const reviewed = typed.filter(
		(issue) =>
			(params.get('needs_attention') !== 'true' || issue.needs_attention) &&
			['untriaged', null].includes(params.get('status'))
	);
	const listed = reviewed.filter((issue) => [issue.group, null].includes(params.get('group')));
	const from = Number(params.get('cursor') ?? 0);
	const to = from + limit;
	return route.fulfill({
		json: {
			items: listed.slice(from, to),
			page: {
				total: listed.length,
				...(to < listed.length ? { next_cursor: String(to) } : {}),
				counts: {
					groups: groupsOf(ISSUES),
					exploited: 1,
					statuses: { ...STATUSES, untriaged: 27 },
					open: 27,
					reviewed: 0,
					decided: 0,
					needs_attention: 3
				},
				matching: {
					groups: groupsOf(reviewed),
					kinds: { all: searched.length, vulnerability: searched.length, licence: 0 },
					statuses: { ...STATUSES, untriaged: typed.length },
					decided: 0
				}
			}
		}
	});
}

const COVERAGE = {
	in_scope: 3,
	sbomd: 3,
	scanned: 3,
	failed: 0,
	unsupported: 0,
	no_database: 0,
	waiting: 0
};
const PROVENANCE = { sources: [], coverage: COVERAGE, freshness: [], caveats: [] };

test.beforeAll(async ({ browser, baseURL, request }) => {
	session = await openAdmin(browser, baseURL, request);
	page = session.page;
	const { headers } = session;
	before = await (await page.request.get(PREFERENCES, { headers })).json();
	await page.request.put(PREFERENCES, { headers, data: { ...before, single_key_shortcuts: true } });
	await page.route('**/api/v1/posture', (route) =>
		route.fulfill({
			json: {
				as_of: new Date().toISOString(),
				connections: 1,
				checking: { active: false },
				gaps: [],
				issues_trend: [],
				provenance: PROVENANCE
			}
		})
	);
	await page.route('**/api/v1/findings?*', findings);
	await page.route('**/api/v1/findings/*', (route) => {
		const id = new URL(route.request().url()).pathname.split('/').at(-1);
		const issue = ISSUES.find((candidate) => candidate.id === id);
		const order = {
			group: 'high',
			position: 1,
			group_size: 1,
			inputs: [],
			words: `Order of ${id}.`
		};
		return issue
			? route.fulfill({
					json: { issue, order, decisions: [], checked_at: new Date().toISOString() }
				})
			: route.fulfill({ status: 404, json: { error: { code: 'not_found', message: 'No.' } } });
	});
});

test.afterAll(async () => {
	if (before) await page.request.put(PREFERENCES, { headers: session.headers, data: before });
	await closeAdmin(session);
});

/** Opens `path` once the preferences are here: single keys do nothing before that. */
async function open(path: string) {
	// NOTE: wait only after the commit, or a late answer to the page before counts as this one's.
	await page.goto(path, { waitUntil: 'commit' });
	const preferences = await page.waitForResponse((response) =>
		response.url().endsWith(PREFERENCES)
	);
	await preferences.finished();
}
const rows = () => page.locator('[data-issue-row]');
const current = () => page.locator('[data-issue-row][aria-current="true"]');
const title = () => page.locator('[data-issue-overview] h2');
const position = () => page.locator('[data-position]');
const scrollPlace = () => page.evaluate(() => window.scrollY);
const region = () => page.locator('[role="status"][aria-live="polite"][aria-atomic="true"]');
const menu = () => page.getByRole('combobox', { name: 'Review status' });
const field = () => page.getByRole('searchbox', { name: 'Find a package or vulnerability' });

test('Home, the summary line, the menu and the badge show one Needs attention number; Home’s links open the filters', async () => {
	await page.goto('/');
	await expect(page.locator('[data-summary]')).toHaveText(
		'3 need attention today. 27 not reviewed yet.'
	);
	await page.locator('[data-open-issues] [data-group="high"] a').click();
	await expect(page).toHaveURL(/\/findings\?review=all&group=high$/);
	await expect(page.locator('[data-scope]')).toHaveText('24 findings · All statuses · High');
	await expect(page.locator('[data-summary]')).toHaveText(
		'3 need attention today. 27 not reviewed yet.'
	);
	await expect(menu().locator('option').first()).toHaveText('Needs attention 3');
	await expect(page.getByRole('link', { name: 'Findings, 3 need attention' })).toBeVisible();
	await page.getByRole('link', { name: 'Show all groups' }).click();
	await expect(page).toHaveURL(/\/findings\?review=all$/);
	// Another type closes the open group.
	await page.goBack();
	await expect(page).toHaveURL(/group=high$/);
	await page.getByRole('button', { name: 'Vulnerabilities 27' }).click();
	await expect(page).toHaveURL(/\/findings\?review=all&type=vulnerabilities$/);
});

test('J, K and a click select, announce and fill the detail; the keys cross the pages and stop at the ends', async () => {
	await open('/findings');
	await expect(rows()).toHaveCount(25);
	await expect(title()).toHaveText('log4j-core 1.0.0');
	await expect(position()).toContainText('1 of 27');
	await page.keyboard.press('k');
	await page.waitForTimeout(300);
	await expect(page).toHaveURL(/\/findings$/);
	await page.keyboard.press('j');
	await expect(page).toHaveURL(/\/findings\?issue=i2$/);
	await expect(title()).toHaveText('pkg-2 1.0.0');
	await expect(position()).toContainText('2 of 27');
	await expect(region()).toHaveText('Findings — pkg-2 1.0.0 CVE-2026-1001');
	await rows().nth(12).scrollIntoViewIfNeeded();
	const place = await scrollPlace();
	expect(place).toBeGreaterThan(0);
	for (const [select, name] of [
		[() => rows().nth(12).click(), 'pkg-13 1.0.0'],
		[() => page.keyboard.press('j'), 'pkg-14 1.0.0'],
		[() => page.keyboard.press('k'), 'pkg-13 1.0.0']
	] as const) {
		await select();
		await expect(title()).toHaveText(name);
		await expect(page).toHaveURL(new RegExp(`issue=i${name.slice(4, 6)}$`));
		expect(await scrollPlace()).toBe(place);
	}
	await rows().nth(24).click();
	await expect(title()).toHaveText('pkg-25 1.0.0');
	await expect(page.locator('[data-issue-overview]')).toBeInViewport();
	await page.keyboard.press('j');
	await expect(title()).toHaveText('pkg-26 1.0.0');
	await expect(page.locator('[data-pager]')).toContainText('26–27 of 27 · page 2 of 2');
	await expect(current()).toHaveCount(1);
	await expect(position()).toContainText('26 of 27');
	await page.keyboard.press('j');
	await expect(title()).toHaveText('pkg-27 1.0.0');
	await page.keyboard.press('j');
	await page.waitForTimeout(300);
	await expect(title()).toHaveText('pkg-27 1.0.0');
	await page.keyboard.press('k');
	await expect(title()).toHaveText('pkg-26 1.0.0');
	await page.keyboard.press('k');
	await expect(title()).toHaveText('pkg-25 1.0.0');
	await expect(position()).toContainText('25 of 27');
	await expect(current()).toBeInViewport();
});

test('quick J presses each move one row, though the detail and the session answer late', async () => {
	const late = async (route: Route) => {
		await new Promise((resolve) => setTimeout(resolve, 1_500));
		await route.fallback().catch(() => {});
	};
	await open('/reports');
	await open('/findings');
	await expect(rows()).toHaveCount(25);
	await expect(page.locator('[data-order]')).toHaveText('Order of i1.');
	const read: string[] = [];
	const count = (request: Request) => {
		if (/\/findings\/i\d+$/.test(request.url())) read.push(request.url().split('/').at(-1) ?? '');
	};
	page.on('request', count);
	await page.route('**/api/v1/findings/*', late);
	await page.route('**/api/v1/me', late);
	try {
		for (let press = 0; press < 12; press += 1) await page.keyboard.press('j');
		await expect(position()).toContainText('13 of 27', { timeout: 1_000 });
		await expect(page).toHaveURL(/\/findings\?issue=i13$/);
		await expect(page.locator('[data-order]')).toHaveText('Order of i13.');
		// Each read ranks the fleet, so the rows passed on the way are not read.
		expect(read.length).toBeLessThan(6);
		expect(read.at(-1)).toBe('i13');
		// The walk adds no step to the history: Back leaves it.
		await page.goBack();
		await expect(page).toHaveURL(/\/reports\/audit-trail$/);
	} finally {
		page.off('request', count);
		await page.unroute('**/api/v1/findings/*', late);
		await page.unroute('**/api/v1/me', late);
	}
});

test('a link to a finding off the page shows it with no current row, and J starts at the first; a gone one gives the first row', async () => {
	await open('/findings?issue=i27');
	await expect(title()).toHaveText('pkg-27 1.0.0');
	await expect(page.locator('[data-order]')).toHaveText('Order of i27.');
	await expect(current()).toHaveCount(0);
	await expect(position()).toHaveCount(0);
	await page.keyboard.press('j');
	await expect(title()).toHaveText('log4j-core 1.0.0');
	await open('/findings?issue=unknown');
	await expect(title()).toHaveText('log4j-core 1.0.0');
	await expect(current()).toHaveCount(1);
});

test('the old address /issues opens Findings with the same query and row, and Back skips it', async () => {
	const query = '?review=all&type=vulnerabilities&q=pkg&group=high&issue=i4';
	await open('/');
	await open(`/issues${query}`);
	await expect(page).toHaveURL(`/findings${query}`);
	await expect(title()).toHaveText('pkg-4 1.0.0');
	await expect(page.locator('[data-scope]')).toHaveText(
		'24 findings · All statuses · Vulnerabilities · High · “pkg”'
	);
	await page.goBack();
	await expect(page).toHaveURL('/');
	await open('/issues');
	await expect(page).toHaveURL('/findings');
	await expect(rows()).toHaveCount(25);
});

test('/ focuses the search, which asks the server and starts at page 1; the type and status narrow it; Clear search gives it back', async () => {
	await open('/findings');
	await page.getByRole('button', { name: 'Next', exact: true }).click();
	await expect(page.locator('[data-pager]')).toContainText('page 2 of 2');
	asked = [];
	await page.keyboard.press('/');
	await expect(field()).toBeFocused();
	await page.keyboard.type('pkg');
	await expect(page).toHaveURL(/\/findings\?q=pkg$/);
	asked = [];
	await page.keyboard.type('-2');
	await expect(page).toHaveURL(/\/findings\?q=pkg-2$/);
	await expect(page.locator('[data-scope]')).toHaveText('9 findings · Not reviewed yet · “pkg-2”');
	await expect(page.locator('[data-pager]')).toContainText('1–9 of 9 · page 1 of 1');
	expect(asked).toEqual(['limit=25&status=untriaged&q=pkg-2']);
	await expect(field()).toBeFocused();
	await expect(menu().locator('option').first()).toHaveText('Needs attention 3');
	await menu().selectOption('mitigated');
	await expect(page).toHaveURL(/\/findings\?review=mitigated&q=pkg-2$/);
	await expect(page.locator('[data-empty]')).toContainText(
		'No findings match “pkg-2” with these filters.'
	);
	await page.getByRole('link', { name: 'Clear search' }).click();
	await expect(field()).toHaveValue('');
	await expect(page.locator('[data-empty]')).toContainText(
		'No findings have the status Mitigated.'
	);
	await page.getByRole('link', { name: 'Show all statuses' }).click();
	await expect(rows()).toHaveCount(25);
	await page.getByRole('button', { name: 'Licences 0' }).click();
	await expect(page).toHaveURL(/\/findings\?review=all&type=licences$/);
	await expect(page.locator('[data-empty]')).toContainText('Armoury does not check licences yet.');
	await page.goBack();
	await expect(rows()).toHaveCount(25);
	// The palette runs the same action, and the focus stays in the field after it closes.
	await page.keyboard.press('ControlOrMeta+k');
	await page.getByRole('dialog').getByRole('combobox').fill('Search the findings');
	await page.keyboard.press('Enter');
	await expect(page.getByRole('dialog')).toHaveCount(0);
	await expect(field()).toBeFocused();
});

test('changes made while the session answers late all apply, and typing adds no history', async () => {
	const late = async (route: Route) => {
		await new Promise((resolve) => setTimeout(resolve, 1_500));
		await route.fallback().catch(() => {});
	};
	await open('/reports');
	await page
		.getByRole('navigation', { name: 'Main' })
		.getByRole('link', { name: /^Findings/ })
		.click();
	await expect(rows()).toHaveCount(25);
	await page.route('**/api/v1/me', late);
	try {
		await field().fill('pkg');
		await expect(page.locator('[data-scope]')).toContainText('“pkg”', { timeout: 1_200 });
		await menu().selectOption('all');
		await page.getByRole('button', { name: /^Vulnerabilities/ }).click();
		await expect(page).toHaveURL(/\/findings\?review=all&type=vulnerabilities&q=pkg$/);
		// Emptied before the URL has the search: the list follows the field.
		await field().fill('left');
		await expect(page.locator('[data-scope]')).toContainText('“left”', { timeout: 1_200 });
		await field().fill('');
		await expect(rows()).toHaveCount(25);
		await expect(page).toHaveURL(/\/findings\?review=all&type=vulnerabilities$/);
		await expect(field()).toHaveValue('');
	} finally {
		await page.unroute('**/api/v1/me', late);
	}
	await open('/reports');
	await page
		.getByRole('navigation', { name: 'Main' })
		.getByRole('link', { name: /^Findings/ })
		.click();
	await expect(rows()).toHaveCount(25);
	for (const typed of ['p', 'pk', 'pkg']) {
		await field().fill(typed);
		await expect(page).toHaveURL(new RegExp(`q=${typed}$`));
	}
	await page.goBack();
	await expect(page).toHaveURL(/\/reports\/audit-trail$/);
});

test('a page past the end of a list that shrank gives the first page', async () => {
	await open('/findings');
	await page.getByRole('button', { name: 'Next', exact: true }).click();
	await expect(rows()).toHaveCount(2);
	const shrunk = ISSUES.splice(20);
	try {
		await page.evaluate(() => window.dispatchEvent(new Event('visibilitychange')));
		await expect(page.locator('[data-pager]')).toContainText('1–20 of 20 · page 1 of 1');
		await expect(rows()).toHaveCount(20);
	} finally {
		ISSUES.push(...shrunk);
	}
});

test('stacked, / closes the open finding and focuses the search', async () => {
	await page.setViewportSize({ width: 900, height: 800 });
	try {
		await open('/findings?issue=i4');
		await expect(title()).toBeVisible();
		await expect(field()).toBeHidden();
		await page.keyboard.press('/');
		await expect(field()).toBeFocused();
		await expect(page).toHaveURL(/\/findings$/);
	} finally {
		await page.setViewportSize({ width: 1280, height: 800 });
	}
});

test('a Software finding row opens that finding with its pill, KEV tag and technical details', async () => {
	const software = {
		id: SOFTWARE,
		name: 'payments-api',
		version: '3.4.1',
		type: 'image',
		source: { kind: 'registry', connection_id: SOFTWARE, host: 'ghcr.io' },
		state: 'checked',
		issues: 27,
		package_count: 3
	};
	await page.route('**/api/v1/artifacts?*', (route) =>
		route.fulfill({ json: { items: [software], page: { total: 1 } } })
	);
	await page.route(`**/api/v1/artifacts/${SOFTWARE}`, (route) =>
		route.fulfill({
			json: {
				...software,
				digest: `sha256:${'a'.repeat(64)}`,
				tags: ['3.4.1'],
				issues_trend: [],
				provenance: PROVENANCE,
				signature: { state: 'pending' }
			}
		})
	);
	await open(`/software?software=${SOFTWARE}&tab=issues`);
	await rows().first().click();
	await expect(page).toHaveURL(new RegExp(`/findings\\?review=all&issue=i1&software=${SOFTWARE}$`));
	const detail = page.locator('[data-issue-overview]');
	await expect(detail.getByRole('tab')).toHaveText(['Review', 'History']);
	await expect(detail.getByText('Actively exploited')).toBeVisible();
	await expect(detail.locator('[data-kev-tag]')).toHaveText('KEV');
	await expect(detail.locator('[data-technical-details]')).toContainText('CVE-2026-1000');
});

test('the list, a selected finding and an empty list pass axe, and reflow with no horizontal scroll', async () => {
	for (const [path, ready] of [
		['/findings?issue=i4', '[data-issue-overview]'],
		['/findings?review=mitigated', '[data-empty]']
	]) {
		for (const width of [1440, 1100, 900, 320]) {
			await page.setViewportSize({ width, height: 800 });
			await open(path);
			await expect(page.locator(ready), `${path} at ${width}px`).toBeVisible();
			await page.waitForFunction(() =>
				document.getAnimations().every((animation) => !(animation instanceof CSSTransition))
			);
			const { violations } = await new AxeBuilder({ page }).withTags(WCAG).analyze();
			expect(
				violations.map(
					(violation) =>
						`${violation.id}: ${violation.nodes.map((node) => node.target).join(' | ')}`
				),
				`${path} at ${width}px`
			).toEqual([]);
			const overflow = await page.evaluate(
				() => document.documentElement.scrollWidth - document.documentElement.clientWidth
			);
			expect(overflow, `${path} at ${width}px: horizontal scroll`).toBeLessThanOrEqual(0);
		}
	}
	await page.setViewportSize({ width: 1280, height: 800 });
});
