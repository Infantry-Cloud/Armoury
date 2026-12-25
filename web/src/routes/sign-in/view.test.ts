// Story 1.9 (UX-DR36): the sign-in view has one lime action, Sign in, with SSO on or off, and warns on an insecure origin (item 117).
import { render } from 'svelte/server';
import { expect, test, vi } from 'vitest';
import { signIn as words } from '$lib/messages/catalogue';
import { limeFills } from '$lib/theme/lime';
import SignIn from './+page.svelte';

// The page reads the URL and the secure context at its top level.
vi.mock('$app/state', () => ({ page: { url: new URL('http://localhost/sign-in') } }));

test.each([
	[true, 0],
	[false, 1]
])(
	'a page that is a secure context (%s) shows the insecure-origin warning %i times',
	(secure, times) => {
		vi.stubGlobal('window', { isSecureContext: secure });
		try {
			const { body } = render(SignIn, { props: { data: { oidc: false, user: null } } });
			// The browser drops the Secure cookie there, so the reader must know before the first try.
			expect(body.split(words.insecure)).toHaveLength(times + 1);
			expect(body.match(/<p role="alert"/g) ?? []).toHaveLength(times);
		} finally {
			vi.unstubAllGlobals();
		}
	}
);

test.each([false, true])('sign-in has one lime action, with SSO %s', (oidc) => {
	vi.stubGlobal('window', { isSecureContext: true });
	try {
		const { body } = render(SignIn, { props: { data: { oidc, user: null } } });
		expect(limeFills(body)).toBe(1);
	} finally {
		vi.unstubAllGlobals();
	}
});
