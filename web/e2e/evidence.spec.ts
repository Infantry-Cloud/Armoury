// Story 2.1 (AC 7, AC 10): the bootstrap admin verifies the evidence ledger and reads the storage
// health of a bundled install, where the database volume is the PersistentVolumeClaim of Postgres.
// Story 5.5 (D9, O16, UX-DR27): Reports → Audit trail on the real ledger, then with stubs: the pager, a broken chain, the History of a finding,
// which keeps the answers of its Review, and the way from a finding to its entries in Reports. axe passes.
// Story 5.6 (FR15): the review decisions as a VEX file in each format, on the real data and with stubs, and a download that fails.
// Story 5.7 (FR15): the import of a vendor's document with stubs, a refusal, and one import on the real data that matches nothing.
// NOTE: it signs in once per run; the address limit allows 20 attempts in 15 minutes.
import { readFile } from 'node:fs/promises';
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { AGE_IMAGE, kubectl, pods, statefulSet } from './cluster';
import { ENTRIES, auditTrail, decide, fail, reset, serve, server } from './review-server';
import { signInAdmin, signOut, type AdminSession } from './session';
import { vendorDocuments } from './vendor-server';

test.describe.configure({ mode: 'serial', timeout: 120_000 });

const WCAG = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

let session: AdminSession;
let page: Page;

test.beforeAll(async ({ browser, baseURL, request }) => {
	// NOTE: reading the credential through kubectl can take 10-20 s against a remote cluster.
	test.setTimeout(120_000);
	session = await signInAdmin(browser, baseURL, request);
	page = session.page;
});

test.afterAll(async () => {
	await signOut(session);
});

const VERIFICATION = '/api/v1/evidence/verification';
const HEALTH = '/api/v1/health';
const UNITS: Record<string, number> = { '': 1, Ki: 2 ** 10, Mi: 2 ** 20, Gi: 2 ** 30, Ti: 2 ** 40 };

// A Kubernetes quantity of storage in bytes (a whole number with a binary suffix, or plain bytes).
function bytes(quantity: string): number {
	const match = /^(\d+)(Ki|Mi|Gi|Ti)?$/.exec(quantity);
	if (!match) throw new Error(`not a storage quantity: ${quantity}`);
	return Number(match[1]) * UNITS[match[2] ?? ''];
}

// The requested and the provisioned size of the claim that holds the bundled database.
function databaseVolume(): number[] {
	const [pod] = pods(statefulSet(AGE_IMAGE, 'Postgres-AGE'));
	const claims = (pod?.spec.volumes ?? []).flatMap((volume) =>
		volume.persistentVolumeClaim ? [volume.persistentVolumeClaim.claimName] : []
	);
	if (claims.length !== 1) throw new Error(`expected one claim of the Postgres Pod: ${claims}`);
	const claim = JSON.parse(kubectl(['get', 'pvc', claims[0], '-o', 'json'])) as {
		spec: { resources: { requests: { storage: string } } };
		status: { capacity: { storage: string } };
	};
	return [bytes(claim.spec.resources.requests.storage), bytes(claim.status.capacity.storage)];
}

test('an admin verifies the ledger and reads the storage health of the bundled database', async ({
	request
}) => {
	const { headers } = session;
	const verification = await request.get(VERIFICATION, { headers });
	expect(verification.status()).toBe(200);
	const report = await verification.json();
	expect(report.status).toBe('intact');
	expect(Number.isInteger(report.entries) && report.entries >= 0, 'entries is a count').toBe(true);
	expect(report.first_broken ?? null).toBeNull();

	const response = await request.get(HEALTH, { headers });
	expect(response.status()).toBe(200);
	const health = await response.json();
	const storage = health.storage;
	expect(databaseVolume(), 'the capacity is the size of the Postgres claim').toContain(
		storage.capacity_bytes
	);
	expect(storage.note ?? null, 'a bundled database needs no note').toBeNull();
	for (const field of ['ledger_bytes', 'history_bytes', 'database_bytes']) {
		expect(Number.isInteger(storage[field]) && storage[field] >= 0, `storage.${field}`).toBe(true);
	}
	expect(storage.database_bytes).toBeGreaterThan(storage.ledger_bytes + storage.history_bytes);
	expect(storage.used_percent).toBeCloseTo(
		(storage.database_bytes * 100) / storage.capacity_bytes,
		0
	);
	// A fresh volume is far below the warning threshold, and migrate left three months of partitions.
	expect(health.warnings).toEqual([]);
	expect(health.status).toBe('ok');
});

