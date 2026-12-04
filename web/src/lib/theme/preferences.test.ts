// Story 1.5: the preferences client loads, saves and applies the theme without a reload.
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import {
	applyTheme,
	loadPreferences,
	preferencesKey,
	savePreferences,
	themeFor
} from './preferences';

const ORIGIN = 'http://armoury.test';

// Node's Request needs an absolute URL; the browser resolves the client's relative paths itself.
class OriginRequest extends Request {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(typeof input === 'string' ? new URL(input, ORIGIN) : input, init);
	}
}

const json = (status: number, body: unknown) =>
	new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });

/** A stand-in for <html>: only its class list matters. */
function fakeRoot(...classes: string[]) {
	const names = new Set(classes);
	return {
		classList: {
			toggle: (name: string, on: boolean) => (on ? names.add(name) : names.delete(name), on),
			contains: (name: string) => names.has(name)
		}
	} as unknown as Element;
}

let answer: (request: Request) => Response;
const fetch = vi.fn(async (input: RequestInfo | URL) => answer(input as Request));

beforeEach(() => {
	fetch.mockClear();
	vi.stubGlobal('Request', OriginRequest);
	vi.stubGlobal('fetch', fetch);
});
afterEach(() => vi.unstubAllGlobals());

test('a new user gets the server defaults, and no session gives null', async () => {
	const defaults = { theme: 'light', single_key_shortcuts: true };
	answer = () => json(200, defaults);
	await expect(loadPreferences(fetch)).resolves.toEqual(defaults);
	expect(fetch.mock.lastCall?.[0]).toHaveProperty('url', `${ORIGIN}/api/v1/me/preferences`);

	answer = () => json(401, { error: { code: 'unauthenticated', message: 'Sign in.' } });
	await expect(loadPreferences(fetch)).resolves.toBeNull();
	answer = () => new Response('bad gateway', { status: 502 });
	await expect(loadPreferences(fetch)).rejects.toThrow('The server did not answer. Try again.');
});

test('saving puts both fields and switches the class with one request and no navigation', async () => {
	const root = fakeRoot();
	vi.stubGlobal('document', { documentElement: root });
	const dark = { theme: 'dark', single_key_shortcuts: false } as const;
	answer = () => json(200, dark);

	await expect(savePreferences(dark)).resolves.toEqual(dark);
	expect(root.classList.contains('dark')).toBe(true);
	expect(fetch).toHaveBeenCalledTimes(1);
	const request = fetch.mock.lastCall?.[0] as Request;
	expect(request.method).toBe('PUT');
	await expect(request.json()).resolves.toEqual(dark);

	answer = () => json(400, { error: { code: 'invalid_request', message: 'No.' } });
	// The envelope message reaches the inline error.
	await expect(savePreferences({ theme: 'light', single_key_shortcuts: true })).rejects.toThrow(
		'No.'
	);
	expect(root.classList.contains('dark')).toBe(true);
});

test('the theme is only the dark class on the root', () => {
	const root = fakeRoot('dark', 'other');
	applyTheme('light', root);
	expect(root.classList.contains('dark')).toBe(false);
	expect(root.classList.contains('other')).toBe(true);
	applyTheme('dark', root);
	expect(root.classList.contains('dark')).toBe(true);
});

test('the theme to apply: Light when signed out, the stored theme, or keep the page while unknown', () => {
	const dark = { theme: 'dark', single_key_shortcuts: true } as const;
	expect(themeFor(false, dark)).toBe('light');
	expect(themeFor(true, dark)).toBe('dark');
	expect(themeFor(true, undefined)).toBeNull();
	expect(themeFor(true, null)).toBeNull();
	expect(preferencesKey('ada')).not.toEqual(preferencesKey('bob'));
});
