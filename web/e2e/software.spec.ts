// Story 2.11 (FR18, UX-DR25, UX-DR29, UX-DR41): Software lists its rows, selects one by `?software=`, opens its tabs,
// pages forward and back, shows Check again's step and its inline error (absent from an auditor's palette), and the
// unreachable registry's band with Try again; the stubbed view passes axe. Every answer is a stub through `page.route`, so the cluster's state does not matter.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page, type Route } from '@playwright/test';
import { signInAdmin, signOut, type AdminSession } from './session';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const WCAG = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];
const GHCR = '01930000-0000-7000-8000-0000000000c1';
const DOWN = '01930000-0000-7000-8000-0000000000c2';
const id = (n: number) => `01930000-0000-7000-8000-00000000000${n}`;

let session: AdminSession;
let page: Page;
/** The `artifact_id` of each findings call: the Overview's issues are this software's only. */
let issueCalls: string[] = [];

test.beforeAll(async ({ browser, baseURL, request }) => {
	session = await signInAdmin(browser, baseURL, request);
	page = session.page;
});

test.afterAll(async () => {
	await signOut(session);
});

const row = (n: number, name: string, more: object = {}) => ({
	id: id(n),
	name,
	version: '1.0.0',
	type: 'image',
	source: { kind: 'registry', connection_id: GHCR, host: 'ghcr.io' },
	state: 'checked',
	issues: 0,
	package_count: 3,
	...more
});

const LIST = {
	items: [
		row(1, 'payments-api', { issues: 2 }),
		row(2, 'billing'),
		row(3, 'legacy-ftp', {
			source: { kind: 'registry', connection_id: DOWN, host: 'registry.acme.internal' }
		})
	],
	page: { total: 3 }
};

const detail = (n: number, step?: string) => ({
	...LIST.items[n - 1],
	...(step ? { step } : {}),
	digest: `sha256:${String(n).repeat(64)}`,
	tags: ['1.0.0'],
	packages: { count: 3 },
	issues_trend: [],
	provenance: {
		sources: [],
		coverage: {
			in_scope: 1,
			sbomd: 1,
			scanned: 1,
			failed: 0,
			unsupported: 0,
			no_database: 0,
			waiting: 0
		},
		freshness: [],
		caveats: []
	},
	signature: { state: 'pending' }
});

const EMPTY_FINDINGS = {
	items: [],
	page: {
		total: 0,
		counts: {
			groups: { licence: 0, critical: 0, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 },
			exploited: 0,
			statuses: { untriaged: 0, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 },
			open: 0,
			reviewed: 0,
			needs_attention: 0
		},
		matching: {
			groups: { licence: 0, critical: 0, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 },
			kinds: { all: 0, vulnerability: 0, licence: 0 },
			statuses: { untriaged: 0, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 }
		}
	}
};

const FAILING = {
	id: DOWN,
	kind: 'registry',
	url: 'https://registry.acme.internal',
	auth_type: 'anonymous',
	discovery_mode: 'catalog',
	repositories: [],
	status: 'failing',
	last_success_at: '2026-12-07T14:02:00Z',
	last_error: { code: 'unreachable', message: 'refused', at: '2026-12-07T14:10:00Z' },
	images_found: 1,
	created_at: '2026-12-01T09:00:00Z'
};

const POSTURE = {
	as_of: new Date().toISOString(),
	connections: 2,
	checking: { active: false },
	gaps: [],
	issues_trend: [],
	provenance: {
		sources: [],
		coverage: {
			in_scope: 3,
			sbomd: 3,
			scanned: 3,
			failed: 0,
			unsupported: 0,
			no_database: 0,
			waiting: 0
		},
		freshness: [],
		caveats: []
	}
};

/** Stubs every Software call; `checks` answers Check again with each status in turn, then 202. */
async function stub(checks: number[] = []) {
	let checked = false;
	issueCalls = [];
	const answer = (json: object) => (route: Route) => route.fulfill({ json });
	await page.unrouteAll({ behavior: 'ignoreErrors' });
	// NOTE: Light is also the theme before this answer, so no colour transition runs under axe (DW-172).
	await page.route(
		'**/api/v1/me/preferences',
		answer({ theme: 'light', single_key_shortcuts: true })
	);
	await page.route('**/api/v1/posture', answer(POSTURE));
	await page.route('**/api/v1/artifacts?*', (route) =>
		route.fulfill({
			json: checked
				? {
						...LIST,
						items: [{ ...LIST.items[0], step: 'reading_packages' }, ...LIST.items.slice(1)]
					}
				: LIST
		})
	);
	await page.route('**/api/v1/artifacts/*', (route) => {
		const n = Number(route.request().url().slice(-1));
		return route.fulfill({ json: detail(n, checked && n === 1 ? 'reading_packages' : undefined) });
	});
	await page.route('**/api/v1/artifacts/*/packages?*', answer({ items: [], page: { total: 0 } }));
	await page.route(
		'**/api/v1/artifacts/*/audit-trail?*',
		answer({ items: [], page: { total: 0 } })
	);
	await page.route('**/api/v1/artifacts/*/checks', (route) => {
		const status = checks.shift() ?? 202;
		checked = status === 202;
		return status === 202
			? route.fulfill({ status })
			: route.fulfill({
					status,
					json: { error: { code: 'internal', message: 'Something went wrong on the server.' } }
				});
	});
	await page.route('**/api/v1/findings?*', (route) => {
		const artifact = new URL(route.request().url()).searchParams.get('artifact_id');
		if (artifact) issueCalls.push(artifact);
		return route.fulfill({ json: EMPTY_FINDINGS });
	});
	await page.route('**/api/v1/connections?*', answer({ items: [FAILING], page: { total: 1 } }));
	await page.route('**/api/v1/connections/*/retries', (route) =>
		route.fulfill({
			status: 503,
			json: { error: { code: 'not_ready', message: 'Armoury cannot reach its database.' } }
		})
	);
}