test('verification and storage health need a session', async ({ request }) => {
	for (const path of [VERIFICATION, HEALTH]) {
		const response = await request.get(path);
		expect(response.status(), path).toBe(401);
		expect((await response.json()).error.code, path).toBe('unauthenticated');
	}
	// The liveness probe stays public and shows no sizes.
	const probe = await request.get('/api/v1/healthz');
	expect(probe.status()).toBe(200);
	expect(await probe.json()).toEqual({ status: 'ok' });
});

const rows = () => page.locator('[data-entry-row]');
const detail = () => page.locator('[data-entry-detail]');
async function accessible() {
	// A colour halfway through its transition has another contrast.
	await page.waitForFunction(() =>
		document.getAnimations().every((animation) => !(animation instanceof CSSTransition))
	);
	expect((await new AxeBuilder({ page }).withTags(WCAG).analyze()).violations).toEqual([]);
}

test('the real ledger: the chain verifies, a filter narrows the list, and an entry opens with its content', async () => {
	await page.goto('/');
	await page
		.getByRole('navigation', { name: 'Main' })
		.getByRole('link', { name: 'Reports' })
		.click();
	await expect(page).toHaveURL(/\/reports\/audit-trail$/);
	await expect(rows().first()).toBeVisible();
	await expect(page.locator('[data-intact]')).toHaveText(
		/^\s*Chain intact — [\d,]+ entr(y|ies), verified just now\s*$/,
		{ timeout: 60_000 }
	);
	await expect(detail()).toHaveCount(0);
	const total = Number((await page.locator('[data-total]').innerText()).replaceAll(',', ''));

	// Every install signs a checkpoint at its start (Story 4.11).
	await page.getByRole('combobox', { name: 'Type' }).selectOption('ledger.checkpoint_signed');
	await expect(page).toHaveURL(/\?type=ledger\.checkpoint_signed$/);
	await expect(rows().first()).toContainText('Checkpoint signed');
	const signed = Number((await page.locator('[data-total]').innerText()).replaceAll(',', ''));
	expect(signed).toBeGreaterThan(0);
	expect(signed).toBeLessThan(total);
	const made = await page.locator('[data-checkpoint] time').getAttribute('datetime');
	const command = page.getByRole('region', { name: 'Offline verification command' });
	await expect(command).toContainText('cosign verify-blob --key signing.pub');
	await expect(command).toContainText(`'${made?.slice(0, 19)}`);

	await rows().first().click();
	await expect(detail()).toContainText('armoury-ledger-checkpoint');
	await page.reload();
	await expect(detail()).toContainText('armoury-ledger-checkpoint');
	await expect(page.locator('[data-entry-row][aria-current="true"]')).toHaveCount(1);

	// Beside a long list, the entry shows without a scroll.
	await page.getByRole('link', { name: 'Show all entries' }).click();
	await expect(rows()).toHaveCount(Math.min(total, 25));
	await rows().last().click();
	await expect(detail().getByRole('heading', { level: 2 })).toBeInViewport();

	// A day in the future has no entries; Show all entries clears each filter.
	await page.getByLabel('From').fill('2999-12-31');
	await expect(page.locator('[data-no-entries]')).toHaveText('No entries match these filters.');
	await page.getByRole('link', { name: 'Show all entries' }).click();
	await expect(rows()).toHaveCount(Math.min(total, 25));
	await expect(page.getByLabel('From')).toHaveValue('');
	// Nothing edits or removes an entry (NFR11, UX-DR36).
	await expect(page.getByRole('button', { name: /edit|delete|remove/i })).toHaveCount(0);
});

