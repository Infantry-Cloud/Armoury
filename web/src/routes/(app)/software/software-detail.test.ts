// Stories 2.11 (AC 1, AC 2), 3.5 (AC 3), 3.6 (AC 2), 4.2 (AC 5) and 4.9 (AC 5, AC 7): the Software detail, where it runs, by type and source, Last checked, the mono fingerprint, no freshness strip, and the Findings, Packages and Audit trail tabs with rows.
import { afterAll, beforeAll, describe, expect, test, vi } from 'vitest';
import type { User } from '$lib/auth/session';
import { text } from '$lib/design/rendered';
import type {
	ArtifactDetail,
	AuditEntryList,
	FindingList,
	PackageList
} from '$lib/software/software';
import { AS_OF, answer, auditor, section } from '../home-fixtures';
import { DETAIL, GHCR, ISSUES, LIST, TRAIL, softwareView } from './software-fixtures';

// Ages count from when the detail was read, so the clock stands at the fixtures' noon.
beforeAll(() => {
	vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(AS_OF) });
});
afterAll(() => {
	vi.useRealTimers();
});

const HOW = 'How we know: Syft v1.57.2 · Grype DB v6.1.10 (5 Dec) · checked 5 min ago';
const THREE_ISSUES: FindingList = {
	items: [
		ISSUES.items[0],
		{
			...ISSUES.items[0],
			id: 'i2',
			vulnerability_id: 'CVE-2024-0727',
			package: { name: 'openssl', version: '3.0.13', type: 'apk' },
			group: 'high',
			triage_status: 'accepted'
		},
		{
			...ISSUES.items[0],
			id: 'i3',
			vulnerability_id: 'GPL-3.0-only',
			package: { name: 'readline', version: '8.2', type: 'deb' },
			group: 'licence'
		}
	],
	page: { ...ISSUES.page, total: 3 }
};
const PACKAGES: PackageList = {
	items: [
		{
			name: 'log4j-core',
			version: '2.14.1',
			type: 'java-archive',
			purl: 'pkg:maven/org.apache.logging.log4j/log4j-core@2.14.1',
			end_of_life: { status: 'unknown' }
		},
		{ name: 'musl', version: '1.2.4-r2', type: 'apk', end_of_life: { status: 'unknown' } }
	],
	page: { total: 2 }
};
const SNAPSHOT = { version: '2026-12-06T00:07:21Z', retrieved_at: '2026-12-07T06:00:00Z' };
/** A row of each end-of-life status (Story 4.9). */
const DATED: PackageList = {
	items: [
		{
			name: 'django',
			version: '3.2.25',
			type: 'python',
			end_of_life: { status: 'past', date: '2024-10-31', release: 'django 3.2', ...SNAPSHOT }
		},
		{
			name: 'django',
			version: '5.2.1',
			type: 'python',
			end_of_life: { status: 'supported', date: '2031-10-31', release: 'django 5.2', ...SNAPSHOT }
		},
		{
			name: 'python3.11',
			version: '3.11.2-6',
			type: 'deb',
			end_of_life: { status: 'supported', release: 'python 3.11', ...SNAPSHOT }
		},
		{
			name: 'perl-base',
			version: '5.36.0-7',
			type: 'deb',
			end_of_life: { status: 'past', release: 'perl 5.36', ...SNAPSHOT }
		},
		{
			name: 'busybox',
			version: '1.36',
			type: 'binary',
			end_of_life: { status: 'unknown', ...SNAPSHOT }
		}
	],
	page: { total: 5 }
};
/** The Packages cell of the Overview. */
const packagesCell = (html: string) => text(section(html, 'data-packages').split('</section>')[0]);
/** No severity colour: only the text greys (O13). */
const SEVERITY =
	/\b(?:text|bg|border)-(?:clay|amber|red|crimson|critical|high|medium|low|lime|forest|slate|sage)\b/;
const THREE_ENTRIES: AuditEntryList = {
	items: [
		...TRAIL.items,
		{
			id: 't3',
			recorded_at: '2026-12-07T09:00:00Z',
			entry_type: 'sbom.generated',
			actor: 'armoury',
			tool_versions: { syft: '1.57.2' }
		}
	],
	page: { total: 3 }
};

