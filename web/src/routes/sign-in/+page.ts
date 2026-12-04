// Sign-in page loader: offers SSO only when the instance has OIDC configured.
import { signInOptions } from '$lib/auth/session';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	try {
		return await signInOptions(fetch);
	} catch {
		// The bootstrap sign-in must stay usable when the instance settings cannot be read.
		return { oidc: false };
	}
};
