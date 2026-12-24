// Story 1.6 (UX-DR5): the active sidebar item mirrors the route.
import { expect, test } from 'vitest';
import { MAIN_NAV, SECONDARY_NAV, goActionId, isActive } from './nav';

test('the nav lists the surfaces in the DESIGN.md order', () => {
	expect(MAIN_NAV.map((item) => item.label)).toEqual([
		'Home',
		'Software',
		'Findings',
		'Exposure',
		'Reports'
	]);
	expect(SECONDARY_NAV.map((item) => item.label)).toEqual(['Settings', 'Help']);
});

test('Home is active only on /', () => {
	expect(isActive('/', '/')).toBe(true);
	expect(isActive('/', '/findings')).toBe(false);
});

test('an item is active on its path and below it, but not on a longer name', () => {
	expect(isActive('/settings', '/settings')).toBe(true);
	expect(isActive('/settings', '/settings/access')).toBe(true);
	expect(isActive('/settings', '/settingsx')).toBe(false);
	expect(isActive('/findings', '/settings')).toBe(false);
});

test('each nav item has its own g letter, as EXPERIENCE sets them', () => {
	const items = [...MAIN_NAV, ...SECONDARY_NAV];
	expect(items.map((item) => `${item.label} ${item.key}`)).toEqual([
		'Home h',
		'Software s',
		'Findings f',
		'Exposure e',
		'Reports r',
		'Settings t',
		'Help p'
	]);
	expect(new Set(items.map((item) => item.key)).size).toBe(items.length);
	expect(items.map((item) => goActionId(item.href))).toContain('go.home');
	expect(goActionId('/findings')).toBe('go.findings');
});
