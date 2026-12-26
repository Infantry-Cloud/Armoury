// Story 5.8 (UX-DR16, UX-DR38, UX-DR41): where a decision applies, in a browser. All places or one piece of software, pre-filled from its link; the Mixed chip;
// a missing choice; a failed save and another person's decision keep the scope. Every answer is a stub; axe and reflow of the panel are in review.spec.ts.
import { expect, test, type Page, type Route } from '@playwright/test';
import { decide, fail, reset, serve, server, SOFTWARE } from './review-server';
import { closeAdmin, openAdmin, type AdminSession } from './session';

test.describe.configure({ mode: 'serial' });

let session: AdminSession;
let page: Page;

test.beforeAll(async ({ browser, baseURL, request }) => {
	session = await openAdmin(browser, baseURL, request);
	page = session.page;
	await serve(page, 'ana');
});
test.beforeEach(reset);
test.afterAll(() => closeAdmin(session));

const row = (name: string) =>
	page
		.locator('[data-issue-row]')
		.filter({ has: page.getByText(`${name} 1.0.0`, { exact: true }) });
const chip = (name: string) => row(name).locator('[data-status-chip]');
const title = () => page.locator('[data-issue-overview] h2');
const status = () => page.locator('[data-review-status]');
const panel = () => page.locator('[data-review-panel]');
const scope = (name: string) => panel().getByRole('button', { name, exact: true });
const software = () => panel().getByRole('combobox', { name: 'Software' });
const appliesNow = () => panel().locator('[data-applies-now]');
const option = (name: RegExp) => panel().getByRole('radio', { name });
const why = () => panel().getByRole('textbox', { name: /^Why\?/ });
const saveNext = () => panel().getByRole('button', { name: /^Save and next/ });
const alert = () => panel().getByRole('alert');

test('Only this software from a link: the default stays All places, the software is chosen, and the chip reads Mixed', async () => {
	decide('i4', { status: 'fix_planned', author: 'Marta' });
	await page.goto('/findings?review=all&issue=i4&software=s1');
	await expect(scope('All 14 places')).toHaveAttribute('aria-pressed', 'true');
	await expect(panel().locator('[data-changes]')).toHaveText(
		'Changes 14 places now, and covers software found later.'
	);
	await expect(appliesNow()).toContainText('All places — Marta, ');
	await expect(software()).toHaveCount(0);
	await scope('Only this software').click();
	await expect(software()).toHaveValue('s1');
	await expect(software().locator('option:checked')).toHaveText('payments-api 3.4.1');
	await expect(panel().locator('[data-changes]')).toHaveText(
		'Changes 1 place now, this version only. The other 13 places keep their status.'
	);
	// It has no decision of its own, so the one for all places applies there.
	await expect(appliesNow()).toContainText('All places — Marta, ');
	await option(/^No, not impacted/).check();
	await why().fill('Not in this build.');
	await page.keyboard.press('ControlOrMeta+Enter');
	await expect(title()).toHaveText('pkg-5 1.0.0');
	// Moving to another finding drops the software.
	await expect(page).toHaveURL(/\/findings\?review=all&issue=i5$/);
	expect(server.sent).toEqual([
		[
			'i4',
			{
				status: 'not_affected',
				justification: 'Not in this build.',
				scope: 'artifact',
				artifact_id: 's1',
				supersedes: null
			}
		]
	]);
	await expect(chip('pkg-4')).toContainText('Mixed · 1 of 14');
	await expect(row('pkg-4')).toHaveAccessibleName(/Mixed: 1 of 14 places has a different status$/);
	await scope('Only this software').click();
	await expect(software()).toHaveValue('');

	// A later All places decision leaves the software its own.
	await row('pkg-4').click();
	await expect(title()).toHaveText('pkg-4 1.0.0');
	await expect(status()).toContainText('payments-api 3.4.1');
	await expect(status()).toContainText('Not in this build.');
	await expect(panel().locator('[data-changes]')).toHaveText(
		'Changes 13 places now, and covers software found later. 1 place keeps its own status.'
	);
	await option(/^Yes/).check();
	await option(/^Accept the risk/).check();
	await why().fill('Known.');
	await saveNext().click();
	await expect(title()).toHaveText('pkg-5 1.0.0');
	await row('pkg-4').click();
	await expect(chip('pkg-4')).toContainText('Mixed · 1 of 14');
	await expect(status()).toContainText('Risk accepted');
	await expect(status().locator('[data-own-decisions]')).toContainText('Not impacted');
	await scope('Only this software').click();
	await software().selectOption('s1');
	await expect(appliesNow()).toContainText('It differs from the status for all places.');
});

