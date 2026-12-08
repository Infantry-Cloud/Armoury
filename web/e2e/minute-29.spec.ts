// Story 2.12 (NFR1): the timed customer steps of `mise run perf:minute-29`, until Home and Software visibly check.
// Each step's end (epoch ms) goes to ARMOURY_MINUTE29_TIMINGS; Epic 3 adds the agent install as one more STEPS entry.
import { writeFileSync } from 'node:fs';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { bootstrapAdmin } from './cluster';

/** `done` only when every step finished, so a run that records nothing never passes. */
type Run = { steps: { name: string; end: number }[]; failed?: string; done?: boolean };
type Step = (page: Page, request: APIRequestContext) => Promise<void>;

/** The seeded registry of `perf/minute-29/seed-registry.yaml`, as its Service in the namespace. */
const REGISTRY = 'http://seed-registry:5000';
const TIMINGS = process.env.ARMOURY_MINUTE29_TIMINGS ?? '';
/** The end of the 30 minutes from the start of `okteto deploy`, in epoch ms. */
const DEADLINE = Number(process.env.ARMOURY_MINUTE29_DEADLINE);
/** How long one look at a page waits before the customer reloads it. */
const LOOK = 10_000;

const left = (): number => Math.max(DEADLINE - Date.now(), 1);

/** Opens `path` again until `visible` holds or the deadline passes; Home polls only while software waits. */
async function until(page: Page, path: string, visible: (timeout: number) => Promise<void>) {
	for (;;) {
		try {
			await page.goto(path);
			await visible(Math.min(LOOK, left()));
			return;
		} catch (error) {
			if (Date.now() >= DEADLINE) throw error;
			// A refused navigation fails at once; the pause keeps the retry from spinning.
			await page.waitForTimeout(Math.min(1_000, left()));
		}
	}
}

const ready: Step = async (_page, request) => {
	// The port-forward may refuse while the Service has no ready Pod.
	const status = async () => {
		try {
			return (await request.get('/api/v1/readyz')).status();
		} catch {
			return 0;
		}
	};
	await expect.poll(status, { timeout: left(), intervals: [1_000] }).toBe(200);
};

// Only the documented values: the bootstrap credential from the chart Secret; any other field or page fails.
const signIn: Step = async (page) => {
	const admin = bootstrapAdmin();
	await page.goto('/');
	await expect(page).toHaveURL(/\/sign-in$/);
	await expect(page.getByRole('alert')).toHaveCount(0);
	await expect(page.locator('main input')).toHaveCount(2);
	await page.getByLabel('Username').fill(admin.username);
	await page.getByLabel('Password').fill(admin.password);
	await page.getByRole('button', { name: 'Sign in' }).click();
	await expect(page).toHaveURL(/\/$/);
};

// The registry URL and Sign-in "anonymous"; the kind and the catalogue mode are the defaults.
const connect: Step = async (page) => {
	await page.getByRole('link', { name: 'Connect a registry' }).click();
	await expect(page).toHaveURL(/\/settings\/connections$/);
	await page.getByRole('button', { name: 'Add a connection' }).click();
	const form = page.locator('form').filter({ has: page.getByLabel('Registry URL') });
	await form.getByLabel('Registry URL').fill(REGISTRY);
	await form.getByLabel('Sign-in').selectOption('anonymous');
	await expect(form.getByLabel('Connection type')).toHaveValue('registry');
	await expect(form.getByLabel('How to find repositories')).toHaveValue('catalog');
	await expect(form.locator('input, textarea')).toHaveCount(1);
	// Connection type, Sign-in and How to find repositories: a new select fails the run.
	await expect(form.locator('select')).toHaveCount(3);
	await form.getByRole('button', { name: 'Save' }).click();
	await expect(form).toHaveCount(0, { timeout: 60_000 });
	await expect(page.getByRole('listitem').filter({ hasText: 'seed-registry:5000' })).toBeVisible();
};

// The Checking band with "X of Y checked (Z%)" and the Checked gauge.
const home: Step = (page) =>
	until(page, '/', async (timeout) => {
		const progress = page.locator('[data-checking-band]').getByRole('status');
		await expect(progress).toHaveText(/^[\d,]+ of [\d,]+ checked \(\d+%\)$/, { timeout });
		await expect(page.locator('[data-checked-gauge]')).toBeVisible({ timeout });
		console.log(`minute-29: Home shows "${await progress.textContent()}"`);
	});

const software: Step = (page) =>
	until(page, '/software', async (timeout) => {
		const gap = page
			.locator('[data-gap-row]')
			.filter({ hasText: 'Not checked yet' })
			.filter({ hasText: 'seed-registry:5000' });
		await expect(gap.first()).toBeVisible({ timeout });
		console.log(
			`minute-29: Software shows "${(await gap.first().innerText()).replace(/\s+/g, ' ')}"`
		);
	});

/** In order; each one is timed from the end of the one before. */
const STEPS: [string, Step][] = [
	['ready', ready],
	['sign-in', signIn],
	['connect', connect],
	['home', home],
	['software', software]
];

test('install to a visibly checking Home and Software within the deadline', async ({
	page,
	request
}) => {
	if (!TIMINGS || !Number.isFinite(DEADLINE)) {
		throw new Error('run this spec through mise run perf:minute-29');
	}
	test.setTimeout(left() + 120_000);
	const run: Run = { steps: [] };
	const save = () => writeFileSync(TIMINGS, JSON.stringify(run));
	for (const [name, step] of STEPS) {
		try {
			await step(page, request);
		} catch (error) {
			run.failed = name;
			save();
			throw error;
		}
		run.steps.push({ name, end: Date.now() });
		save();
	}
	run.done = true;
	save();
});
