// Session client: sign in, sign out, the current user and the sign-in options. The session cookie is httpOnly, so no token passes through here.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';

export type User = components['schemas']['User'];
type Fetch = typeof fetch;

const NO_ANSWER = 'The server did not answer. Try again.';
const INVALID_BODY = 'Enter a username and a password.';
const SERVER_FAILED = 'The server could not sign you in. Try again.';
const NO_COOKIE =
	'Your browser did not keep the sign-in cookie. Open Armoury over HTTPS or on localhost, and allow its cookies.';

// `fetch` is the load function's own in loaders, the browser's elsewhere.
const api = (fetch: Fetch = globalThis.fetch) =>
	createClient<paths>({ fetch: (request) => fetch(request) });

/** The signed-in user, or null without a valid session. */
export async function currentUser(fetch: Fetch): Promise<User | null> {
	const { data, response } = await api(fetch).GET('/api/v1/me');
	if (data) return data;
	if (response.status === 401) return null;
	throw new Error(`GET /api/v1/me answered ${response.status}`);
}

/** Signs in; the error is the server's message, the same for every wrong credential. */
export async function signIn(
	username: string,
	password: string
): Promise<{ user: User } | { error: string }> {
	try {
		const { data, error, response } = await api().POST('/api/v1/sessions', {
			body: { username, password }
		});
		if (data) {
			// NOTE: a browser can drop the Secure cookie (plain http, blocked cookies); without this check the guard returns the user to the form with no message.
			return (await currentUser(globalThis.fetch)) ? { user: data } : { error: NO_COOKIE };
		}
		// A proxy or a bare error can answer with text, which openapi-fetch gives as a string.
		const message = typeof error === 'object' ? error?.error?.message : undefined;
		return { error: message || (response.status === 400 ? INVALID_BODY : SERVER_FAILED) };
	} catch {
		return { error: NO_ANSWER };
	}
}

/** Ends the session on the server, which clears the cookie. */
export async function signOut(): Promise<void> {
	const { response } = await api().DELETE('/api/v1/sessions/current');
	// 401: the session had already ended.
	if (!response.ok && response.status !== 401) {
		throw new Error(`DELETE /api/v1/sessions/current answered ${response.status}`);
	}
}

/** The sign-in methods of this instance: the bootstrap admin always, OIDC when configured. */
export async function signInOptions(fetch: Fetch): Promise<{ oidc: boolean }> {
	const { data, response } = await api(fetch).GET('/api/v1/instance');
	if (!data) throw new Error(`GET /api/v1/instance answered ${response.status}`);
	return { oidc: data.oidc_sign_in };
}

// The `?error=` codes of an OIDC callback; the query is attacker-controlled, so only these are shown.
const OIDC_ERRORS: Record<string, string> = {
	no_role:
		'Your account has no Armoury role. Ask an administrator to add you to a group that maps to a role.',
	idp_unavailable: 'The identity provider did not answer. Try again, or sign in with a password.',
	oidc_failed: 'The single sign-on could not be completed. Try again.'
};

/** The message for an OIDC sign-in error code; null for no code or an unknown one. */
export function signInErrorMessage(code: string | null): string | null {
	return code !== null && Object.hasOwn(OIDC_ERRORS, code) ? OIDC_ERRORS[code] : null;
}