test('History shows the decisions of the finding, keeps the answers of Review and saves nothing', async () => {
	reset();
	await serve(page, 'admin');
	await auditTrail(page);
	await page.goto('/findings');
	const panel = page.locator('[data-review-panel]');
	const history = page.getByRole('tabpanel', { name: 'History' });
	const tab = (name: string) => page.getByRole('tab', { name, exact: true });
	await panel.getByRole('radio', { name: /^Yes/ }).check();
	await panel.getByRole('radio', { name: /^Accept the risk/ }).check();
	await panel.getByRole('textbox', { name: /^Why\?/ }).fill('A draft.');

	await tab('History').click();
	await expect(history).toContainText('Entries are never edited or removed.');
	await expect(history).toContainText('Mitigated');
	await expect(history).toContainText('Firewall rule 12.');
	await expect(history).toContainText('Replaced by a newer entry');
	await expect(panel).toBeHidden();
	await accessible();
	await page.keyboard.press('ControlOrMeta+Enter');
	await page.waitForTimeout(300);
	expect(server.sent).toEqual([]);

	await tab('History').press('ArrowLeft');
	await expect(tab('Review')).toBeFocused();
	await expect(panel.getByRole('radio', { name: /^Accept the risk/ })).toBeChecked();
	await expect(panel.getByRole('textbox', { name: /^Why\?/ })).toHaveValue('A draft.');

	// The palette's Review opens the tab again, and another finding does too.
	await tab('History').click();
	await page.keyboard.press('ControlOrMeta+k');
	await page.getByRole('dialog').getByRole('combobox').fill('Review');
	await page.getByRole('option', { name: 'Review', exact: true }).click();
	await expect(panel).toBeVisible();
	await tab('History').click();
	await page.locator('[data-issue-row]').nth(1).click();
	await expect(tab('Review')).toHaveAttribute('aria-selected', 'true');
	await tab('History').click();
	await expect(history).toContainText('No decisions yet.');
});

test('a finding opens its entries in Reports, where an entry and its correction link to each other', async () => {
	await page.goto('/findings?issue=i1');
	await page.getByRole('tab', { name: 'History' }).click();
	await page.getByRole('link', { name: 'See these entries in Reports' }).click();
	await expect(page).toHaveURL(/\/reports\/audit-trail\?subject=finding%3Ai1$/);
	await expect(rows()).toHaveCount(2);
	const subject = page.getByRole('combobox', { name: 'Subject' });
	await expect(subject).toHaveValue('one');
	await rows().first().click();
	await expect(detail()).toContainText('Firewall rule 12.');
	await detail().getByRole('link', { name: 'Open the earlier entry' }).click();
	await expect(detail()).toContainText('Fix planned');
	await detail().getByRole('link', { name: 'Open the newer entry' }).click();
	await expect(detail()).toContainText('Mitigated');
	await accessible();
	// A kind takes the place of the one subject, and All subjects ends both.
	await subject.selectOption('Findings');
	await expect(page).toHaveURL(/\/reports\/audit-trail\?kind=finding$/);
	await subject.selectOption('All subjects');
	await expect(page).toHaveURL(/\/reports\/audit-trail$/);
});

test('the pager shows the next page, and another filter starts at the first page again', async () => {
	const all = Array.from({ length: 26 }, (_, at) => ({
		...ENTRIES[2],
		id: ENTRIES[2].id,
		seq: 26 - at
	}));
	const asked: URLSearchParams[] = [];
	await page.route('**/api/v1/evidence/entries?*', (route) => {
		const query = new URL(route.request().url()).searchParams;
		asked.push(query);
		const second = query.get('cursor') === 'after-25';
		return route.fulfill({
			json: {
				items: second ? all.slice(25) : all.slice(0, 25),
				page: { total: 26, ...(second ? {} : { next_cursor: 'after-25' }) }
			}
		});
	});
	await page.goto('/reports/audit-trail');
	const pager = page.locator('[data-pager]');
	await expect(rows()).toHaveCount(25);
	await pager.getByRole('button', { name: 'Next' }).click();
	await expect(pager).toContainText('26–26 of 26 · page 2 of 2');
	await expect(rows()).toHaveCount(1);
	await page.getByRole('combobox', { name: 'Type' }).selectOption('scan.completed');
	await expect(pager).toContainText('1–25 of 26 · page 1 of 2');
	expect(asked.at(-1)?.get('entry_type')).toBe('scan.completed');
	expect(asked.at(-1)?.get('cursor')).toBeNull();
});

