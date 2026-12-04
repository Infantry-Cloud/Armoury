// Story 1.6 (UX-DR5): the active sidebar item mirrors the route.
import { expect, test } from 'vitest';
import { MAIN_NAV, SECONDARY_NAV, isActive } from './nav';

test('the nav lists the surfaces in the DESIGN.md order', () => {
	expect(MAIN_NAV.map((item) => item.label)).toEqual([
		'Home',
		'Software',
		'Issues',
		'Exposure',
		'Reports'
	]);
	expect(SECONDARY_NAV.map((item) => item.label)).toEqual(['Settings', 'Help']);
});

test('Home is active only on /', () => {
	expect(isActive('/', '/')).toBe(true);
	expect(isActive('/', '/issues')).toBe(false);
});

test('an item is active on its path and below it, but not on a longer name', () => {
	expect(isActive('/settings', '/settings')).toBe(true);
	expect(isActive('/settings', '/settings/access')).toBe(true);
	expect(isActive('/settings', '/settingsx')).toBe(false);
	expect(isActive('/issues', '/settings')).toBe(false);
});
