// Stories 1.6, 1.7, 1.9, 2.2, 2.9, 2.11, 3.2, 4.6, 4.10 and 5.5 (UX-DR5, UX-DR31, UX-DR32, UX-DR36): every surface renders for an auditor, an analyst and an
// admin with the same controls except the gated actions, none disabled, and one lime action at most. Each surface's own tests live beside it (DW-58).
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import { controls, text } from '$lib/design/rendered';
import { issuesKey, parseFilters } from '$lib/issues/filters';
import { needsAttentionKey, type FindingList } from '$lib/issues/issues';
import { postureKey, type Posture } from '$lib/posture/posture';
import { limeFills } from '$lib/theme/lime';
import { preferencesKey } from '$lib/theme/preferences';
import Harness from './query-harness.svelte';
import Home from './+page.svelte';
import Software from './software/+page.svelte';
import Issues from './findings/+page.svelte';
import Exposure from './exposure/+page.svelte';
import AuditTrail from './reports/audit-trail/+page.svelte';
import Help from './help/+page.svelte';
import SettingsLayout from './settings/+layout.svelte';
import SettingsIndex from './settings/+page.svelte';
import SettingsError from './settings/+error.svelte';
import EmptyPanel from './settings/[panel]/+page.svelte';
import Personal from './settings/personal/+page.svelte';
import Access from './settings/access/+page.svelte';
import Connections from './settings/connections/+page.svelte';
import Sources from './settings/sources/+page.svelte';
import Policy from './settings/policy/+page.svelte';
import { policyKey } from './settings/policy/policy';
import { connectionsPageKey } from './settings/connections/connections';
import { PANELS } from './settings/panels';
import type { AuthConfig } from './settings/access/config';
import { clock } from '$lib/software/deployment';
import { artifactsKey, bandConnectionsKey } from '$lib/software/software';
import { answer, counts, page } from './home-fixtures';
import { FAILING, ISSUES, seed } from './software/software-fixtures';
import { ENTRY_WORDS, KIND_WORDS } from '$lib/messages/trail';
import { KINDS } from '$lib/trail/filters';
import { entriesKey, entryKey, timeWords, verificationKey } from '$lib/trail/trail';
import { PAYMENTS, entry, listOf } from '$lib/trail/trail-fixtures';

const config: AuthConfig = {
	bootstrap_admin: { username: 'admin' },
	session: { idle_timeout_seconds: 3_600, max_lifetime_seconds: 43_200 },
	sign_in_limits: {
		username_failures: 5,
		username_window_seconds: 900,
		username_block_seconds: 900,
		address_attempts: 20,
		address_window_seconds: 900
	},
	oidc: null
};

type Case = {
	name: string;
	page: Component<{ data: unknown }>;
	title: string;
	summary: string;
	/** Every control below admin: a new control fails here until it is listed (and gated if it mutates). */
	controls: string[];
	/** An admin's controls when they differ: the add, edit and delete actions (AC 5). */
	adminControls?: string[];
	/** An analyst's controls when they differ from an auditor's: the analyst writes (O4). */
	analystControls?: string[];
	data?: (user: User) => unknown;
	panel?: string;
	/** Seeds the page's own queries after the shared ones. */
	seed?: (client: QueryClient) => void;
};

const asPage = (component: unknown) => component as Component<{ data: unknown }>;
const PANEL_LINKS = PANELS.map((panel) => `a:${panel.label}`);
const settings = (
	name: string,
	page: unknown,
	panel?: string,
	data?: Case['data'],
	controls: string[] = []
): Case => ({
	name,
	page: asPage(page),
	title: 'Settings',
	summary: 'How Armoury is set up, and your own preferences.',
	// An open panel has the stacked layout's Back button (hidden from 1024px up).
	controls: [...PANEL_LINKS, ...(panel ? ['button:Back'] : []), ...controls],
	panel,
	data
});
const empty = (title: string, page: unknown, summary = 'Nothing here yet.'): Case => ({
	name: title,
	page: asPage(page),
	title,
	summary,
	controls: []
});

