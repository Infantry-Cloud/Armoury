// Stories 2.9 and 2.10 (FR16, UX-DR13, UX-DR22): Home asks for the posture and findings again every 10 s while software
// waits its turn, and not when all is checked; a Needs attention row selects its issue, the sidebar and its rail count
// them, and the stubbed Home passes axe. Both answers are stubs through `page.route`, so the cluster's state does not matter.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { signInAdmin, signOut, type AdminSession } from './session';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const POSTURE = '**/api/v1/posture';
const FINDINGS = '**/api/v1/findings?*';
const WCAG = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

let session: AdminSession;
let page: Page;

test.beforeAll(async ({ browser, baseURL, request }) => {
	session = await signInAdmin(browser, baseURL, request);
	page = session.page;
});

test.afterAll(async () => {
	await signOut(session);
});

/** A one-connection answer: 10 in scope with 4 waiting while `active`, else 3 all checked. */
function answer(active: boolean) {
	const [inScope, scanned, waiting] = active ? [10, 6, 4] : [3, 3, 0];
	return {
		as_of: new Date().toISOString(),
		connections: 1,
		checking: { active },
		gaps: [],
		issues_trend: [],
		provenance: {
			sources: [],
			coverage: {
				in_scope: inScope,
				sbomd: scanned,
				scanned,
				failed: 0,
				unsupported: 0,
				no_database: 0,
				waiting
			},
			freshness: [],
			caveats: []
		}
	};
}

/** No issue found: every count 0. */
function noIssues() {
	const groups = { licence: 0, critical: 0, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 };
	const statuses = { untriaged: 0, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 };
	return {
		items: [],
		page: {
			total: 0,
			counts: { groups, exploited: 0, statuses, open: 0, reviewed: 0, needs_attention: 0 }
		}
	};
}

/** Serves `answer(active)` for every posture call and `findings` for every findings call; counts each. */
async function stub(active: boolean, findings: object = noIssues()) {
	let posture = 0;
	let found = 0;
	await page.unroute(POSTURE);
	await page.route(POSTURE, (route) => {
		posture += 1;
		return route.fulfill({ json: answer(active) });
	});
	await page.unroute(FINDINGS);
	await page.route(FINDINGS, (route) => {
		found += 1;
		return route.fulfill({ json: findings });
	});
	return { posture: () => posture, findings: () => found };
}

test('while software waits its turn, Home shows the Checking band and asks again within 15 s', async () => {
	const calls = await stub(true);
	await page.goto('/');
	await expect(page.locator('[data-checking-band]')).toContainText(
		'Checking 4 more pieces of software…'
	);
	await expect.poll(calls.posture, { timeout: 15_000 }).toBeGreaterThanOrEqual(2);
	await expect.poll(calls.findings, { timeout: 15_000 }).toBeGreaterThanOrEqual(2);
});

test('with everything checked, Home asks one time and then waits', async () => {
	const { posture: calls } = await stub(false);
	await page.goto('/');
	await expect(page.locator('[data-summary]')).toHaveText('Nothing needs you today.');
	expect(calls()).toBe(1);
	// Longer than one 10 s poll.
	await page.waitForTimeout(12_000);
	expect(calls()).toBe(1);
	await expect(page.locator('[data-checking-band]')).toHaveCount(0);
});

/** Two critical issues that need attention, `a` on 3 places and `b` on 1. */
function needsAttention() {
	const issue = (id: string, places: number) => ({
		id,
		vulnerability_id: `CVE-2026-000${places}`,
		package: { name: `pkg-${id}`, version: '1.0.0', type: 'npm' },
		group: 'critical',
		kev: false,
		places,
		first_place: { name: 'payments-api' },
		triage_status: 'untriaged',
		needs_attention: true,
		fix: { state: 'not-fixed', versions: [] }
	});
	const groups = { licence: 0, critical: 2, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 };
	const statuses = { untriaged: 2, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 };
	return {
		items: [issue('a', 3), issue('b', 1)],
		page: {
			total: 2,
			counts: { groups, exploited: 0, statuses, open: 2, reviewed: 0, needs_attention: 2 }
		}
	};
}

test('a Needs attention row selects its issue: the detail and the URL follow, and the badge counts them', async () => {
	await stub(false, needsAttention());
	await page.goto('/');
	const rows = page.locator('[data-issue-row]');
	await expect(rows).toHaveCount(2);
	await expect(rows.first()).toHaveAttribute('aria-current', 'true');
	await expect(page.locator('[data-issue-overview] h2')).toHaveText('pkg-a 1.0.0');
	await rows.nth(1).click();
	await expect(page).toHaveURL(/\/\?issue=b$/);
	await expect(rows.nth(1)).toHaveAttribute('aria-current', 'true');
	await expect(page.locator('[data-issue-overview] h2')).toHaveText('pkg-b 1.0.0');
	const issues = page.getByRole('link', { name: 'Issues, 2 need attention' });
	await expect(issues).toBeVisible();
	await expect(issues.locator('[data-badge]')).toHaveText('2');
	// The rail keeps the count in the link's name and its badge.
	await page.setViewportSize({ width: 1100, height: 800 });
	await expect(issues).toBeVisible();
	await expect(issues.locator('[data-badge]')).toBeVisible();
	await page.waitForFunction(() =>
		document.getAnimations().every((animation) => !(animation instanceof CSSTransition))
	);
	const { violations } = await new AxeBuilder({ page }).withTags(WCAG).analyze();
	expect(
		violations.map(
			(violation) => `${violation.id}: ${violation.nodes.map((node) => node.target).join(' | ')}`
		)
	).toEqual([]);
	await page.setViewportSize({ width: 1280, height: 720 });
	await page.unroute(FINDINGS);
});

// Story 3.2 (AC 6, UX-DR29): with nothing connected, Home offers two setup actions; the agent one names
// a cluster in place (a real cluster on the deployment) and then shows its one-liner with the address.
test('the empty Home names a cluster in place and shows its agent one-liner', async () => {
	await page.unroute(POSTURE);
	await page.route(POSTURE, (route) =>
		route.fulfill({ json: { ...answer(false), connections: 0 } })
	);
	await page.goto('/');
	await expect(page.getByRole('link', { name: 'Connect a registry' })).toBeVisible();
	await page.getByRole('button', { name: 'Install a cluster agent' }).click();
	const cluster = `home-e2e-${Date.now()}`;
	await page.getByLabel('Cluster name').fill(cluster);
	await page.getByRole('button', { name: 'Add', exact: true }).click();
	await expect(page.getByText(`Enrolment token for ${cluster}`)).toBeVisible();
	const instance = await page.request.get('/api/v1/instance');
	const { agent_address: address } = (await instance.json()) as { agent_address: string };
	expect(address).toMatch(/^[^\s:]+:\d+$/);
	const command = page.locator('code').filter({ hasText: 'helm install armoury-agent' });
	await expect(command).toContainText(
		new RegExp(
			`--set controlPlane\\.address=${address.replaceAll('.', '\\.')} --set enrollment\\.token=armoury-enroll-v1\\.`
		)
	);
	await expect(page.getByRole('button', { name: 'Copy the install command' })).toBeVisible();
	await page.unroute(POSTURE);
});