test('the list selects a row by ?software= and opens its tabs', async () => {
	await stub();
	await page.goto('/software');
	await expect(page.locator('[data-summary]')).toHaveText('3 pieces of software.');
	const rows = page.locator('[data-software-row]');
	await expect(rows).toHaveCount(3);
	await expect(rows.first()).toHaveAttribute('aria-current', 'true');
	await expect.poll(() => issueCalls).toContain(id(1));
	await rows.nth(1).click();
	await expect(page).toHaveURL(new RegExp(`software=${id(2)}`));
	await expect(rows.nth(1)).toHaveAttribute('aria-current', 'true');
	await page.getByRole('link', { name: /^Packages/ }).click();
	await expect(page).toHaveURL(/tab=packages/);
	await expect(page.getByText('No packages in its SBOM.')).toBeVisible();
});

test('Review decisions (VEX) gives the file of this software only; with none, neither the tab nor the palette has a download (Story 5.6)', async () => {
	await stub();
	const block = page.locator('[data-vex-export]');
	const action = 'Download review decisions (VEX) as CycloneDX: payments-api 1.0.0';
	const search = async () => {
		await page.keyboard.press('ControlOrMeta+k');
		await page.getByRole('dialog').getByRole('combobox').fill('Download review decisions');
	};
	await page.goto(`/software?software=${id(1)}&tab=issues`);
	await expect(block).toContainText('No finding is reviewed yet');
	await search();
	await expect(page.getByRole('option', { name: /Download review decisions/ })).toHaveCount(0);
	await page.keyboard.press('Escape');

	const { page: counts } = EMPTY_FINDINGS;
	const statuses = { ...counts.matching.statuses, accepted: 2 };
	const reviewed = { ...counts, matching: { ...counts.matching, statuses } };
	await page.route('**/api/v1/findings?*', (route) =>
		route.fulfill({ json: { items: [], page: reviewed } })
	);
	const asked: string[] = [];
	await page.route('**/api/v1/vex?*', (route) => {
		asked.push(new URL(route.request().url()).search);
		return route.fulfill({ json: {} });
	});
	await page.reload();
	await expect(block).toContainText('The decisions on 2 reviewed findings');
	const names: string[] = [];
	page.on('download', (file) => names.push(file.suggestedFilename()));
	await block.getByRole('button', { name: 'Download', exact: true }).click();
	await expect.poll(() => names).toEqual(['payments-api-1.0.0-review-decisions.openvex.json']);
	await search();
	await page.getByRole('option', { name: action, exact: true }).click();
	await expect.poll(() => names).toHaveLength(2);
	expect(names[1]).toBe('payments-api-1.0.0-review-decisions.cdx.json');
	expect(asked).toEqual([
		`?format=openvex&artifact_id=${id(1)}`,
		`?format=cyclonedx&artifact_id=${id(1)}`
	]);
});

test('the pager pages forward and back, keeping its trail', async () => {
	await stub();
	const many = Array.from({ length: 26 }, (_, at) =>
		row(1, `app-${String(at + 1).padStart(2, '0')}`, {
			id: `01930000-0000-7000-8000-0000000001${String(at + 1).padStart(2, '0')}`
		})
	);
	await page.route('**/api/v1/artifacts?*', (route) => {
		const cursor = new URL(route.request().url()).searchParams.get('cursor');
		return route.fulfill({
			json:
				cursor === 'page-2'
					? { items: many.slice(25), page: { total: 26 } }
					: { items: many.slice(0, 25), page: { total: 26, next_cursor: 'page-2' } }
		});
	});
	await page.route('**/api/v1/artifacts/*', (route) =>
		route.fulfill({ json: { ...detail(2), id: route.request().url().split('/').pop() } })
	);
	await page.goto('/software');
	const pager = page.locator('[data-pager]');
	const rows = page.locator('[data-software-row]');
	await expect(pager).toContainText('1–25 of 26 · page 1 of 2');
	await expect(pager.getByRole('button', { name: 'Previous' })).toHaveCount(0);
	await pager.getByRole('button', { name: 'Next' }).click();
	await expect(pager).toContainText('26–26 of 26 · page 2 of 2');
	await expect(rows).toHaveCount(1);
	await expect(pager.getByRole('button', { name: 'Next' })).toHaveCount(0);
	await pager.getByRole('button', { name: 'Previous' }).click();
	await expect(pager).toContainText('1–25 of 26 · page 1 of 2');
	await expect(rows).toHaveCount(25);
});