test('a broken chain names its first broken entry with a link; stacked, the list and the band both show', async () => {
	const [, , scan] = ENTRIES;
	const first_broken = { id: scan.id, seq: scan.seq, reason: 'hash does not match' };
	await page.unrouteAll({ behavior: 'ignoreErrors' });
	await auditTrail(page, { status: 'broken', first_broken });
	await page.setViewportSize({ width: 900, height: 800 });
	await page.goto('/reports/audit-trail');
	const band = page.locator('[data-error-band]');
	await expect(band).toContainText('The audit trail does not verify');
	await expect(band).toContainText('Entry 40: Checked for findings · payments-api 3.4.1');
	await expect(rows().first()).toBeVisible();
	await expect(page.locator('[data-intact]')).toHaveCount(0);
	await accessible();
	await band.getByRole('link', { name: 'Open entry 40' }).click();
	await expect(detail()).toContainText('Checked for findings');
	await page.getByRole('button', { name: 'Back', exact: true }).click();
	await expect(rows()).toHaveCount(3);
});

const VEX = '/api/v1/vex';
const vexBlock = () => page.locator('[data-vex-export]');
/** Chooses `format`, downloads it and gives the file with its name. */
async function downloaded(format: string, start?: () => Promise<void>) {
	const event = page.waitForEvent('download');
	if (start) await start();
	else {
		await vexBlock().getByRole('button', { name: format, exact: true }).click();
		await vexBlock().getByRole('button', { name: 'Download', exact: true }).click();
	}
	const file = await event;
	return { name: file.suggestedFilename(), text: await readFile(await file.path(), 'utf8') };
}
async function fromPalette(action: string) {
	await page.keyboard.press('ControlOrMeta+k');
	await page.getByRole('dialog').getByRole('combobox').fill(action);
	await page.getByRole('option', { name: action, exact: true }).click();
}

// NOTE: a decision is permanent, so this records none: a fresh install (`ci:e2e`) has no file, and says so.
test('the real review decisions download in each format, or the block and the server say that there are none', async ({
	request
}) => {
	const { headers } = session;
	await page.unrouteAll({ behavior: 'ignoreErrors' });
	await page.setViewportSize({ width: 1440, height: 900 });
	const counts = (await (await request.get('/api/v1/findings?limit=1', { headers })).json()).page
		.counts;
	const checked = (await (await request.get('/api/v1/posture', { headers })).json()).provenance
		.coverage.scanned;
	const { status, body } = await request
		.get(VEX, { headers })
		.then(async (response) => ({ status: response.status(), body: await response.json() }));
	expect(status).toBe(counts.reviewed > 0 ? 200 : 409);
	await page.goto('/findings');
	if (checked === 0) return void (await expect(vexBlock()).toHaveCount(0));
	if (counts.reviewed === 0) {
		expect(body.error.code).toBe('no_decisions');
		await expect(vexBlock()).toContainText('No finding is reviewed yet');
		return;
	}

	const openvex = await downloaded('OpenVEX');
	expect(openvex.name).toBe('review-decisions.openvex.json');
	const { statements, ...document } = JSON.parse(openvex.text);
	expect(document['@context']).toBe('https://openvex.dev/ns/v0.2.0');
	expect(statements).toEqual(body.statements);
	const named = new Set(
		statements.map((statement: { vulnerability: { name: string } }) => statement.vulnerability.name)
	);
	expect(named.size).toBeGreaterThan(0);
	expect(named.size).toBeLessThanOrEqual(counts.reviewed);

	const cyclonedx = await downloaded('CycloneDX');
	expect(cyclonedx.name).toBe('review-decisions.cdx.json');
	const bom = JSON.parse(cyclonedx.text);
	expect([bom.bomFormat, bom.specVersion]).toEqual(['CycloneDX', '1.6']);
	expect(bom.vulnerabilities).toHaveLength(statements.length);
});

