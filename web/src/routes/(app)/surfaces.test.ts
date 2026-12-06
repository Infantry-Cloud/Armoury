// Stories 1.6, 1.7, 1.9 and 2.2 (UX-DR5, UX-DR31, UX-DR32, UX-DR35, UX-DR36, UX-DR37): every surface renders for an auditor and an
// admin with the same controls except the admin actions, none disabled, and one lime action at most; Loaded shows a skeleton or the message; the sidebar marks one item.
import { QueryClient } from '@tanstack/svelte-query';
import { createRawSnippet, type Component } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import Loaded from '$lib/design/Loaded.svelte';
import Sidebar from '$lib/design/Sidebar.svelte';
import Surface from '$lib/design/Surface.svelte';
import { ApiError, NO_ANSWER } from '$lib/envelope';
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
import { PANELS, panelOf } from './settings/panels';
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

/** Server-renders one case for a user, with the preferences and auth configuration in the cache. */
function renderCase(item: Case, user: User, authConfig: AuthConfig = config) {
	const client = new QueryClient();
	client.setQueryData(preferencesKey(user.username), { theme: 'dark', single_key_shortcuts: true });
	client.setQueryData(['auth-config'], authConfig);
	client.setQueryData(connectionsKey, []);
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

/** Each interactive element as its tag and text, without generated ids. */
function controls(html: string): string[] {
	const found = html.matchAll(/<(button|a|input|select|textarea)\b([^>]*)>(?:([\s\S]*?)<\/\1>)?/g);
	return [...found].map(([, tag, , inner = '']) => `${tag}:${text(inner)}`);
}
// NOTE: split on tags, not a regex replace: CodeQL flags that as incomplete HTML sanitisation.
const text = (html: string) =>
	html
		.split('<')
		.map((part, index) => {
			const end = part.indexOf('>');
			if (index === 0) return part;
			if (end < 0) return `<${part}`;
			return (part.startsWith('!--') ? '' : ' ') + part.slice(end + 1);
		})
		.join('')
		.replace(/\s+/g, ' ')
		.trim();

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

test('Settings marks the open panel only, and an unknown or missing panel is none', () => {
	const { body } = renderCase(CASES.find((item) => item.panel === 'access') as Case, admin);
	const current = [...body.matchAll(/<a\b[^>]*aria-current="page"[^>]*>([\s\S]*?)<\/a>/g)];
	expect(current.map((match) => text(match[1]))).toEqual(['Access']);
	expect(PANELS.map((panel) => panel.label)).toEqual([
		'Connections',
		'Sources',
		'Policy',
		'Access',
		'Signals',
		'Personal'
	]);
	expect(panelOf('/settings/access')?.slug).toBe('access');
	expect(panelOf('/settings')).toBeNull();
	expect(panelOf('/settings/nope')).toBeNull();
	expect(panelOf('/software/access')).toBeNull();
});

/** The label of each button in the group named `group`, with its aria-pressed value. */
function pressed(html: string, group: string): string[] {
	const start = html.indexOf(`aria-label="${group}"`);
	const end = html.indexOf('</div>', start);
	const buttons = html
		.slice(start, end)
		.matchAll(/<button\b[^>]*aria-pressed="(\w+)"[^>]*>([\s\S]*?)<\/button>/g);
	return [...buttons].map(([, state, inner]) => `${text(inner)}=${state}`);
}

test('Personal shows the stored theme and shortcut switch pressed; Access shows the admin and OIDC off', () => {
	const personal = renderCase(CASES.find((item) => item.panel === 'personal') as Case, admin);
	expect(pressed(personal.body, 'Theme')).toEqual(['Light=false', 'Dark=true']);
	expect(pressed(personal.body, 'Single-key shortcuts')).toEqual(['On=true', 'Off=false']);
	const access = text(
		renderCase(CASES.find((item) => item.panel === 'access') as Case, admin).body
	);
	expect(access).toContain('admin (bootstrap admin)');
	expect(access).toContain('Status Off');
	expect(access).toContain('Idle timeout 1 hour');
	expect(access).toContain(
		'Per username 5 failed sign-ins in 15 minutes block it for 15 minutes Per address 20 attempts in 15 minutes'
	);
});

test('Access with OIDC on shows each setting beside its own label and the sign-in limits exactly', () => {
	const withOidc: AuthConfig = {
		...config,
		sign_in_limits: {
			...config.sign_in_limits,
			username_window_seconds: 600,
			username_block_seconds: 1_800
		},
		oidc: {
			issuer: 'https://idp.example',
			client_id: 'armoury-client',
			redirect_url: 'https://armoury.example/api/v1/auth/oidc/callback',
			scopes: ['openid', 'profile'],
			username_claim: 'preferred_username',
			role_claim: 'groups',
			roles: { admin: ['secops-admins'], analyst: [], auditor: ['auditors'] }
		}
	};
	const access = text(
		renderCase(CASES.find((item) => item.panel === 'access') as Case, admin, withOidc).body
	);
	for (const row of [
		'Issuer https://idp.example',
		'Client ID armoury-client',
		'Redirect URL https://armoury.example/api/v1/auth/oidc/callback',
		'Scopes openid profile',
		'Username claim preferred_username',
		'Role claim groups',
		'Per username 5 failed sign-ins in 10 minutes block it for 30 minutes',
		'Auditor OIDC users whose groups claim has auditors'
	]) {
		expect(access).toContain(row);
	}
	expect(access).not.toContain('Status Off');
});

test('an unknown Settings panel is a 404 inside the panel list', () => {
	const { body } = render(Harness, {
		props: {
			client: new QueryClient(),
			page: asPage(SettingsError),
			layout: asLayout(SettingsLayout),
			layoutData: { panel: null, open: true }
		}
	});
	expect(controls(body)).toEqual([...PANEL_LINKS, 'button:Back']);
	expect(text(body)).toContain('Not found There is no such settings panel.');
	expect(limeFills(body)).toBeLessThanOrEqual(1);
});

describe('Loaded', () => {
	const skeleton = createRawSnippet(() => ({ render: () => '<div data-slot="skeleton"></div>' }));
	const children = createRawSnippet((data: () => unknown) => ({
		render: () => `<p>${String(data())}</p>`
	}));
	const loaded = (query: object) =>
		render(Loaded, {
			props: { query, skeleton, children } as unknown as Parameters<typeof Loaded>[1]
		}).body;

	test('a cold load shows the skeleton and no spinner', () => {
		const body = loaded({ isPending: true, isError: false });
		expect(body).toContain('aria-busy="true"');
		expect(body).toContain('data-slot="skeleton"');
		expect(body).not.toContain('role="alert"');
	});

	test('a failure shows the envelope message with Try again, or the fallback words', () => {
		const error = new ApiError(500, 'Armoury cannot reach its database.', 'GET /x');
		const body = loaded({ isPending: false, isError: true, error, refetch: () => {} });
		expect(body).toContain('role="alert"');
		expect(text(body)).toContain('Armoury cannot reach its database. Try again');
		const offline = {
			isPending: false,
			isError: true,
			error: new TypeError('Failed to fetch'),
			data: undefined
		};
		expect(text(loaded({ ...offline, refetch: () => {} }))).toContain(NO_ANSWER);
	});

	test('loaded data reaches the children', () => {
		expect(text(loaded({ isPending: false, isError: false, data: 'ready' }))).toBe('ready');
	});

	test('a failed background refetch keeps the loaded data on screen', () => {
		const error = new ApiError(500, 'Armoury cannot reach its database.', 'GET /x');
		const body = loaded({ isPending: false, isError: true, error, data: 'ready' });
		expect(text(body)).toBe('ready');
		expect(body).not.toContain('role="alert"');
	});
});

test.each([
	'/',
	'/software',
	'/issues',
	'/exposure',
	'/reports',
	'/settings',
	'/settings/access',
	'/help'
])('the sidebar marks exactly one item on %s, the same for every role', (pathname) => {
	const sidebar = (user: User) =>
		render(Sidebar, { props: { pathname, user, onSignOut: () => {} } }).body;
	const body = sidebar(auditor);
	expect(body.match(/aria-current="page"/g)).toHaveLength(1);
	// The active nav item is the sidebar's one lime fill.
	expect(limeFills(body)).toBe(1);
	// The user menu names the role; every control is otherwise the same.
	const unnamed = (html: string) => controls(html.replace(/\b(Admin|Auditor)\b/g, 'Role'));
	expect(unnamed(body)).toEqual(unnamed(sidebar(admin)));
	expect(body).not.toMatch(/\s(disabled|aria-disabled)(=|\s|>)/);
	expect(text(body)).toContain('Search or jump to… ⌘K');
});

// The server render has the full sidebar; the rail renders the same letter snippet (e2e checks it).
test('after g each nav item shows its letter, hidden from screen readers', () => {
	const props = { pathname: '/', user: admin, onSignOut: () => {}, keyHints: true };
	const body = render(Sidebar, { props }).body;
	const hints = [...body.matchAll(/<kbd\b([^>]*)data-key-hint([^>]*)>([\s\S]*?)<\/kbd>/g)];
	expect(hints.map((match) => text(match[3]))).toEqual(['h', 's', 'i', 'e', 'r', 't', 'p']);
	for (const match of hints) expect(match[1] + match[2]).toContain('aria-hidden="true"');
	// Each link keeps its name: the letter is in a hidden cap after the label.
	expect(controls(body)).toContain('a:Issues i');
	const quiet = render(Sidebar, { props: { ...props, keyHints: false } }).body;
	expect(quiet).not.toContain('data-key-hint');
});

test('Personal lists the keyboard map under the shortcut switch', () => {
	const body = renderCase(CASES.find((item) => item.panel === 'personal') as Case, admin).body;
	const after = text(body.slice(body.indexOf('aria-label="Single-key shortcuts"')));
	expect(after).toContain('Go to Home g h Software g s Issues g i');
	expect(after).toContain('Lists Next item J Previous item K Search the list /');
	expect(after).toContain(
		'Actions Search or jump to ⌘ K Save and next ⌘ ↵ Export this view x Keyboard shortcuts ? Close the palette Esc'
	);
});

test('Home with a connection says so, and an admin gets no Connect a registry link', () => {
	const client = new QueryClient();
	client.setQueryData(connectionsKey, [{ id: 'one' }]);
	const { body } = render(Harness, {
		props: { client, page: asPage(Home), data: { user: admin } }
	});
	const summaries = [...body.matchAll(/<p\b[^>]*data-summary[^>]*>([\s\S]*?)<\/p>/g)];
	expect(summaries.map((match) => text(match[1]))).toEqual(['Registries are connected.']);
	expect(body).not.toContain('Connect a registry');
});

test('Home claims nothing about sources while the list loads', () => {
	const { body } = render(Harness, {
		props: { client: new QueryClient(), page: asPage(Home), data: { user: admin } }
	});
	expect(body).not.toMatch(/data-summary/);
	expect(body).not.toContain('Connect a registry');
});

test('a failed sign-out shows an alert in the sidebar foot', () => {
	const props = {
		pathname: '/',
		user: admin,
		onSignOut: () => {},
		signOutError: 'Sign-out did not work.'
	};
	expect(render(Sidebar, { props }).body).toMatch(/role="alert"[\s\S]*Sign-out did not work\./);
});

describe('the stacked Surface below 1024px', () => {
	const list = createRawSnippet(() => ({
		render: () => '<nav><a href="/settings/access" aria-current="page">Access</a></nav>'
	}));
	const children = createRawSnippet(() => ({ render: () => '<p>Access panel</p>' }));
	const surface = (open: boolean) =>
		render(Surface, { props: { title: 'Settings', summary: 'Summary.', open, list, children } })
			.body;
	const classOf = (html: string, pattern: RegExp) => html.match(pattern)?.[1] ?? '';
	const listClass = (html: string) => classOf(html, /<section\b[^>]*class="([^"]*)"/);
	const detailClass = (html: string) => classOf(html, /<div\b[^>]*class="([^"]*)"[^>]*data-detail/);

	test('with an item open, only the detail and its Back button show', () => {
		const body = surface(true);
		expect(listClass(body)).toMatch(/\bmax-lg:hidden\b/);
		expect(detailClass(body)).not.toMatch(/\bmax-lg:hidden\b/);
		expect(controls(body)).toEqual(['a:Access', 'button:Back']);
		expect(body).toMatch(/<div class="[^"]*\blg:hidden\b[^"]*">\s*<button\b/);
		expect(body).toContain('aria-current="page"');
	});

	test('with nothing open, only the list shows and there is no Back button', () => {
		const body = surface(false);
		expect(listClass(body)).not.toMatch(/\bmax-lg:hidden\b/);
		expect(detailClass(body)).toMatch(/\bmax-lg:hidden\b/);
		expect(controls(body)).toEqual(['a:Access']);
	});
});
