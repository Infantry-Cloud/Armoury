// Stories 1.7 and 1.9 (UX-DR28, UX-DR7): Settings marks the open panel, Personal and Access show their settings, and an unknown panel is a 404.
import { QueryClient } from '@tanstack/svelte-query';
import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import { controls, text } from '$lib/design/rendered';
import { limeFills } from '$lib/theme/lime';
import { preferencesKey } from '$lib/theme/preferences';
import Harness from '../query-harness.svelte';
import SettingsLayout from './+layout.svelte';
import SettingsError from './+error.svelte';
import Personal from './personal/+page.svelte';
import Access from './access/+page.svelte';
import { PANELS, panelOf } from './panels';
import type { AuthConfig } from './access/config';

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

const admin: User = { username: 'ada', role: 'admin' };
const PANEL_LINKS = PANELS.map((panel) => `a:${panel.label}`);
const asComponent = <T extends Record<string, unknown>>(component: unknown) =>
	component as Component<T>;

/** Server-renders a Settings panel inside the layout, with the preferences and auth configuration cached. */
function panel(page: unknown, slug: string | null, authConfig: AuthConfig = config) {
	const client = new QueryClient();
	client.setQueryData(preferencesKey(admin.username), {
		theme: 'dark',
		single_key_shortcuts: true
	});
	client.setQueryData(['auth-config'], authConfig);
	return render(Harness, {
		props: {
			client,
			page: asComponent<{ data: unknown }>(page),
			data: { user: admin },
			layout: asComponent<{ data: unknown; children: () => unknown }>(SettingsLayout),
			layoutData: { panel: slug, open: true }
		}
	}).body;
}

test('Settings marks the open panel only, and an unknown or missing panel is none', () => {
	const body = panel(Access, 'access');
	const current = [...body.matchAll(/<a\b[^>]*aria-current="page"[^>]*>([\s\S]*?)<\/a>/g)];
	expect(current.map((match) => text(match[1]))).toEqual(['Access']);
	expect(PANELS.map((item) => item.label)).toEqual([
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
	const personal = panel(Personal, 'personal');
	expect(pressed(personal, 'Theme')).toEqual(['Light=false', 'Dark=true']);
	expect(pressed(personal, 'Single-key shortcuts')).toEqual(['On=true', 'Off=false']);
	const access = text(panel(Access, 'access'));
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
	const access = text(panel(Access, 'access', withOidc));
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
			page: asComponent<{ data: unknown }>(SettingsError),
			layout: asComponent<{ data: unknown; children: () => unknown }>(SettingsLayout),
			layoutData: { panel: null, open: true }
		}
	});
	expect(controls(body)).toEqual([...PANEL_LINKS, 'button:Back']);
	expect(text(body)).toContain('Not found There is no such settings panel.');
	expect(limeFills(body)).toBeLessThanOrEqual(1);
});

test('Personal lists the keyboard map under the shortcut switch', () => {
	const body = panel(Personal, 'personal');
	const after = text(body.slice(body.indexOf('aria-label="Single-key shortcuts"')));
	expect(after).toContain('Go to Home g h Software g s Findings g f');
	expect(after).toContain('Lists Next item J Previous item K Search the list /');
	expect(after).toContain(
		'Actions Search or jump to ⌘ K Save and next ⌘ ↵ Export this view x Keyboard shortcuts ? Close the palette Esc'
	);
});
