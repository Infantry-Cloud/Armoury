// Stories 2.9 and 2.10 (FR16, UX-DR13, UX-DR22): Home asks for the posture and findings again every 10 s while software
// waits its turn, and not when all is checked; a Needs attention row selects its issue, the sidebar and its rail count
// them, and the stubbed Home passes axe. Both answers are stubs through `page.route`, so the cluster's state does not matter.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import type { components } from '../src/lib/api/schema';
import { closeAdmin, openAdmin, type AdminSession } from './session';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const POSTURE = '**/api/v1/posture';
const FINDINGS = '**/api/v1/findings?*';
const FINDING = '**/api/v1/findings/*';
const CLUSTERS = '/api/v1/clusters';
const TRUST =
	'Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own.';
const WCAG = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

let session: AdminSession;
let page: Page;

test.beforeAll(async ({ browser, baseURL, request }) => {
	session = await openAdmin(browser, baseURL, request);
	page = session.page;
});

test.afterAll(async () => {
	await closeAdmin(session);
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
			counts: {
				groups,
				exploited: 0,
				statuses,
				open: 0,
				reviewed: 0,
				decided: 0,
				needs_attention: 0
			}
		}
	};
}

/** Why the issue `id` has its place (Story 5.1). */
function detail(id: string) {
	const inputs = [{ input: 'severity', source: 'grype_db', words: `Critical, from ${id}` }];
	const order = { group: 'critical', position: 1, group_size: 2, inputs, words: `Order of ${id}.` };
	return { issue: {}, order, decisions: [] };
}

/** Serves `answer(active)` for every posture call, `findings` for every findings call and an order for every issue; counts the first two. */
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
	await page.unroute(FINDING);
	await page.route(FINDING, (route) =>
		route.fulfill({ json: detail(route.request().url().split('/').at(-1) ?? '') })
	);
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
		mixed: 0,
		own_decisions: 0,
		needs_attention: true,
		fix: { state: 'not-fixed', versions: [] }
	});
	const groups = { licence: 0, critical: 2, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 };
	const statuses = { untriaged: 2, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 };
	return {
		items: [issue('a', 3), issue('b', 1)],
		page: {
			total: 2,
			counts: {
				groups,
				exploited: 0,
				statuses,
				open: 2,
				reviewed: 0,
				decided: 0,
				needs_attention: 2
			}
		}
	};
}

test('a Needs attention row selects its finding: the detail and the URL follow, and the badge counts them', async () => {
	await stub(false, needsAttention());
	await page.goto('/');
	const rows = page.locator('[data-issue-row]');
	await expect(rows).toHaveCount(2);
	await expect(rows.first()).toHaveAttribute('aria-current', 'true');
	await expect(page.locator('[data-issue-overview] h2')).toHaveText('pkg-a 1.0.0');
	await expect(page.locator('[data-order]')).toHaveText('Order of a.');
	await rows.nth(1).click();
	await expect(page).toHaveURL(/\/\?issue=b$/);
	await expect(rows.nth(1)).toHaveAttribute('aria-current', 'true');
	await expect(page.locator('[data-issue-overview] h2')).toHaveText('pkg-b 1.0.0');
	await expect(page.locator('[data-order]')).toHaveText('Order of b.');
	await expect(page.locator('[data-severity-source]')).toHaveText('Critical, from b · Grype DB');
	const issues = page.getByRole('link', { name: 'Findings, 2 need attention' });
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

// Story 3.2 (AC 6, UX-DR28, UX-DR29): with nothing connected, Home offers two setup actions; the agent one shows
// the trust text and the rules, names a cluster in place (a real one on the deployment) and then shows its one-liner.
test('the empty Home names a cluster in place and shows its agent one-liner', async () => {
	const CREATE = `**${CLUSTERS}`;
	await page.unroute(POSTURE);
	await page.route(POSTURE, (route) =>
		route.fulfill({ json: { ...answer(false), connections: 0 } })
	);
	// NOTE: a cluster row is never deleted, so each run adds one with its own name.
	const cluster = `home-e2e-${Date.now()}`;
	// A failed assertion must not leave a live token in the deployment.
	try {
		await page.goto('/');
		await expect(page.getByRole('link', { name: 'Connect a registry' })).toBeVisible();
		await page.getByRole('button', { name: 'Install a cluster agent' }).click();
		// The click removed the focused button, so the focus is in the field that replaced it.
		const name = page.getByLabel('Cluster name');
		await expect(name).toBeFocused();
		// The trust text and the rules show before any token exists.
		await expect(page.getByText(TRUST)).toBeVisible();
		await expect(page.getByText('list, watch on pods in every namespace')).toBeVisible();
		await expect(page.locator('code')).toHaveCount(0);

		// A refused create says why in the form, and the form keeps the name.
		await page.route(CREATE, (route) =>
			route.request().method() === 'POST'
				? route.fulfill({
						status: 409,
						json: { error: { code: 'name_in_use', message: 'Another cluster has this name.' } }
					})
				: route.fallback()
		);
		await name.fill(cluster);
		const add = page.getByRole('button', { name: 'Add', exact: true });
		await add.click();
		await expect(
			page.getByRole('alert').filter({ hasText: 'Another cluster has this name.' })
		).toBeVisible();
		await expect(name).toHaveValue(cluster);
		await expect(page.getByText(`Enrolment token for ${cluster}`)).toHaveCount(0);
		await page.unroute(CREATE);

		await add.click();
		const title = page.getByText(`Enrolment token for ${cluster}`);
		await expect(title).toBeVisible();
		// The submit removed the form, so the focus is on the token block.
		await expect(title).toBeFocused();
		await expect(page.getByRole('alert')).toHaveCount(0);
		const instance = await page.request.get('/api/v1/instance');
		const { agent_address: address } = (await instance.json()) as components['schemas']['Instance'];
		expect(address).toMatch(/^[^\s:]+:\d+$/);
		const command = page.locator('code').filter({ hasText: 'helm install armoury-agent' });
		await expect(command).toContainText(
			new RegExp(
				`--set controlPlane\\.address=${address.replaceAll('.', '\\.')} --set enrollment\\.token=armoury-enroll-v1\\.`
			)
		);
		await expect(page.getByRole('button', { name: 'Copy the install command' })).toBeVisible();
		// The token block adds no second copy of the trust text.
		await expect(page.getByText(TRUST)).toHaveCount(1);
		await expect(page.getByText(TRUST)).toBeVisible();
	} finally {
		// A revocation withdraws the unused token of the run. It only warns, so it never hides the first failure.
		try {
			const listed = await page.request.get(CLUSTERS, { headers: session.headers });
			const list = listed.ok()
				? ((await listed.json()) as components['schemas']['ClusterList'])
				: { items: [] };
			const id = list.items.find((item) => item.name === cluster)?.id;
			if (id !== undefined) {
				const revoked = await page.request.post(`${CLUSTERS}/${id}/revocations`, {
					headers: session.headers
				});
				if (!revoked.ok())
					console.warn(`cleanup: revoking ${cluster} answered ${revoked.status()}`);
			}
		} finally {
			await page.unroute(CREATE);
			await page.unroute(POSTURE);
		}
	}
});
