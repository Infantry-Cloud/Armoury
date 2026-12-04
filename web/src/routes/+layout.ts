// The control plane serves a static SPA, so pages render only in the browser; every page but sign-in needs a session.
import { redirect } from '@sveltejs/kit';
import { currentUser } from '$lib/auth/session';
import type { LayoutLoad } from './$types';

export const ssr = false;

const SIGN_IN = '/sign-in';

export const load: LayoutLoad = async ({ fetch, url }) => {
	const user = await currentUser(fetch);
	if (!user && url.pathname !== SIGN_IN) redirect(307, SIGN_IN);
	if (user && url.pathname === SIGN_IN) redirect(307, '/');
	return { user };
};