test('without a choice the software is asked for; a finding waits until each place has a status', async () => {
	for (const { artifact_id } of SOFTWARE.slice(1))
		decide('i1', { status: 'mitigated', justification: 'x', author: 'Marta' }, artifact_id);
	await page.goto('/findings?review=needs-attention');
	await expect(chip('pkg-1')).toContainText('Mixed · 13 of 14');
	await expect(status().locator('[data-own-decisions] li')).toHaveCount(5);
	await expect(status()).toContainText('8 more places have their own status.');
	await scope('Only this software').click();
	await option(/^Yes/).check();
	await option(/^Fix it/).check();
	await page.keyboard.press('ControlOrMeta+Enter');
	await expect(panel().locator('[data-software-missing]')).toHaveText('Choose the software.');
	await expect(software()).toBeFocused();
	expect(server.sent).toEqual([]);
	await software().selectOption({ label: 'payments-api 3.4.1' });
	await expect(panel().locator('[data-software-missing]')).toHaveCount(0);
	await saveNext().click();
	await expect(title()).toHaveText('pkg-2 1.0.0');
	await expect(row('pkg-1')).toHaveAccessibleName(/All 14 places have their own status$/);
	await expect(chip('pkg-1')).toContainText('Mixed');
	await expect(page.getByRole('link', { name: 'Findings, 2 need attention' })).toBeVisible();
});

test('a failed save keeps the scope and the software; another decision on that software is told, and the next save supersedes it', async () => {
	await page.goto('/findings?review=all&issue=i4&software=s2');
	await scope('Only this software').click();
	await expect(software()).toHaveValue('s2');
	await software().selectOption('s3');
	await option(/^Yes/).check();
	await option(/^Accept the risk/).check();
	await why().fill('Known.');
	const kept = async () => {
		await expect(scope('Only this software')).toHaveAttribute('aria-pressed', 'true');
		await expect(software()).toHaveValue('s3');
		await expect(option(/^Accept the risk/)).toBeChecked();
		await expect(why()).toHaveValue('Known.');
	};
	server.refuse = fail(422, 'invalid_decision');
	await saveNext().click();
	await expect(alert()).toContainText('Your decision wasn’t saved: No.');
	await kept();
	server.refuse = undefined;
	const theirs = decide('i4', { status: 'mitigated', author: 'Marta' }, 's3');
	// A decision for all places is no change of this one.
	decide('i4', { status: 'fix_planned', author: 'Ana' });
	await alert().getByRole('button', { name: 'Try again' }).click();
	await expect(alert()).toHaveText('Changed by Marta 5 min ago. Review again.');
	await kept();
	await expect(appliesNow()).toContainText('Mitigated');
	await expect(appliesNow()).toContainText('Only this software — Marta, ');
	await expect(chip('pkg-4')).toContainText('Mixed · 1 of 14');
	await saveNext().click();
	await expect(title()).toHaveText('pkg-5 1.0.0');
	expect(server.sent.map(([, body]) => [body.artifact_id, body.supersedes])).toEqual([
		['s3', null],
		['s3', null],
		['s3', theirs.id]
	]);
});

test('places that cannot be read say so with Try again, and the answers stay', async () => {
	const failed = (route: Route) => void fail(500, 'internal')(route);
	await page.route('**/api/v1/findings/*/places', failed);
	await page.goto('/findings?review=all&issue=i4&software=s1');
	await option(/^Yes/).check();
	await option(/^Fix it/).check();
	await scope('Only this software').click();
	// The query tries again by itself first, and nothing can be saved until it ends.
	await expect(saveNext()).toBeDisabled();
	await expect(alert()).toBeVisible({ timeout: 20_000 });
	await page.unroute('**/api/v1/findings/*/places', failed);
	await alert().getByRole('button', { name: 'Try again' }).click();
	await expect(alert()).toHaveCount(0);
	await expect(software()).toHaveValue('s1');
	await saveNext().click();
	await expect(title()).toHaveText('pkg-5 1.0.0');
	expect(server.sent.map(([, body]) => body.artifact_id)).toEqual(['s1']);
});
