// Stories 1.6 and 1.8 (UX-DR5, UX-DR36): the sidebar marks one item for every role, shows the key hints after g, and a failed sign-out alert.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import type { User } from '$lib/auth/session';
import { limeFills } from '$lib/theme/lime';
import Sidebar from './Sidebar.svelte';
import { controls, text } from './rendered';

const auditor: User = { username: 'ada', role: 'auditor' };
const admin: User = { username: 'ada', role: 'admin' };

test.each([
	'/',
	'/software',
	'/findings',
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
	expect(hints.map((match) => text(match[3]))).toEqual(['h', 's', 'f', 'e', 'r', 't', 'p']);
	for (const match of hints) expect(match[1] + match[2]).toContain('aria-hidden="true"');
	// Each link keeps its name: the letter is in a hidden cap after the label.
	expect(controls(body)).toContain('a:Findings f');
	const quiet = render(Sidebar, { props: { ...props, keyHints: false } }).body;
	expect(quiet).not.toContain('data-key-hint');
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

// Story 2.10 (UX-DR22): the Findings item carries the Needs-attention count; none at 0 or while unknown.
test.each([
	[3, 'Findings, 3 need attention'],
	[1, 'Findings, 1 needs attention']
])('the Findings badge shows %i with the accessible name %j', (count, name) => {
	const props = { pathname: '/', user: admin, onSignOut: () => {}, needsAttention: count };
	const body = render(Sidebar, { props }).body;
	const issues = body.match(/<a href="\/findings"[^>]*>[\s\S]*?<\/a>/)?.[0] ?? '';
	expect(issues).toContain(`aria-label="${name}"`);
	const badge = issues.match(/<span class="([^"]*)" aria-hidden="true" data-badge="">([^<]*)</);
	expect(badge?.[2].trim()).toBe(String(count));
	// Split, as in guards.test.ts: the badge count is one of lime's agreed jobs.
	expect(badge?.[1]).toContain(`text-${'lime'}`);
	expect(body.match(/data-badge/g)).toHaveLength(1);
	// The badge is a count, not a fill: the active item stays the sidebar's one lime fill.
	expect(limeFills(body)).toBe(1);
});

test.each([0, undefined])('no badge when the count is %s', (count) => {
	const props = { pathname: '/', user: admin, onSignOut: () => {}, needsAttention: count };
	const body = render(Sidebar, { props }).body;
	expect(body).not.toContain('data-badge');
	expect(body).not.toContain('need attention');
});