test('the file is the one that the server gives for the chosen format; the palette has both', async () => {
	reset();
	decide('i4', { status: 'accepted', justification: 'Known.', author: 'marta' });
	await serve(page, 'admin');
	const file = (format: string | null) => `{ "made": "as ${format}" }\n`;
	await page.route(`**${VEX}?*`, (route) =>
		route.fulfill({
			contentType: 'application/json',
			body: file(new URL(route.request().url()).searchParams.get('format'))
		})
	);
	await page.setViewportSize({ width: 1440, height: 900 });
	await page.goto('/findings?q=anything');
	await expect(vexBlock()).toContainText('The decision on 1 reviewed finding, for scanners');
	expect((await downloaded('OpenVEX')).text).toBe(file('openvex'));
	expect((await downloaded('CycloneDX')).text).toBe(file('cyclonedx'));
	await expect(vexBlock().getByRole('button', { name: 'CycloneDX' })).toHaveAttribute(
		'aria-pressed',
		'true'
	);
	const action = 'Download review decisions (VEX) as OpenVEX';
	const run = await downloaded('OpenVEX', () => fromPalette(action));
	expect(run).toEqual({ name: 'review-decisions.openvex.json', text: file('openvex') });
	await accessible();
});

test('a failed download says why, keeps the format, and Try again gives the file', async () => {
	const answers = [() => fail(500, 'internal'), () => fail(401, 'unauthenticated')];
	await page.route(`**${VEX}?*`, async (route) => {
		const next = answers.shift();
		if (next) return void (await next()(route));
		await route.fulfill({ json: { bomFormat: 'CycloneDX' } });
	});
	await page.route('**/api/v1/readyz', (route) => route.fulfill({ json: { status: 'ready' } }));
	// Below 1024px the open finding hides the list; a download that the palette starts brings the block into view.
	await page.setViewportSize({ width: 900, height: 800 });
	await page.goto('/findings?issue=i1');
	await expect(vexBlock()).toBeAttached();
	await expect(vexBlock()).toBeHidden();
	await fromPalette('Download review decisions (VEX) as CycloneDX');
	const alert = vexBlock().getByRole('alert');
	await expect(alert).toContainText(
		'The file wasn’t downloaded: something went wrong on the server.'
	);
	await expect(alert).toBeInViewport();
	await accessible();
	const format = vexBlock().getByRole('button', { name: 'CycloneDX' });
	await expect(format).toHaveAttribute('aria-pressed', 'true');
	const retry = alert.getByRole('button', { name: 'Try again' });
	await retry.click();
	await expect(alert).toContainText('your session has ended. Sign in again.');
	await expect(vexBlock().getByRole('button', { name: 'Download', exact: true })).toBeFocused();
	const { name } = await downloaded('CycloneDX', () => retry.click());
	expect(name).toBe('review-decisions.cdx.json');
	await expect(alert).toHaveCount(0);
	await expect(format).toHaveAttribute('aria-pressed', 'true');
});

const vendorVex = () => page.getByRole('region', { name: 'Vendor statements (VEX)' });
const documents = () => vendorVex().locator('[data-vex-document]');
const statements = () => vendorVex().locator('[data-vex-statement]');
/** Chooses `document` as the file and imports it. */
async function importVex(document: object) {
	await vendorVex()
		.getByLabel('VEX document')
		.setInputFiles({
			name: 'vex.json',
			mimeType: 'application/json',
			buffer: Buffer.from(JSON.stringify(document))
		});
	await vendorVex().getByRole('button', { name: 'Import', exact: true }).click();
}

