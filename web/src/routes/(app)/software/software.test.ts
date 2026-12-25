// Story 2.11 (FR18, UX-DR25, UX-DR29, UX-DR41): the Software list and its rows, the detail tabs and Overview, a failure in the Findings cell, the registry error band and Check again by role.
import { describe, expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import { limeFills } from '$lib/theme/lime';
import { admin, answer, auditor, section, summary } from '../home-fixtures';
import { DETAIL, FAILING, LIST, softwareView } from './software-fixtures';

const analyst = { username: 'ada', role: 'analyst' } as const;
/** The Add software link's opening tag. */
const addSoftware = (html: string) => {
	const at = html.indexOf('data-add-software');
	return at < 0 ? '' : html.slice(html.lastIndexOf('<a', at), html.indexOf('>', at) + 1);
};
const rows = (html: string) =>
	html
		.split('data-software-row')
		.slice(1)
		.map((row) => text(`<a ${row.split('</a>')[0]}`));

describe('the list', () => {
	test('the summary, the standard rows with one right column, and no grade', () => {
		const body = softwareView(auditor);
		expect(summary(body)).toEqual(['4 pieces of software.']);
		expect(rows(body)).toEqual([
			'payments-api 3.4.1 ghcr.io 2 findings',
			'billing 2.0.0 Reading packages · step 1 of 2 Not checked yet',
			'legacy-ftp 1.0.0 registry.acme.internal No findings',
			'left-pad 1.0.0 registry.npmjs.org No packages found'
		]);
		// No data-quality reading in the list, and no Deployed / Not deployed groups before an agent reports.
		const list = text(body.split('data-detail')[0]);
		expect(list).not.toMatch(/data quality|grade|deployed/i);
		// The first row is selected when `?software=` names none.
		expect(body).toMatch(
			/<a href="\/software\?software=[^"]*000000000001"[^>]*aria-current="true"/
		);
	});

	test('?software= off this page opens its detail and marks no row', () => {
		const elsewhere = { ...DETAIL, id: 'off-page', name: 'elsewhere-api' };
		const body = softwareView(auditor, { detail: elsewhere, software: 'off-page' });
		expect(body).toContain('data-software-detail');
		expect(body).toMatch(/aria-label="elsewhere-api /);
		expect(body.split('data-software-detail')[0]).not.toContain('aria-current="true"');
	});

	test('the pager reads "1–4 of 4 · page 1 of 1" with no page to go to', () => {
		const pager = section(softwareView(auditor), 'data-pager');
		expect(text(pager.split('</nav>')[0])).toBe('1–4 of 4 · page 1 of 1');
		expect(pager.split('</nav>')[0]).not.toMatch(/<button/);
	});

	test('Add software opens Settings → Connections, lime, for admins only', () => {
		const forAdmin = softwareView(admin);
		const add = addSoftware(forAdmin);
		expect(add).toMatch(/^<a href="\/settings\/connections"/);
		expect(limeFills(add)).toBe(1);
		expect(limeFills(forAdmin)).toBe(1);
		expect(softwareView(auditor)).not.toContain('data-add-software');
		expect(softwareView(analyst)).not.toContain('data-add-software');
	});

	test('while software waits, the Checking band and the gap rows show above the rows', () => {
		const posture = answer(
			{ in_scope: 10, sbomd: 8, scanned: 6, waiting: 4 },
			{
				checking: { active: true },
				gaps: [
					{
						kind: 'waiting',
						count: 4,
						source: { connection_id: 'c', url: 'https://ghcr.io', count: 4 }
					}
				]
			}
		);
		const body = softwareView(auditor, { posture });
		const band = body.indexOf('data-checking-band');
		const gap = body.indexOf('data-gap-row');
		expect(band).toBeGreaterThan(0);
		expect(gap).toBeGreaterThan(band);
		expect(body.indexOf('data-software-list')).toBeGreaterThan(gap);
		expect(text(section(body, 'data-gap-row'))).toMatch(/^Not checked yet 4 4 are waiting/);
	});

	test('a re-evaluation shows its own words in the Checking band (Story 4.2)', () => {
		const posture = answer(
			{ in_scope: 10, sbomd: 10, scanned: 10 },
			{ checking: { active: true, reevaluating: 3 } }
		);
		expect(text(section(softwareView(auditor, { posture }), 'data-checking-band'))).toContain(
			'Checking 3 pieces of software again against new vulnerability data…'
		);
	});
});

describe('the detail', () => {
	test('the tabs Overview · Findings N · Packages N · Audit trail, Overview current', () => {
		const nav = section(softwareView(auditor), 'aria-label="Software details"');
		const tabs = [...nav.split('</nav>')[0].matchAll(/<a\b[^>]*>([\s\S]*?)<\/a>/g)];
		expect(tabs.map((tab) => text(tab[1]))).toEqual([
			'Overview',
			'Findings 2',
			'Packages 214',
			'Audit trail'
		]);
		expect(tabs[0][0]).toContain('aria-current="page"');
		expect(tabs[2][0]).toContain('tab=packages');
	});

	test('Overview in UX-DR25 order, with Info words and inline provenance', () => {
		const body = softwareView(auditor);
		const order = [
			'data-software-info',
			'data-packages',
			'data-where-it-runs',
			'data-issues-cell',
			'data-trend',
			'data-latest-trail'
		].map((marker) => body.indexOf(marker));
		expect(order.every((at) => at > 0)).toBe(true);
		expect([...order].sort((a, b) => a - b)).toEqual(order);
		const info = text(section(body, 'data-software-info').split('</section>')[0]);
		expect(info).toContain(`Name payments-api Fingerprint ${DETAIL.digest} Copy`);
		expect(info).toContain('Runs in Unknown Copies Unknown Built');
		expect(info).toContain('How we know: Syft v1.57.2 · Grype DB v6.1.10 (5 Dec)');
		expect(info).toContain(
			'Data quality Not measured yet Signed Not checked yet Type Image Source Registry · ghcr.io'
		);
		expect(text(section(body, 'data-packages'))).toMatch(
			/^Packages 214 packages · SBOM Direct 37 · Indirect 177 End-of-life data has not loaded yet. Where it runs No cluster agent connected — where it runs is unknown/
		);
		const issues = text(section(body, 'data-issues-cell').split('</section>')[0]);
		expect(issues).toBe(
			'Findings 2 open log4j-core 2.14.1 Critical · CVE-2021-44228 Not reviewed yet'
		);
		expect(text(section(body, 'data-trend'))).toContain(
			'Findings in payments-api · Last 30 days · from 9 to 2'
		);
		expect(text(section(body, 'data-latest-trail'))).toMatch(
			/^Latest in the audit trail Entries are never edited or removed\. Checked for findings armoury · .* Check again requested ada · /
		);
	});

	test('a failed SBOM or scan shows its reason and retry in the Findings cell, never zero findings', () => {
		const failed = {
			...DETAIL,
			state: 'failed' as const,
			issues: undefined,
			failure: {
				stage: 'scan' as const,
				reason: 'Grype exited with status 1',
				at: '2026-12-07T11:00:00Z',
				attempt: 3,
				next_attempt_at: '2099-01-01T00:00:00Z'
			}
		};
		const cell = text(section(softwareView(auditor, { detail: failed }), 'data-issues-cell'));
		expect(cell).toMatch(
			/^Findings We couldn’t check its packages for findings\. Grype exited with status 1\. Tried 3 times; trying again in \d+ days\./
		);
		expect(cell).not.toMatch(/\b0 (open|findings)/);
	});

	test('while its pipeline runs, the detail shows the step as a polite status', () => {
		const running = { ...DETAIL, step: 'checking_issues' as const };
		const body = softwareView(analyst, { detail: running });
		expect(body).toMatch(
			/<p role="status"[^>]*data-step="">Checking for findings · step 2 of 2<\/p>/
		);
	});

	test('zero packages is a gap in the Findings cell', () => {
		const empty = { ...DETAIL, package_count: 0, issues: 0, packages: { count: 0 } };
		const cell = text(section(softwareView(auditor, { detail: empty }), 'data-issues-cell'));
		expect(cell).toContain('We found no packages in it');
		expect(cell).toContain('Its findings are unknown, not absent.');
	});

	test('Check again is grey, for analysts and admins only (O4)', () => {
		for (const user of [analyst, admin]) {
			const body = softwareView(user);
			expect(controls(body)).toContain('button:Check again');
			expect(section(body, 'data-check-again')).toMatch(/<button[^>]*bg-chip/);
		}
		expect(controls(softwareView(auditor))).not.toContain('button:Check again');
	});
});

describe('an unreachable registry', () => {
	const failing = { connections: [FAILING] };

	test('the band names it, since when, what it affects and the likely cause', () => {
		const band = text(section(softwareView(analyst, failing), 'data-error-band'));
		expect(band).toMatch(
			/^We can’t reach registry\.acme\.internal Last reached 7 Dec 2026, \d\d:\d\d\./
		);
		expect(band).toContain(
			'The 12 pieces of software from it show what we knew then and won’t update until it’s back. Nothing has been removed.'
		);
		expect(band).toContain('Likely cause: Armoury cannot reach the registry or feed.');
		expect(band).toContain('Try again Open connection settings');
	});

	test('a never-reached connection says since when it was added', () => {
		const never = { ...FAILING, last_success_at: undefined };
		const band = text(section(softwareView(analyst, { connections: [never] }), 'data-error-band'));
		expect(band).toMatch(/Not reached since it was added 1 Dec 2026, \d\d:\d\d\./);
	});

	test('Try again is the one lime action and Add software turns grey; auditors get no Try again', () => {
		const forAdmin = softwareView(admin, failing);
		expect(limeFills(forAdmin)).toBe(1);
		const band = section(forAdmin, 'data-error-band').split('data-software-list')[0];
		expect(limeFills(band.split('Open connection settings')[0])).toBe(1);
		expect(controls(band)).toContain('button:Try again');
		expect(limeFills(addSoftware(forAdmin))).toBe(0);
		expect(addSoftware(forAdmin)).toMatch(/\bbg-chip\b/);
		expect(forAdmin).toMatch(/<a href="\/settings\/connections"[^>]*>\s*Open connection settings/);
		const forAuditor = softwareView(auditor, failing);
		expect(controls(forAuditor)).not.toContain('button:Try again');
		expect(limeFills(forAuditor)).toBe(0);
	});

	test('with two failing connections only the first band’s Try again is lime', () => {
		const second = { ...FAILING, id: 'second', url: 'https://mirror.acme.internal' };
		const body = softwareView(analyst, { connections: [FAILING, second] });
		const bands = body.split('data-error-band').slice(1);
		expect(bands).toHaveLength(2);
		expect(controls(body).filter((control) => control === 'button:Try again')).toHaveLength(2);
		expect(limeFills(body)).toBe(1);
		expect(limeFills(bands[0].split('Open connection settings')[0])).toBe(1);
		expect(limeFills(bands[1].split('Open connection settings')[0])).toBe(0);
	});

	test('its rows say "As of HH:MM · host" in amber with a clock; nothing is removed', () => {
		const body = softwareView(auditor, failing);
		expect(rows(body)).toHaveLength(LIST.items.length);
		const row = body.split('data-software-row').find((part) => part.includes('legacy-ftp')) ?? '';
		expect(row).toMatch(/class="[^"]*text-amber[^"]*" data-as-of="true"/);
		expect(row).toMatch(/lucide-clock/);
		expect(text(`<a ${row.split('</a>')[0]}`)).toMatch(
			/As of \d\d:\d\d · registry\.acme\.internal/
		);
	});
});
