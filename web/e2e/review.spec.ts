// Story 5.4 (UX-DR6, UX-DR16, UX-DR22, UX-DR39, UX-DR41): the review panel in a browser. Save and next records once, changes the chip in place and walks the
// filter over the page end; a failed save and another person's decision keep every value; a move waits for a save; Review opens it; axe passes. Every answer is a stub. The scope of a decision is in review-scope.spec.ts.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page, type Route } from '@playwright/test';
import { decide, fail, reset, serve, server } from './review-server';
import { closeAdmin, openAdmin, type AdminSession } from './session';
import { CLAIM } from '../src/lib/issues/vendor-claim-fixture';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const WCAG = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];
const PREFERENCES = '/api/v1/me/preferences';

let session: AdminSession;
let page: Page;
let before: object;
let username: string;

test.beforeAll(async ({ browser, baseURL, request }) => {
	session = await openAdmin(browser, baseURL, request);
	page = session.page;
	const { headers } = session;
	before = await (await page.request.get(PREFERENCES, { headers })).json();
	({ username } = await (await page.request.get('/api/v1/me', { headers })).json());
	await page.request.put(PREFERENCES, { headers, data: { ...before, single_key_shortcuts: true } });
	await serve(page, username);
});

test.beforeEach(reset);

test.afterAll(async () => {
	if (before) await page.request.put(PREFERENCES, { headers: session.headers, data: before });
	await closeAdmin(session);
});

/** Opens `path` once the preferences are here: single keys do nothing before that. */
async function open(path: string) {
	await page.goto(path, { waitUntil: 'commit' });
	const preferences = await page.waitForResponse((response) =>
		response.url().endsWith(PREFERENCES)
	);
	await preferences.finished();
}
const rows = () => page.locator('[data-issue-row]');
const row = (name: string) =>
	rows().filter({ has: page.getByText(`${name} 1.0.0`, { exact: true }) });
