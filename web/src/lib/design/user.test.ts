// Story 1.6 (UX-DR43): the avatar initials and role label of the user menu.
import { expect, test } from 'vitest';
import { initials, roleLabel } from './user';

test.each([
	['admin', 'A'],
	['Tom Reid', 'TR'],
	['tom.reid', 'TR'],
	['ada_lovelace-byron', 'AL'],
	['élodie@example.org', 'ÉE'],
	['', '?']
])('the initials of %j are %j', (username, expected) => {
	expect(initials(username)).toBe(expected);
});

test('roles are plain labels', () => {
	expect(roleLabel('auditor')).toBe('Auditor');
	expect(roleLabel('admin')).toBe('Admin');
});
