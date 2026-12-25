// Session client: sign in, sign out, the current user and the sign-in options. The session cookie is httpOnly, so no token passes through here.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { NO_ANSWER } from '$lib/envelope';
import { signIn as words } from '$lib/messages/catalogue';

export type User = components['schemas']['User'];
type Fetch = typeof fetch;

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
			return (await currentUser(globalThis.fetch)) ? { user: data } : { error: words.noCookie };
		}
		// A proxy or a bare error can answer with text, which openapi-fetch gives as a string.
		const message = typeof error === 'object' ? error?.error?.message : undefined;
		return { error: message || (response.status === 400 ? words.invalidBody : words.serverFailed) };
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

/** Signs out and forgets every answer: the next user of this browser must not see this user's data. */
export async function leave(cache: { clear: () => void }): Promise<void> {
	await signOut();
	cache.clear();
}

/** The sign-in methods of this instance: the bootstrap admin always, OIDC when configured. */
export async function signInOptions(fetch: Fetch): Promise<{ oidc: boolean }> {
	const { data, response } = await api(fetch).GET('/api/v1/instance');
	if (!data) throw new Error(`GET /api/v1/instance answered ${response.status}`);
	return { oidc: data.oidc_sign_in };
}

/** The message for an OIDC sign-in error code; null for no code or an unknown one. */
export function signInErrorMessage(code: string | null): string | null {
	// The `?error=` query is attacker-controlled, so only the catalogue's known codes are shown.
	const known = words.oidcErrors;
	return code !== null && Object.hasOwn(known, code) ? known[code] : null;
}