const chip = (name: string) => row(name).locator('[data-status-chip]');
const title = () => page.locator('[data-issue-overview] h2');
const position = () => page.locator('[data-position]');
const panel = () => page.locator('[data-review-panel]');
const option = (name: string | RegExp) => panel().getByRole('radio', { name });
const why = () => panel().getByRole('textbox', { name: /^Why\?/ });
const saveNext = () => panel().getByRole('button', { name: /^Save and next/ });
const alert = () => panel().getByRole('alert');
const scope = (name: string) => panel().getByRole('button', { name, exact: true });
const software = () => panel().getByRole('combobox', { name: 'Software' });
const status = () => page.locator('[data-review-status]');
const palette = async (action: string) => {
	await page.keyboard.press('ControlOrMeta+k');
	await page.getByRole('dialog').getByRole('combobox').fill(action);
	await page.getByRole('option', { name: action, exact: true }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
};

test('Save and next from "Why?" records once, changes the chip in place and goes to the next finding, whose title has the focus', async () => {
	await open('/findings');
	await expect(title()).toHaveText('pkg-1 1.0.0');
	await expect(saveNext()).toBeDisabled();
	await page.keyboard.press('ControlOrMeta+Enter');
	await option(/^Yes/).check();
	// The first answer names the issue, so that no poll puts another one under it.
	await expect(page).toHaveURL(/\/findings\?issue=i1$/);
	await expect(saveNext()).toBeDisabled();
	for (const [label, status] of [
		['No, not impacted', 'Not impacted'],
		['Fix it', 'Fix planned'],
		['Reduce the risk', 'Mitigated'],
		['Accept the risk', 'Risk accepted']
	])
		await expect(
			panel().locator('label').filter({ hasText: label }).locator('[data-status-chip]')
		).toHaveText(status);
	await page.keyboard.press('ControlOrMeta+Enter');
	await option(/^Reduce the risk/).check();
	await expect(saveNext()).toBeEnabled();
	await page.keyboard.press('ControlOrMeta+Enter');
	await expect(panel().locator('[data-why-missing]')).toBeVisible();
	await expect(why()).toBeFocused();
	expect(server.sent).toEqual([]);

	await page.keyboard.type(' Firewall rule 12.');
	await page.keyboard.press('ControlOrMeta+Enter');
	await expect(title()).toHaveText('pkg-2 1.0.0');
	await expect(title()).toBeFocused();
	await expect(page).toHaveURL(/\/findings\?issue=i2$/);
	expect(server.sent).toEqual([
		[
			'i1',
			{
				status: 'mitigated',
				justification: ' Firewall rule 12.',
				scope: 'all_places',
				supersedes: null
			}
		]
	]);
	await expect(chip('pkg-1')).toHaveText('Mitigated');
	// The counts are the server's at once; the rows and the position stay as the page began.
	await expect(page.locator('[data-scope]')).toHaveText('26 findings · Not reviewed yet');
	await expect(page.getByRole('link', { name: 'Findings, 2 need attention' })).toBeVisible();
	await expect(page.locator('[data-issue-group="high"] [data-more]')).toHaveText('2 more High');
	await expect(position()).toContainText('2 of 27');
	await expect(rows()).toHaveCount(25);
	await expect(why()).toHaveValue('');
	await page.keyboard.press('k');
	await expect(title()).toHaveText('pkg-1 1.0.0');
	await expect(page.locator('[data-review-status]')).toContainText('Firewall rule 12.');
	await expect(page.locator('[data-checked]')).toHaveText('Checked 38 min ago');
	await page.keyboard.press('j');

	await option(/^Yes/).check();
	await option(/^Fix it/).check();
	await saveNext().click();
	await expect(title()).toHaveText('pkg-3 1.0.0');
	expect(server.sent.at(-1)).toEqual([
		'i2',
		{ status: 'fix_planned', scope: 'all_places', supersedes: null }
	]);
	await option(/^No, not impacted/).check();
	await panel().getByRole('button', { name: 'Decide later' }).click();
	await expect(title()).toHaveText('pkg-4 1.0.0');
	await expect(title()).toBeFocused();
	await expect(chip('pkg-3')).toHaveText('Not reviewed yet');
	expect(server.sent).toHaveLength(2);
});

test('after the last row the page is read again: the next finding not shown before, and at the end the panel stays', async () => {
	await open('/findings?issue=i24');
	for (const name of ['pkg-24', 'pkg-25', 'pkg-26']) {
		await expect(title()).toHaveText(`${name} 1.0.0`);
		await option(/^Yes/).check();
		await option(/^Fix it/).check();
		await page.keyboard.press('ControlOrMeta+Enter');
	}
	await expect(title()).toHaveText('pkg-27 1.0.0');
	await expect(title()).toBeFocused();
	await expect(row('pkg-24')).toHaveCount(0);
	await expect(page.locator('[data-issue-row][aria-current="true"]')).toHaveCount(1);
	await option(/^Yes/).check();
	await option(/^Fix it/).check();
	await saveNext().click();
	await expect(chip('pkg-27')).toHaveText('Fix planned');
	await expect(option(/^Yes/)).not.toBeChecked();
	await expect(title()).toHaveText('pkg-27 1.0.0');
	await expect(title()).toBeFocused();
	// A second ⌘↵ does not record the same again.
	await page.keyboard.press('ControlOrMeta+Enter');
	await page.waitForTimeout(300);
	expect(server.sent.map(([id]) => id)).toEqual(['i24', 'i25', 'i26', 'i27']);
});

test('Next in the pager and Decide later on the last row miss no finding', async () => {
	const pager = page.locator('[data-pager]');
	const next = page.getByRole('button', { name: 'Next', exact: true });
	await open('/findings');
	await option(/^Yes/).check();
	await option(/^Fix it/).check();
	await saveNext().click();
	await expect(page.locator('[data-scope]')).toHaveText('26 findings · Not reviewed yet');
	await expect(pager).toContainText('1–25 of 27 · page 1 of 2');
	await next.click();
	await expect(title()).toHaveText('pkg-26 1.0.0');
	await expect(pager).toContainText('1–25 of 26 · page 1 of 2');
	await expect(row('pkg-1')).toHaveCount(0);
	// An answer that is not saved: no row leaves, so the walk goes to the next page.
	await option(/^Yes/).check();
	await panel().getByRole('button', { name: 'Decide later' }).click();
	await expect(title()).toHaveText('pkg-27 1.0.0');
	await expect(pager).toContainText('26–26 of 26 · page 2 of 2');
	await option(/^Yes/).check();
	await option(/^Fix it/).check();
	await saveNext().click();
	await expect(chip('pkg-27')).toHaveText('Fix planned');
	await expect(pager).toContainText('26–26 of 26 · page 2 of 2');
	expect(server.sent.map(([id]) => id)).toEqual(['i1', 'i27']);
});

test('after a finding that is not on the page, the walk starts at the first one of the filter', async () => {
	await open('/findings?issue=i27');
	await expect(title()).toHaveText('pkg-27 1.0.0');
	await option(/^Yes/).check();
	await option(/^Fix it/).check();
	await saveNext().click();
	await expect(title()).toHaveText('pkg-1 1.0.0');
	expect(server.sent.map(([id]) => id)).toEqual(['i27']);
});

test('what the reader does while the next findings load stays: no other row is selected over it', async () => {
	let release = () => {};
	const late = async (route: Route) => {
		await new Promise<void>((resolve) => (release = resolve));
		await route.fallback().catch(() => {});
	};
	await open('/findings?issue=i25');
	await option(/^Yes/).check();
	await page.route('**/api/v1/findings?*status=*', late);
	try {
		await panel().getByRole('button', { name: 'Decide later' }).click();
		await row('pkg-9').click();
		await expect(title()).toHaveText('pkg-9 1.0.0');
		await option(/^No, not impacted/).check();
		release();
		await page.waitForTimeout(500);
		await expect(title()).toHaveText('pkg-9 1.0.0');
		await expect(option(/^No, not impacted/)).toBeChecked();
	} finally {
		release();
		await page.unroute('**/api/v1/findings?*status=*', late);
	}
});

test('Review all N walks what needs attention; the last one leaves the empty sentence above the reviewed rows', async () => {
	await open('/');
	await page.getByRole('link', { name: 'Review all 3' }).click();
	await expect(page).toHaveURL(/\/findings\?review=needs-attention$/);
	for (const name of ['pkg-1', 'pkg-2', 'pkg-3']) {
		await expect(title()).toHaveText(`${name} 1.0.0`);
		await option(/^Yes/).check();
		await option(/^Fix it/).check();
		await page.keyboard.press('ControlOrMeta+Enter');
	}
	await expect(page.locator('[data-empty]')).toContainText('No findings need attention.');
	await expect(rows()).toHaveCount(3);
	await expect(title()).toHaveText('pkg-3 1.0.0');
	await expect(position()).toContainText('3 of 3');
	expect(server.sent).toHaveLength(3);
});

test('a failed save names the problem, keeps every value and does not advance; Try again saves', async () => {
	await open('/findings?issue=i4');
	await page.route('**/api/v1/readyz', (route) =>
		route.fulfill({
			status: 503,
			json: { error: { code: 'database_unavailable', message: 'No.' } }
		})
	);
	try {
		await option(/^No, not impacted/).check();
		await why().fill('Not in our build.');
		server.refuse = fail(401, 'unauthenticated');
		await saveNext().click();
		await expect(alert()).toContainText(
			'Your decision wasn’t saved: Armoury can’t reach its database.'
		);
		await expect(title()).toHaveText('pkg-4 1.0.0');
		await expect(option(/^No, not impacted/)).toBeChecked();
		await expect(why()).toHaveValue('Not in our build.');
		await expect(chip('pkg-4')).toHaveText('Not reviewed yet');
		server.refuse = undefined;
		await alert().getByRole('button', { name: 'Try again' }).click();
		await expect(title()).toHaveText('pkg-5 1.0.0');
		await expect(chip('pkg-4')).toHaveText('Not impacted');
		await expect(alert()).toHaveCount(0);
		expect(server.sent.map(([, body]) => body)).toEqual([server.sent[0][1], server.sent[0][1]]);
	} finally {
		await page.unroute('**/api/v1/readyz');
	}
});

test('an outage while the first finding is answered keeps the page and the values, also when the session cannot be read', async () => {
	await open('/findings');
	await expect(title()).toHaveText('pkg-1 1.0.0');
	const down = (route: Route) => void fail(401, 'unauthenticated')(route);
	const notReady = (route: Route) => void fail(503, 'database_unavailable')(route);
	await page.route('**/api/v1/me', down);
	await page.route('**/api/v1/readyz', notReady);
	server.refuse = fail(401, 'unauthenticated');
	try {
		await option(/^No, not impacted/).check();
		await expect(page).toHaveURL(/\/findings\?issue=i1$/);
		await why().fill('Not in our build.');
		await saveNext().click();
		await expect(alert()).toContainText('Armoury can’t reach its database.');
		await expect(why()).toHaveValue('Not in our build.');
		await expect(option(/^No, not impacted/)).toBeChecked();
	} finally {
		await page.unroute('**/api/v1/me', down);
		await page.unroute('**/api/v1/readyz', notReady);
	}
});

test('someone decided first: the panel shows their decision and keeps the values, and the next save supersedes it', async () => {
	// With every status, a list read again still has the decided issue.
	await open('/findings?review=all&issue=i4');
	await option(/^Yes/).check();
	await option(/^Accept the risk/).check();
	await why().fill('Known.');
	const theirs = decide('i4', {
		status: 'not_affected',
		justification: 'Unused.',
		author: 'Marta'
	});
	// Their decision comes under the half-filled form; the save still names what the reader saw.
	await page.evaluate(() => window.dispatchEvent(new Event('visibilitychange')));
	await expect(chip('pkg-4')).toHaveText('Not impacted');
	await saveNext().click();
	await expect(alert()).toHaveText('Changed by Marta 5 min ago. Review again.');
	await expect(alert().getByRole('button')).toHaveCount(0);
	await expect(page.locator('[data-review-status]')).toContainText('Not impacted');
	await expect(page.locator('[data-review-status]')).toContainText('Marta');
	await expect(chip('pkg-4')).toHaveText('Not impacted');
	await expect(option(/^Accept the risk/)).toBeChecked();
	await expect(why()).toHaveValue('Known.');
	await saveNext().click();
	await expect(title()).toHaveText('pkg-5 1.0.0');
	await expect(chip('pkg-4')).toHaveText('Risk accepted');
	expect(server.sent.map(([, body]) => body.supersedes)).toEqual([null, theirs.id]);
});

test('a move during a save happens after it, and not at all when the save fails', async () => {
	const answer = async () => {
		await option(/^Yes/).check();
		await option(/^Fix it/).check();
	};
	let release = () => {};
	/** Holds the next POST until `release`. */
	const wait = (then?: (route: Route) => Promise<boolean>) => {
		const held = new Promise<void>((resolve) => (release = resolve));
		server.refuse = async (route) => {
			await held;
			return (await then?.(route)) ?? false;
		};
	};
	await open('/findings?issue=i4');
	await answer();
	wait();
	await saveNext().click();
	await row('pkg-9').click();
	await page.waitForTimeout(200);
	await expect(title()).toHaveText('pkg-4 1.0.0');
	release();
	await expect(title()).toHaveText('pkg-9 1.0.0');
	await expect(page).toHaveURL(/issue=i9$/);
	await expect(row('pkg-9')).toBeFocused();
	await expect(chip('pkg-4')).toHaveText('Fix planned');

	await answer();
	wait();
	await page.keyboard.press('ControlOrMeta+Enter');
	await page.getByRole('link', { name: 'Home', exact: true }).click();
	await page.waitForTimeout(200);
	await expect(title()).toHaveText('pkg-9 1.0.0');
	release();
	await expect(page.locator('[data-needs-attention]')).toBeVisible();
	expect(server.decisions.get('i9')?.status).toBe('fix_planned');

	await open('/reports');
	await page
		.getByRole('navigation', { name: 'Main' })
		.getByRole('link', { name: /^Findings/ })
		.click();
	await expect(title()).toHaveText('pkg-1 1.0.0');
	await answer();
	wait();
	await saveNext().click();
	await expect(panel().getByRole('button', { name: /^Saving…/ })).toBeVisible();
	// The answers that were sent stay as they are.
	await panel().locator('label').filter({ hasText: 'Accept the risk' }).click();
	await expect(option(/^Fix it/)).toBeChecked();
	await page.evaluate(() => history.back());
	await page.waitForTimeout(200);
	await expect(title()).toHaveText('pkg-1 1.0.0');
	release();
	await expect(page).toHaveURL(/\/reports\/audit-trail$/);

	await open('/findings?issue=i5');
	await answer();
	wait(fail(404, 'not_found'));
	await saveNext().click();
	await row('pkg-10').click();
	await page.getByRole('combobox', { name: 'Review status' }).selectOption('all');
	release();
	await expect(alert()).toContainText('this finding is no longer open.');
	await page.waitForTimeout(300);
	await expect(title()).toHaveText('pkg-5 1.0.0');
	await expect(page).toHaveURL(/\/findings\?issue=i5$/);
	await expect(page.getByRole('combobox', { name: 'Review status' })).toHaveValue('not-reviewed');
	expect(server.sent).toHaveLength(4);
});

test('Review on Home and in ⌘K opens the finding with the Needs attention filter; in Findings ⌘K focuses the first question; See the map asks Exposure', async () => {
	await open('/?issue=i2');
	await page.locator('[data-issue-overview]').getByRole('link', { name: 'Review' }).click();
	await expect(page).toHaveURL(/\/findings\?review=needs-attention&issue=i2$/);
	await expect(title()).toHaveText('pkg-2 1.0.0');
	await open('/?issue=i3');
	await expect(title()).toHaveText('pkg-3 1.0.0');
	await palette('Review');
	await expect(page).toHaveURL(/\/findings\?review=needs-attention&issue=i3$/);
	await expect(panel()).toBeVisible();
	await palette('Review');
	await expect(option(/^No, not impacted/)).toBeFocused();
	// A radio button is no text field, so the single keys work on it.
	await page.keyboard.press('k');
	await expect(title()).toHaveText('pkg-2 1.0.0');
	await page.keyboard.press('j');
	await expect(title()).toHaveText('pkg-3 1.0.0');
	// Stacked, the action opens the detail that Back had closed.
	await page.setViewportSize({ width: 900, height: 800 });
	await page.getByRole('button', { name: 'Back' }).click();
	await expect(panel()).toBeHidden();
	await palette('Review');
	await expect(option(/^No, not impacted/)).toBeFocused();
	await page.setViewportSize({ width: 1280, height: 800 });
	await page.getByRole('link', { name: 'See the map' }).click();
	await expect(page).toHaveURL(/\/exposure\?q=pkg-3@1\.0\.0$/);
});

test('what vendors say shows beside the questions; the status and the filter stay until a person decides (Story 5.7)', async () => {
	server.claims.set('i4', [
		CLAIM,
		{ ...CLAIM, vendor: 'Beta', status: 'affected', rule: 'purl_with_version', places: 14 }
	]);
	await open('/findings?issue=i4');
	const block = page.getByRole('region', { name: 'What vendors say (VEX)' });
	const claims = block.locator('[data-vendor-claim]');
	await expect(claims).toHaveCount(2);
	await expect(claims.first()).toContainText('Not impacted — per ACME VEX, 12 Nov 2026');
	await expect(claims.first()).toContainText('For 3 of 14 places');
	await expect(claims.first()).toContainText('Matched by image digest');
	await expect(claims.nth(1)).toContainText('Impacted — per Beta VEX');
	await expect(block.locator('[data-status-chip]')).toHaveCount(0);
	await expect(block).toContainText('Only a person’s decision does.');
	await expect(chip('pkg-4')).toHaveText('Not reviewed yet');
	await expect(page.locator('[data-review-status]')).toHaveText(/^\s*Not reviewed yet\s*$/);
	await expect(page.locator('[data-scope]')).toHaveText('27 findings · Not reviewed yet');

	// A person's own decision is what sets the status, and the claims stay.
	await option(/^Yes/).check();
	await option(/^Fix it/).check();
	await saveNext().click();
	await expect(title()).toHaveText('pkg-5 1.0.0');
	await expect(page.locator('[data-vendor-claims]')).toHaveCount(0);
	await expect(chip('pkg-4')).toHaveText('Fix planned');
	await page.keyboard.press('k');
	await expect(claims).toHaveCount(2);
});

test('the open panel with its messages passes axe and reflows with no horizontal scroll', async () => {
	for (const width of [1440, 1100, 900, 320]) {
		await page.setViewportSize({ width, height: 800 });
		server.claims.set('i4', [CLAIM]);
		decide('i4', { status: 'mitigated', justification: 'x', author: 'Marta' }, 's1');
		await open('/findings?issue=i4');
		await expect(page.locator('[data-vendor-claim]')).toBeVisible();
		await expect(status().locator('[data-own-decisions] li')).toHaveCount(1);
		await option(/^Yes/).check();
		await option(/^Reduce the risk/).check();
		await why().fill('x');
		server.refuse = fail(404, 'not_found');
		await saveNext().click();
		await expect(alert()).toBeVisible();
		await why().fill('');
		await scope('Only this software').click();
		await expect(software().locator('option')).toHaveCount(15);
		await saveNext().click();
		await expect(panel().locator('[data-why-missing]')).toBeVisible();
		await expect(panel().locator('[data-software-missing]')).toBeVisible();
		await page.waitForFunction(() =>
			document.getAnimations().every((animation) => !(animation instanceof CSSTransition))
		);
		const { violations } = await new AxeBuilder({ page }).withTags(WCAG).analyze();
		expect(
			violations.map(
				(violation) => `${violation.id}: ${violation.nodes.map((node) => node.target).join(' | ')}`
			),
			`at ${width}px`
		).toEqual([]);
		const overflow = await page.evaluate(
			() => document.documentElement.scrollWidth - document.documentElement.clientWidth
		);
		expect(overflow, `at ${width}px: horizontal scroll`).toBeLessThanOrEqual(0);
	}
	await page.setViewportSize({ width: 1280, height: 800 });
});
