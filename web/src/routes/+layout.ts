// The control plane serves a static SPA, so pages render only in the browser; every page but sign-in needs a session.
import { redirect } from '@sveltejs/kit';
import { currentUser } from '$lib/auth/session';
import { loadPreferences } from '$lib/theme/preferences';
import type { LayoutLoad } from './$types';

export const ssr = false;

const SIGN_IN = '/sign-in';

export const load: LayoutLoad = async ({ fetch, url }) => {
	const user = await currentUser(fetch);
	if (!user && url.pathname !== SIGN_IN) redirect(307, SIGN_IN);
	if (user && url.pathname === SIGN_IN) redirect(307, '/');
	// NOTE: a failed read must not block the app on a display preference; the layout keeps the current theme.
	const preferences = user
		? await loadPreferences(fetch).catch((error: unknown) => {
				console.error('the preferences could not be read; the theme stays as it is', error);
				return null;
			})
		: null;
	return { user, preferences };
};
