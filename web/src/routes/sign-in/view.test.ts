// Story 1.9 (UX-DR36): the sign-in view has one lime action, Sign in, with SSO on or off.
import { render } from 'svelte/server';
import { expect, test, vi } from 'vitest';
import { limeFills } from '$lib/theme/lime';
import SignIn from './+page.svelte';

// The page reads the URL and the secure context at its top level.
vi.mock('$app/state', () => ({ page: { url: new URL('http://localhost/sign-in') } }));

test.each([false, true])('sign-in has one lime action, with SSO %s', (oidc) => {
	vi.stubGlobal('window', { isSecureContext: true });
	try {
		const { body } = render(SignIn, { props: { data: { oidc, user: null } } });
		expect(limeFills(body)).toBe(1);
	} finally {
		vi.unstubAllGlobals();
	}
});