const info = (html: string) => section(html, 'data-software-info').split('</section>')[0];
/** The open tab: what follows the tab bar, up to its pager; and the pager's words. */
function openTab(tab: string, list: unknown, of = DETAIL) {
	const detail = section(
		softwareView(auditor, { tab, detail: of, parts: { [tab]: list } }),
		'data-software-detail'
	);
	const bar = detail.slice(0, detail.indexOf('</nav>'));
	const rest = detail.slice(bar.length);
	const pager = rest.indexOf('data-pager');
	return {
		current: [...bar.matchAll(/<a [^>]*aria-current="page"[^>]*>([\s\S]*?)<\/a>/g)].map((link) =>
			text(link[1])
		),
		html: rest.slice(0, rest.lastIndexOf('<', pager)),
		pager: text(section(rest, 'data-pager').split('</nav>')[0])
	};
}

test.each([
	['package', 'npm', 'registry.npmjs.org', 'Type Package Source Package feed · npm'],
	['package', 'maven', 'repo1.maven.org', 'Type Package Source Package feed · maven'],
	['oci_artifact', 'registry', 'ghcr.io', 'Type OCI content Source Registry · ghcr.io'],
	[
		'filesystem',
		'registry',
		'files.acme.internal',
		'Type Filesystem Source Registry · files.acme.internal'
	]
] as const)('Info names a %s from a %s connection in words', (type, kind, host, words) => {
	const detail = { ...DETAIL, type, source: { kind, host, connection_id: GHCR } };
	const cell = text(info(softwareView(auditor, { detail })));
	expect(cell).toContain(`Signed Not checked yet ${words}`);
	expect(cell.endsWith(words)).toBe(true);
});

describe('Overview', () => {
	test('Last checked reads its age with how we know under it, and "Not yet" before a check', () => {
		const cell = text(info(softwareView(auditor)));
		expect(cell).toContain(`Built 8 days ago Last checked 5 min ago ${HOW} Data quality`);
		const never = { ...DETAIL, last_checked_at: undefined };
		expect(text(info(softwareView(auditor, { detail: never })))).toContain(
			`Last checked Not yet ${HOW} Data quality`
		);
	});

	test('Story 4.2: after a re-evaluation, how we know names the new DB and when it was checked', () => {
		const sources: ArtifactDetail['provenance']['sources'] = [
			{ name: 'syft', version: '1.57.2', count: 1 },
			{ name: 'grype', version: '0.122.1', count: 1, at: '2026-12-07T11:58:00Z' },
			{ name: 'grype_db', version: 'v6.1.10_2026-12-07T06:20:24Z', count: 1, current: true }
		];
		const detail = {
			...DETAIL,
			last_checked_at: '2026-12-07T11:58:00Z',
			provenance: { ...DETAIL.provenance, sources }
		};
		const cell = text(info(softwareView(auditor, { detail })));
		expect(cell).toContain(
			'Last checked 2 min ago How we know: Syft v1.57.2 · Grype DB v6.1.10 (7 Dec) · checked 2 min ago'
		);
	});

	test('the fingerprint is in the mono face', () => {
		const value = info(softwareView(auditor)).match(/<span class="([^"]*)">sha256:a{64}<\/span>/);
		expect(value?.[1].split(' ')).toContain('font-mono');
	});

	test('no freshness strip, even with feed dates: how we know stands once, inline in Info', () => {
		const dated = { ...DETAIL.provenance, freshness: answer().provenance.freshness };
		const body = softwareView(auditor, { detail: { ...DETAIL, provenance: dated } });
		const detail = section(body, 'data-software-detail');
		expect(detail).not.toContain('data-freshness');
		expect(detail.match(/data-how-we-know/g)).toHaveLength(1);
		expect(text(section(info(body), 'data-how-we-know').split('</span>')[0])).toBe(HOW);
	});
});

