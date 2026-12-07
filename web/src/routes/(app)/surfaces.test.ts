// Stories 1.6, 1.7, 1.9, 2.2 and 2.9 (UX-DR5, UX-DR31, UX-DR32, UX-DR36): every surface renders for an auditor and an admin with the
// same controls except the admin actions, none disabled, and one lime action at most. Each surface's own tests live beside it (DW-58).
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import { controls, text } from '$lib/design/rendered';
import { postureKey, type Posture } from '$lib/posture/posture';
import { limeFills } from '$lib/theme/lime';
import { preferencesKey } from '$lib/theme/preferences';
import Harness from './query-harness.svelte';
import Home from './+page.svelte';
import Software from './software/+page.svelte';
import Issues from './issues/+page.svelte';
import Exposure from './exposure/+page.svelte';
import Reports from './reports/+page.svelte';
import Help from './help/+page.svelte';
import SettingsLayout from './settings/+layout.svelte';
import SettingsIndex from './settings/+page.svelte';
import SettingsError from './settings/+error.svelte';
import EmptyPanel from './settings/[panel]/+page.svelte';
import Personal from './settings/personal/+page.svelte';
import Access from './settings/access/+page.svelte';
import Connections from './settings/connections/+page.svelte';
import { connectionsKey } from './settings/connections/connections';
import { PANELS } from './settings/panels';
import type { AuthConfig } from './settings/access/config';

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
	data?: (user: User) => unknown;
	panel?: string;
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

const CASES: Case[] = [
	{
		...empty('Home', Home, 'No sources are connected yet.'),
		data: (user) => ({ user }),
		adminControls: ['a:Connect a registry']
	},
	empty('Software', Software),
	empty('Issues', Issues),
	empty('Exposure', Exposure),
	empty('Reports', Reports),
	empty('Help', Help, 'Help is coming.'),
	settings('Settings', SettingsIndex),
	...['sources', 'policy', 'signals'].map((slug) => {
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
		adminControls: [...PANEL_LINKS, 'button:Back', 'button:Add a connection']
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
	client.setQueryData(connectionsKey, []);
	client.setQueryData(postureKey, NOTHING_CONNECTED);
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

	test('an auditor gets the listed controls, an admin also the admin ones, none disabled', () => {
		const forAuditor = renderCase(item, auditor).body;
		expect(controls(forAuditor)).toEqual(item.controls);
		expect(controls(renderCase(item, admin).body)).toEqual(item.adminControls ?? item.controls);
		expect(forAuditor).not.toMatch(/\s(disabled|aria-disabled)(=|\s|>)/);
	});

	// An error band's Try again is the one lime action while it shows: a case with a band and a lime primary fails here.
	test('the view has one lime action at most', () => {
		for (const user of [auditor, admin]) {
			expect(limeFills(renderCase(item, user).body)).toBeLessThanOrEqual(1);
		}
	});
});

// The lime count runs only on rendered views, so every (app) page and error page must be one of them.
test('every (app) page and error page is a counted case', () => {
	const views = import.meta.glob('./**/+{page,error}.svelte', { eager: true, import: 'default' });
	const counted = new Set<unknown>([...CASES.map((item) => item.page), SettingsError]);
	const missing = Object.keys(views).filter((path) => !counted.has(views[path]));
	expect(Object.keys(views)).toHaveLength(12);
	expect(missing).toEqual([]);
});