test('Check again shows the inline error with Try again, then the step text', async () => {
	await stub([500]);
	await page.goto(`/software?software=${id(1)}`);
	await page.getByRole('button', { name: 'Check again' }).click();
	const error = page.locator('[data-check-again] [role="alert"]');
	await expect(error).toContainText('Something went wrong on the server.');
	await error.getByRole('button', { name: 'Try again' }).click();
	await expect(error).toHaveCount(0);
	// The detail and the row refetch and show the step until it is done.
	await expect(page.locator('[data-step]')).toHaveText('Reading packages · step 1 of 2');
	await expect(page.locator('[data-software-row]').first()).toContainText(
		'Reading packages · step 1 of 2'
	);
});

test('an unreachable registry shows its band; a failed Try again shows the inline error', async () => {
	await stub();
	await page.goto('/software');
	const band = page.locator('[data-error-band]');
	await expect(band).toContainText('We can’t reach registry.acme.internal');
	await expect(band).toContainText('Nothing has been removed.');
	await expect(page.locator('[data-as-of]')).toContainText('· registry.acme.internal');
	await band.getByRole('button', { name: 'Try again' }).first().click();
	await expect(band.locator('[role="alert"]')).toContainText('Armoury cannot reach its database.');
});

test('an auditor’s palette leaves out Check again (DW-62)', async () => {
	const dialog = page.getByRole('dialog', { name: 'Search or jump to' });
	const searchFor = async (words: string) => {
		await page.getByRole('button', { name: /Search or jump to/ }).click();
		await expect(dialog.getByRole('combobox')).toBeFocused();
		await page.keyboard.type(words);
	};
	await stub();
	await page.goto(`/software?software=${id(1)}`);
	await expect(page.locator('[data-software-info]')).toBeVisible();
	await searchFor('check again');
	await expect(dialog.getByRole('option', { name: /^Check again/ })).toHaveCount(1);
	await page.keyboard.press('Escape');

	await page.route('**/api/v1/me', (route) =>
		route.fulfill({ json: { username: 'auditor', role: 'auditor' } })
	);
	await page.goto(`/software?software=${id(1)}`);
	await expect(page.locator('[data-software-info]')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Check again' })).toHaveCount(0);
	await searchFor('check again');
	await expect(dialog.getByRole('option').first()).toBeVisible();
	await expect(dialog.getByRole('option', { name: /^Check again/ })).toHaveCount(0);
	await page.keyboard.press('Escape');
});

test('the stubbed Software passes axe', async () => {
	await stub();
	await page.goto(`/software?software=${id(1)}`);
	await expect(page.locator('[data-software-info]')).toBeVisible();
	await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
	const results = await new AxeBuilder({ page }).withTags(WCAG).analyze();
	expect(results.violations).toEqual([]);
});

test('once an agent reports, the Not deployed hint shows on focus and on hover (Story 3.5)', async () => {
	await stub();
	const [payments, ...rest] = LIST.items;
	const reported = {
		items: [
			{ ...payments, deployment: { copies: 4, clusters: 1, cluster: 'prod-eu-west' } },
			...rest.map((item) => ({ ...item, deployment: { copies: 0, clusters: 0 } }))
		],
		page: LIST.page,
		deployment: { deployed: 1, not_deployed: 2 }
	};
	// A later route wins, so the list answers with deployment counts.
	await page.route('**/api/v1/artifacts?*', (route) => route.fulfill({ json: reported }));
	await page.goto('/software');
	await expect(page.locator('[data-summary]')).toHaveText(
		'3 pieces of software. 1 deployed, 2 not deployed.'
	);
	const hint = page.locator('[data-not-deployed-hint]');
	const tooltip = page.getByRole('tooltip');
	await hint.focus();
	await expect(tooltip).toHaveText('Not seen running in any connected cluster.');
	await page.keyboard.press('Escape');
	await expect(tooltip).toHaveCount(0);
	await page.locator('[data-summary]').hover();
	await hint.hover();
	await expect(tooltip).toHaveText('Not seen running in any connected cluster.');
	const results = await new AxeBuilder({ page }).withTags(WCAG).analyze();
	expect(results.violations).toEqual([]);
});