describe('the tabs with rows', () => {
	test('Findings: package and version, severity or Licences, the ID in mono and the review status', () => {
		const tab = openTab('issues', THREE_ISSUES, { ...DETAIL, issues: 3 });
		expect(tab.current).toEqual(['Findings 3']);
		expect(text(tab.html)).toBe(
			'log4j-core 2.14.1 Critical · CVE-2021-44228 Not reviewed yet ' +
				'openssl 3.0.13 High · CVE-2024-0727 Risk accepted ' +
				'readline 8.2 Licences · GPL-3.0-only Not reviewed yet'
		);
		expect(tab.html.match(/data-status-chip/g)).toHaveLength(3);
		expect(tab.html).toMatch(/<span class="[^"]*\bfont-mono\b[^"]*">CVE-2024-0727<\/span>/);
		expect(tab.html).not.toMatch(/Actively exploited|lucide-activity/);
		expect(tab.pager).toBe('1–3 of 3 · page 1 of 1');
	});

	test('Findings: a KEV-listed finding says Actively exploited in clay with the pulse icon, never shrunk (Story 4.3)', () => {
		const exploited: FindingList = {
			...THREE_ISSUES,
			items: [{ ...THREE_ISSUES.items[0], kev: true }, ...THREE_ISSUES.items.slice(1)]
		};
		const tab = openTab('issues', exploited, { ...DETAIL, issues: 3 });
		expect(text(tab.html)).toContain(
			'log4j-core 2.14.1 Critical · Actively exploited · CVE-2021-44228 Not reviewed yet'
		);
		const marker = tab.html.match(/<span class="([^"]*)" data-exploited="">([\s\S]*?)<\/span>/);
		expect(marker?.[1]).toMatch(/\btext-clay\b/);
		expect(marker?.[1]).toMatch(/\bshrink-0\b/);
		expect(marker?.[2]).toContain('lucide-activity');
		expect(tab.html.match(/data-exploited/g)).toHaveLength(1);
		// EPSS is never a column, tag or hover in a row.
		expect(tab.html).not.toMatch(/EPSS|title=/);
	});

	test('Packages: name and version, then the type and the purl when the SBOM has one', () => {
		const tab = openTab('packages', PACKAGES);
		expect(tab.current).toEqual(['Packages 214']);
		expect(text(tab.html)).toBe(
			'log4j-core 2.14.1 java-archive · pkg:maven/org.apache.logging.log4j/log4j-core@2.14.1 No end-of-life data ' +
				'musl 1.2.4-r2 apk No end-of-life data'
		);
		expect(tab.pager).toBe('1–2 of 2 · page 1 of 1');
	});

	test('Packages: each row states its end of life in words, the source small, and no severity colour (Story 4.9)', () => {
		const tab = openTab('packages', { ...DATED }, { ...DETAIL, package_count: 5 });
		const rows = [...tab.html.matchAll(/<p [^>]*data-end-of-life[^>]*>([\s\S]*?)<\/p>/g)].map(
			([, inner]) => text(inner)
		);
		expect(rows).toEqual([
			'Past its end of life since 31 Oct 2024 · django 3.2 · endoflife.date',
			'End of life 31 Oct 2031 · django 5.2 · endoflife.date',
			'No end-of-life date announced · python 3.11 · endoflife.date',
			'Past its end of life · perl 5.36 · endoflife.date',
			'No end-of-life data · endoflife.date'
		]);
		expect(tab.html).toMatch(
			/<span class="text-13 text-text-3">perl 5.36 · endoflife.date<\/span>/
		);
		expect(tab.html).not.toMatch(SEVERITY);
	});

	test('Audit trail: "Entries are never edited or removed", then what happened, who and when', () => {
		const tab = openTab('audit-trail', THREE_ENTRIES);
		expect(tab.current).toEqual(['Audit trail']);
		expect(text(tab.html)).toBe(
			'Entries are never edited or removed ' +
				'Checked for findings armoury · 5 min ago ' +
				'Check again requested ada · 10 min ago ' +
				'Packages read armoury · 3 h ago'
		);
		expect(tab.pager).toBe('1–3 of 3 · page 1 of 1');
	});

	test('Audit trail: a re-evaluation that changed findings reads in plain words (Story 4.2)', () => {
		const reevaluated: AuditEntryList = {
			items: [
				{
					id: 't4',
					recorded_at: '2026-12-07T11:55:00Z',
					entry_type: 'scan.reevaluated',
					actor: 'armoury',
					tool_versions: { grype: '0.122.1' }
				}
			],
			page: { total: 1 }
		};
		const tab = openTab('audit-trail', reevaluated);
		expect(text(tab.html)).toBe(
			'Entries are never edited or removed Findings changed with new vulnerability data armoury · 5 min ago'
		);
	});

	test('Audit trail: an OSV evaluation that changed findings reads in plain words (Story 4.13)', () => {
		const evaluated: AuditEntryList = {
			items: [
				{
					id: 't6',
					recorded_at: '2026-12-07T11:55:00Z',
					entry_type: 'scan.osv_evaluated',
					actor: 'armoury',
					tool_versions: { osv: '2026-12-07T11:00:00Z' }
				}
			],
			page: { total: 1 }
		};
		expect(text(openTab('audit-trail', evaluated).html)).toBe(
			'Entries are never edited or removed Findings changed with open source advisories armoury · 5 min ago'
		);
	});

	test('Audit trail: a signature check reads in plain words (Story 4.10)', () => {
		const checked: AuditEntryList = {
			items: [
				{
					id: 't5',
					recorded_at: '2026-12-07T11:55:00Z',
					entry_type: 'artifact.signature_checked',
					actor: 'armoury',
					tool_versions: { cosign: 'v3.1.6' }
				}
			],
			page: { total: 1 }
		};
		const tab = openTab('audit-trail', checked);
		expect(text(tab.html)).toBe(
			'Entries are never edited or removed Signature checked armoury · 5 min ago'
		);
	});
});