const SOFTWARE_ROWS = [
	'a:payments-api 3.4.1 ghcr.io 2 findings',
	'a:billing 2.0.0 Reading packages · step 1 of 2 Not checked yet',
	'a:legacy-ftp 1.0.0 registry.acme.internal No findings',
	'a:left-pad 1.0.0 registry.npmjs.org No packages found'
];
const SOFTWARE_TABS = [
	'a:Overview',
	'a:Findings 2',
	'a:Packages 214',
	'a:Audit trail',
	'button:Copy'
];
// Story 5.2: each issue of the software opens in Findings.
const SOFTWARE_ISSUE = 'a:log4j-core 2.14.1 Critical · CVE-2021-44228 Not reviewed yet';
/** Software with its list and first detail loaded; `band` holds the error band's controls below admin. */
function software(name: string, band?: string[]): Case {
	const asOf = `As of ${clock(FAILING.last_success_at ?? '')} · registry.acme.internal`;
	const rows = band
		? SOFTWARE_ROWS.map((row) => row.replace('registry.acme.internal', asOf))
		: SOFTWARE_ROWS;
	return {
		name,
		page: asPage(Software),
		title: 'Software',
		summary: '4 pieces of software.',
		data: (user) => ({ user, software: null, tab: 'overview' }),
		seed: (client) => seed(client, { connections: band ? [FAILING] : [] }),
		controls: [...(band ?? []), ...rows, ...SOFTWARE_TABS, SOFTWARE_ISSUE],
		analystControls: [
			...(band ? ['button:Try again', ...band] : []),
			...rows,
			...SOFTWARE_TABS,
			'button:Check again',
			SOFTWARE_ISSUE,
			'a:Review'
		],
		adminControls: [
			...(band ? ['button:Try again', ...band] : []),
			...rows,
			'a:Add software',
			...SOFTWARE_TABS,
			'button:Check again',
			SOFTWARE_ISSUE,
			'a:Review'
		]
	};
}

const ISSUES_CONTROLS = [
	'button:All 1',
	'button:Vulnerabilities 1',
	'button:Licences 0',
	'select:Needs attention 1 Not reviewed yet 1 Not impacted 0 Fix planned 0 Mitigated 0 Risk accepted 0 All statuses 1',
	'input:',
	'a:log4j-core 2.14.1 Critical · 3 places CVE-2021-44228 Not reviewed yet',
	'button:Review',
	'button:History',
	'a:See the map'
];
/** The review panel before an answer: the scope (Story 5.8), two options, "Why?" and the two actions. */
const REVIEW_PANEL = [
	'button:All 3 places',
	'button:Only this software',
	'input:',
	'input:',
	'textarea:',
	'button:Save and next ⌘↵',
	'button:Decide later'
];
const ENTRY = entry();
/** Reports → Audit trail with one entry, open or not: every role reads all of it, and nobody writes. */
const TYPES = `select:All types ${Object.values(ENTRY_WORDS).join(' ')}`;
const KIND_OPTIONS = KINDS.map((kind) => KIND_WORDS[kind]).join(' ');
function reports(name: string, open: boolean): Case {
	const row = `a:Checked for findings · payments-api 3.4.1 ${PAYMENTS} armoury · ${timeWords(ENTRY.recorded_at)} scan. completed`;
	return {
		name,
		page: asPage(AuditTrail),
		title: 'Reports',
		summary: 'The record of every check, data update and decision.',
		data: () => ({ filters: {}, entry: open ? ENTRY.id : null }),
		seed: (client) => {
			client.setQueryData(entriesKey({}), listOf([ENTRY]));
			client.setQueryData(entryKey(ENTRY.id), { entry: ENTRY, content: '{}' });
			client.setQueryData(verificationKey, {
				status: 'broken',
				entries: 1,
				uncovered_entries: 1,
				first_broken: { id: ENTRY.id, seq: 12, reason: 'its hash differs' }
			});
		},
		controls: [
			TYPES,
			`select:All subjects ${KIND_OPTIONS}`,
			'input:',
			'input:',
			row,
			...(open ? ['button:Back', 'a:Show only this subject', 'button:Copy'] : []),
			'a:Open entry 12'
		]
	};
}
const DEFAULT_FILTERS = parseFilters(new URLSearchParams());
const ONE_ISSUE: FindingList = {
	items: ISSUES.items,
	page: page(
		1,
		counts({
			groups: { licence: 0, critical: 1, high: 0, medium: 0, low: 0, negligible: 0, unrated: 0 },
			statuses: { untriaged: 1, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 },
			open: 1,
			needs_attention: 1
		})
	)
};

