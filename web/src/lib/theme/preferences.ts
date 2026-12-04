// Preferences client: the signed-in user's theme and shortcut switch, stored only on the server, and the theme class on <html>.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';

export type Preferences = components['schemas']['Preferences'];
export type Theme = components['schemas']['Theme'];
type Fetch = typeof fetch;

const PATH = '/api/v1/me/preferences';

// `fetch` is the load function's own in loaders, the browser's elsewhere.
const api = (fetch: Fetch = globalThis.fetch) =>
	createClient<paths>({ fetch: (request) => fetch(request) });

/** The user's preferences (the server gives the defaults to a new user); null without a session. */
export async function loadPreferences(fetch: Fetch): Promise<Preferences | null> {
	const { data, response } = await api(fetch).GET(PATH);
	if (data) return data;
	if (response.status === 401) return null;
	throw new Error(`GET ${PATH} answered ${response.status}`);
}

/** Replaces both preferences on the server, then applies the stored theme without a reload. */
export async function savePreferences(preferences: Preferences): Promise<Preferences> {
	const { data, response } = await api().PUT(PATH, { body: preferences });
	if (!data) throw new Error(`PUT ${PATH} answered ${response.status}`);
	applyTheme(data.theme);
	return data;
}

/** Dark is the `dark` class on <html>; the OS colour scheme is never read (UX-DR4). */
export function applyTheme(theme: Theme, root: Element = document.documentElement): void {
	root.classList.toggle('dark', theme === 'dark');
}