describe('the Packages cell end-of-life line (Story 4.9)', () => {
	const cell = (packages: ArtifactDetail['packages'], freshness = DETAIL.provenance.freshness) =>
		softwareView(auditor, {
			detail: { ...DETAIL, packages, provenance: { ...DETAIL.provenance, freshness } }
		});

	test.each([
		[{ past_end_of_life: 0, no_end_of_life_data: 0 }, 'No package is past its end of life.'],
		[
			{ past_end_of_life: 2, no_end_of_life_data: 180 },
			'2 packages are past their end of life. 180 have no end-of-life data.'
		],
		[{ past_end_of_life: 1, no_end_of_life_data: 0 }, '1 package is past its end of life.'],
		[
			{ past_end_of_life: 0, no_end_of_life_data: 1 },
			'No package with end-of-life data is past its end of life. 1 has no end-of-life data.'
		],
		[{}, 'End-of-life data has not loaded yet.']
	])('%o reads "%s"', (counts, words) => {
		const body = cell({ count: 214, direct: 37, indirect: 177, ...counts });
		expect(packagesCell(body)).toBe(
			`Packages 214 packages · SBOM Direct 37 · Indirect 177 ${words}`
		);
		expect(section(body, 'data-end-of-life').split('</div>')[0]).not.toMatch(SEVERITY);
	});

	test('a stale source adds its caveat under the line; a fresh one adds none', () => {
		const caveat =
			'The end-of-life data (endoflife.date) is 3 days old, so end-of-life dates may be out of date.';
		const counts = { count: 214, past_end_of_life: 2, no_end_of_life_data: 0 };
		const stale = cell(counts, [
			{ feed: 'end_of_life', stale: true, as_of: '2026-12-04T12:00:00Z', caveat }
		]);
		expect(packagesCell(stale)).toBe(
			`Packages 214 packages · SBOM 2 packages are past their end of life. ${caveat}`
		);
		expect(stale).toContain('data-end-of-life-caveat');
		const fresh = cell(counts, [{ feed: 'end_of_life', stale: false, as_of: AS_OF }]);
		expect(fresh).not.toContain('data-end-of-life-caveat');
	});

	test('without an SBOM there is no end-of-life line', () => {
		const body = softwareView(auditor, {
			detail: { ...DETAIL, package_count: undefined, packages: { count: 0 } }
		});
		expect(packagesCell(body)).toBe('Packages Not checked yet');
	});
});

