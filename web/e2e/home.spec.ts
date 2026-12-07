// Story 2.9 (FR16, UX-DR13): Home asks for the posture again every 10 s while software waits its turn,
// and not when all is checked; the answer is a stub through `page.route`, so the cluster's state does not matter.
import { expect, test, type Page } from '@playwright/test';
import { signInAdmin, signOut, type AdminSession } from './session';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const POSTURE = '**/api/v1/posture';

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

/** Serves `answer(active)` for every posture call and counts the calls. */
async function stub(active: boolean): Promise<() => number> {
	let calls = 0;
	await page.unroute(POSTURE);
	await page.route(POSTURE, (route) => {
		calls += 1;
		return route.fulfill({ json: answer(active) });
	});
	return () => calls;
}

test('while software waits its turn, Home shows the Checking band and asks again within 15 s', async () => {
	const calls = await stub(true);
	await page.goto('/');
	await expect(page.locator('[data-checking-band]')).toContainText(
		'Checking 4 more pieces of software…'
	);
	await expect.poll(calls, { timeout: 15_000 }).toBeGreaterThanOrEqual(2);
});

test('with everything checked, Home asks one time and then waits', async () => {
	const calls = await stub(false);
	await page.goto('/');
	await expect(page.locator('[data-summary]')).toHaveText('All 3 pieces of software checked.');
	expect(calls()).toBe(1);
	// Longer than one 10 s poll.
	await page.waitForTimeout(12_000);
	expect(calls()).toBe(1);
	await expect(page.locator('[data-checking-band]')).toHaveCount(0);
});