const CASES: Case[] = [
	{
		...empty('Home', Home, 'No sources are connected yet.'),
		data: (user) => ({ user }),
		adminControls: ['a:Connect a registry', 'button:Install a cluster agent']
	},
	{
		// No rows: no pager and no detail; Add software stays for an admin.
		...empty('Software', Software, 'No software found yet.'),
		data: (user) => ({ user, software: null, tab: 'overview' }),
		seed: (client) => {
			client.setQueryData(artifactsKey(), { items: [], page: { total: 0 } });
			client.setQueryData(bandConnectionsKey, []);
		},
		adminControls: ['a:Add software']
	},
	software('Software, loaded'),
	software('Software, a registry unreachable', ['a:Open connection settings']),
	{
		// Nothing is checked, so there is no filter, list or zero.
		...empty('Findings', Issues, 'No sources are connected yet.'),
		data: (user) => ({ user, filters: DEFAULT_FILTERS, issue: null })
	},
	{
		...empty('Findings', Issues, '1 needs attention today. 1 not reviewed yet.'),
		name: 'Findings, loaded',
		data: (user) => ({ user, filters: DEFAULT_FILTERS, issue: null }),
		seed: (client) => {
			client.setQueryData(postureKey, answer({ in_scope: 1, sbomd: 1, scanned: 1 }));
			client.setQueryData(needsAttentionKey, ONE_ISSUE);
			client.setQueryData(issuesKey(DEFAULT_FILTERS), ONE_ISSUE);
		},
		controls: ISSUES_CONTROLS,
		analystControls: [...ISSUES_CONTROLS, ...REVIEW_PANEL],
		adminControls: [...ISSUES_CONTROLS, ...REVIEW_PANEL]
	},
	empty('Exposure', Exposure),
	reports('Reports → Audit trail, a broken chain', false),
	reports('Reports → Audit trail, an entry open', true),
	empty('Help', Help, 'Help is coming.'),
	settings('Settings', SettingsIndex),
	{
		// An admin imports a feed bundle; an analyst and an admin a vendor's document (Story 5.7).
		...settings('Settings → Sources', Sources, 'sources', (user) => ({ user })),
		analystControls: [...PANEL_LINKS, 'button:Back', 'input:', 'button:Import'],
		adminControls: [
			...PANEL_LINKS,
			'button:Back',
			'input:',
			'button:Import',
			'input:',
			'button:Import'
		]
	},
	{
		// No signer yet: an admin gets both add forms, each saved at once.
		...settings('Settings → Policy', Policy, 'policy', (user) => ({ user })),
		seed: (client) =>
			client.setQueryData(policyKey, { version: 0, source: 'settings', signers: [] }),
		adminControls: [
			...PANEL_LINKS,
			'button:Back',
			'textarea:',
			'button:Add',
			'input:',
			'input:',
			'button:Add'
		]
	},
	...['signals'].map((slug) => {
		const label = PANELS.find((panel) => panel.slug === slug)?.label;
		return settings(`Settings → ${label}`, EmptyPanel, slug, () => ({ label }));
	}),
	settings('Settings → Personal', Personal, 'personal', (user) => ({ user }), [
		'button:Light',
		'button:Dark',
		'button:On',
		'button:Off'
	]),
	settings('Settings → Access', Access, 'access'),
	{
		...settings('Settings → Connections', Connections, 'connections', (user) => ({ user })),
		adminControls: [
			...PANEL_LINKS,
			'button:Back',
			'button:Add a connection',
			'button:Add a cluster'
		]
	}
];