describe('where it runs (Story 3.5)', () => {
	const where = (html: string) => text(section(html, 'data-where-it-runs').split('</section>')[0]);
	const location = (cluster: string, copies: number, ended?: string) => ({
		cluster_id: GHCR,
		cluster,
		namespace: 'payments',
		workload_kind: 'Deployment',
		workload_name: 'payments-api',
		copies,
		first_seen_at: '2026-11-01T00:00:00Z',
		last_seen_at: ended ?? AS_OF,
		ended_at: ended
	});
	const reported = { list: { ...LIST, deployment: { deployed: 1, not_deployed: 3 } } };

	test('where it runs lists each location as a path', () => {
		const running = {
			...DETAIL,
			deployment: { copies: 5, clusters: 2, cluster: 'dev' },
			locations: [
				location('prod-eu-west', 4),
				location('dev', 1),
				location('old', 0, '2026-11-25T12:00:00Z')
			]
		};
		const body = softwareView(auditor, { ...reported, detail: running });
		expect(where(body)).toBe(
			'Where it runs prod-eu-west/payments/payments-api · 4 copies dev/payments/payments-api'
		);
		expect(text(info(body))).toContain('Runs in 2 clusters Copies 5 Built');
		const one = { ...running, deployment: { copies: 4, clusters: 1, cluster: 'prod-eu-west' } };
		expect(text(info(softwareView(auditor, { detail: one })))).toContain(
			'Runs in prod-eu-west Copies 4 Built'
		);
	});

	test('where it runs marks a quiet cluster as of', () => {
		const quiet = { ...location('prod-eu-west', 4), as_of: '2026-12-07T14:02:00Z' };
		const running = {
			...DETAIL,
			deployment: { copies: 5, clusters: 2, cluster: 'dev', as_of: '2026-12-07T14:02:00Z' },
			locations: [quiet, location('dev', 1)]
		};
		const body = softwareView(auditor, { ...reported, detail: running });
		expect(where(body)).toMatch(
			/^Where it runs prod-eu-west\/payments\/payments-api · 4 copies · as of \d{2}:02 dev\/payments\/payments-api$/
		);
		// Not by colour alone: the words, with the clock in amber.
		const lines = [...section(body, 'data-where-it-runs').matchAll(/<li\b[^>]*>/g)].map(
			(m) => m[0]
		);
		expect(lines[0]).toContain('text-amber');
		expect(lines[0]).toContain('data-as-of');
		expect(lines[1]).not.toMatch(/text-amber|data-as-of/);
		expect(section(body, 'data-where-it-runs')).toMatch(
			/<li[^>]*data-as-of[^>]*>(?:<!--[^>]*-->)?<svg[^>]*lucide-clock[^>]*aria-hidden="true"/
		);
	});

	test('software that runs nowhere says so, with when it last ran', () => {
		const stopped = {
			...DETAIL,
			deployment: { copies: 0, clusters: 0, last_deployed_at: '2026-11-25T12:00:00Z' },
			locations: [location('old', 0, '2026-11-25T12:00:00Z')]
		};
		const body = softwareView(auditor, { ...reported, detail: stopped });
		expect(where(body)).toBe(
			'Where it runs Not seen running in any connected cluster. Last deployed 12 days ago'
		);
		expect(text(info(body))).toContain('Runs in Not deployed Copies 0 Built');
		const never = { ...stopped, deployment: { copies: 0, clusters: 0 }, locations: [] };
		expect(where(softwareView(auditor, { ...reported, detail: never }))).toMatch(/Never deployed$/);
		// A package cannot run: once an agent reports it is not deployed, never "no agent".
		const pkg = { ...DETAIL, type: 'package' as const };
		const forPackage = softwareView(auditor, { ...reported, detail: pkg });
		expect(where(forPackage)).toBe('Where it runs Not seen running in any connected cluster.');
		expect(text(info(forPackage))).toContain('Runs in Not deployed Copies 0 Built');
		// An image's detail read before the first report has no `deployment`: it stays unknown.
		const cached = softwareView(auditor, { ...reported, detail: DETAIL });
		expect(where(cached)).toBe(
			'Where it runs No cluster agent connected — where it runs is unknown'
		);
		expect(text(info(cached))).toContain('Runs in Unknown Copies Unknown Built');
	});
});

test('the Findings cell has one Review, for its first finding that is not reviewed yet, else its first; none for an auditor (Story 5.4)', () => {
	const review = (list: FindingList, user: User = { username: 'ana', role: 'analyst' }) => {
		const body = softwareView(user, { tab: 'overview', parts: { 'first-issues': list } });
		return [...body.matchAll(/<a [^>]*href="([^"]*)"[^>]*data-review[=" >]/g)].map(
			([, href]) => href
		);
	};
	const items = THREE_ISSUES.items.map((issue, at) => ({
		...issue,
		id: `r${at}`,
		triage_status: at === 1 ? ('untriaged' as const) : ('mitigated' as const)
	}));
	// Save and next then walks what is not reviewed yet, not every issue of the fleet.
	expect(review({ ...THREE_ISSUES, items })).toEqual(['/findings?issue=r1']);
	const reviewed = items.map((issue) => ({ ...issue, triage_status: 'accepted' as const }));
	expect(review({ ...THREE_ISSUES, items: reviewed })).toEqual([
		'/findings?review=all&amp;issue=r0'
	]);
	expect(review({ ...THREE_ISSUES, items }, auditor)).toEqual([]);
});