test('a vendor document: a refusal keeps the file, an import says what matches, and its row opens its statements', async () => {
	await page.unrouteAll({ behavior: 'ignoreErrors' });
	await page.setViewportSize({ width: 1440, height: 900 });
	const sent = await vendorDocuments(page);

	await page.goto('/settings/sources');
	await expect(vendorVex()).toContainText('No vendor statements yet.');
	await importVex({ a: 1 });
	await expect(vendorVex().getByRole('alert')).toHaveText(
		'Nothing was imported. The document has no statement.'
	);
	// The chosen file stays for another try.
	await vendorVex().getByRole('button', { name: 'Import', exact: true }).click();
	await expect(vendorVex().locator('[data-vex-imported]')).toHaveText(
		'Imported from Acme Security: 2 statements. 1 matches your software, 1 has no fleet match.'
	);
	expect(sent).toEqual(['{"a":1}', '{"a":1}']);
	await expect(vendorVex().getByRole('alert')).toHaveCount(0);
	await expect(vendorVex().getByLabel('VEX document')).toHaveValue('');

	await expect(documents()).toHaveCount(1);
	await expect(documents()).toContainText('2 statements · OpenVEX · 12 Nov 2026');
	await documents().focus();
	await page.keyboard.press('Enter');
	await expect(documents()).toHaveAttribute('aria-expanded', 'true');
	await expect(statements()).toHaveCount(2);
	await expect(statements().first()).toContainText('pkg:npm/lib@1.0.0 in pkg:oci/app@sha256:9f');
	await expect(statements().first()).toContainText('3 pieces of software, matched by image digest');
	await expect(statements().nth(1)).toContainText('No fleet match');
	await accessible();
	await page.setViewportSize({ width: 320, height: 800 });
	// The layout follows the new width a moment later.
	const overflow = () =>
		page.evaluate(
			() => document.documentElement.scrollWidth - document.documentElement.clientWidth
		);
	await expect.poll(overflow, 'horizontal page scroll').toBeLessThanOrEqual(0);
	await page.setViewportSize({ width: 1440, height: 900 });
	await documents().click();
	await expect(statements()).toHaveCount(0);
});

// NOTE: a document is never deleted, so each run leaves one; its new version replaces that of the last run.
test('a real import that matches nothing is stored, listed and in the audit trail, and changes no count', async ({
	request
}) => {
	const { headers } = session;
	await page.unrouteAll({ behavior: 'ignoreErrors' });
	const counts = async () =>
		(await (await request.get('/api/v1/findings?limit=1', { headers })).json()).page.counts;
	const before = await counts();
	const now = new Date();
	const vendor = 'Armoury e2e';
	const vex = {
		'@context': 'https://openvex.dev/ns/v0.2.0',
		'@id': 'https://e2e.armoury.example/vex',
		author: vendor,
		timestamp: now.toISOString(),
		version: now.getTime(),
		statements: [
			{
				vulnerability: { name: 'CVE-1999-0000' },
				products: [{ '@id': 'pkg:generic/armoury-e2e/not-in-any-fleet@0.0.0' }],
				status: 'not_affected',
				justification: 'component_not_present'
			}
		]
	};
	await page.goto('/settings/sources');
	await importVex(vex);
	await expect(vendorVex().locator('[data-vex-imported]')).toHaveText(
		`Imported from ${vendor}: 1 statement. 1 has no fleet match.`
	);
	await expect(documents().first()).toContainText(vendor);
	await expect(documents().first()).not.toContainText('Replaced');
	await documents().first().click();
	await expect(statements()).toHaveCount(1);
	await expect(statements()).toContainText('CVE-1999-0000 · Not impacted');
	await expect(statements()).toContainText('No fleet match');

	// The same bytes again store nothing.
	await importVex(vex);
	await expect(vendorVex().getByRole('alert')).toContainText('Nothing was imported.');
	const trail = '/api/v1/evidence/entries?subject_kind=vendor_vex&limit=1';
	const [entry] = (await (await request.get(trail, { headers })).json()).items;
	expect(entry.entry_type).toBe('triage.vendor_vex_imported');
	expect(entry.subject_name).toBe(vendor);
	// NOTE: the scans of a fresh install can add findings meanwhile; a claim could only change the reviewed ones.
	expect((await counts()).reviewed).toBe(before.reviewed);
});