/** The posture of an instance with no connection yet. */
const NOTHING_CONNECTED: Posture = {
	as_of: '2026-12-07T12:00:00Z',
	connections: 0,
	checking: { active: false },
	gaps: [],
	issues_trend: [],
	provenance: {
		sources: [],
		coverage: {
			in_scope: 0,
			sbomd: 0,
			scanned: 0,
			failed: 0,
			unsupported: 0,
			no_database: 0,
			waiting: 0
		},
		freshness: [],
		caveats: []
	}
};

/** Server-renders one case for a user, with the preferences and auth configuration in the cache. */
function renderCase(item: Case, user: User, authConfig: AuthConfig = config) {
	const client = new QueryClient();
	client.setQueryData(preferencesKey(user.username), { theme: 'dark', single_key_shortcuts: true });
	client.setQueryData(['auth-config'], authConfig);
	client.setQueryData(connectionsPageKey(), { items: [], page: { total: 0 } });
	client.setQueryData(postureKey, NOTHING_CONNECTED);
	item.seed?.(client);
	return render(Harness, {
		props: {
			client,
			page: item.page,
			data: item.data?.(user) ?? {},
			layout: item.title === 'Settings' ? asLayout(SettingsLayout) : undefined,
			layoutData: { panel: item.panel ?? null, open: item.panel !== undefined }
		}
	});
}
const asLayout = (component: unknown) =>
	component as Component<{ data: unknown; children: () => unknown }>;

const auditor: User = { username: 'ada', role: 'auditor' };
const analyst: User = { username: 'ada', role: 'analyst' };
const admin: User = { username: 'ada', role: 'admin' };

describe.each(CASES)('$name', (item) => {
	test('the title equals the nav label, with one summary line and the tab title', () => {
		const { body, head } = renderCase(item, admin);
		const titles = [...body.matchAll(/<h1\b[^>]*>([\s\S]*?)<\/h1>/g)].map((match) =>
			text(match[1])
		);
		expect(titles).toEqual([item.title]);
		const summaries = [...body.matchAll(/<p\b[^>]*data-summary[^>]*>([\s\S]*?)<\/p>/g)];
		expect(summaries.map((match) => text(match[1]))).toEqual([item.summary]);
		expect(head).toContain(`<title>${item.title} · Armoury</title>`);
		expect(body).not.toMatch(/<header\b/);
	});

	test('an auditor gets the listed controls, an analyst and an admin also their own, none disabled', () => {
		const forAuditor = renderCase(item, auditor).body;
		expect(controls(forAuditor)).toEqual(item.controls);
		expect(controls(renderCase(item, analyst).body)).toEqual(item.analystControls ?? item.controls);
		expect(controls(renderCase(item, admin).body)).toEqual(item.adminControls ?? item.controls);
		expect(forAuditor).not.toMatch(/\s(disabled|aria-disabled)(=|\s|>)/);
	});

	// An error band's Try again is the one lime action while it shows: a case with a band and a lime primary fails here.
	test('the view has one lime action at most', () => {
		for (const user of [auditor, analyst, admin]) {
			expect(limeFills(renderCase(item, user).body)).toBeLessThanOrEqual(1);
		}
	});
});

// The lime count runs only on rendered views, so every (app) page and error page must be one of them.
test('every (app) page and error page is a counted case', () => {
	const views = import.meta.glob('./**/+{page,error}.svelte', { eager: true, import: 'default' });
	const counted = new Set<unknown>([...CASES.map((item) => item.page), SettingsError]);
	const missing = Object.keys(views).filter((path) => !counted.has(views[path]));
	expect(Object.keys(views)).toHaveLength(14);
	expect(missing).toEqual([]);
});
