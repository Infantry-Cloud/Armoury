// The signed-in user as the user menu shows them: avatar initials and the role in words.
import type { User } from '$lib/auth/session';

const ROLE_LABELS: Record<User['role'], string> = {
	admin: 'Admin',
	analyst: 'Analyst',
	auditor: 'Auditor'
};

/** Up to two initials from the words of a username ("tom.reid" is "TR", "admin" is "A"). */
export function initials(username: string): string {
	const words = username.split(/[\s._@-]+/).filter(Boolean);
	const letters = words.slice(0, 2).map((word) => Array.from(word)[0]);
	return letters.join('').toLocaleUpperCase() || '?';
}

/** The role as a plain label. */
export const roleLabel = (role: User['role']): string => ROLE_LABELS[role];
