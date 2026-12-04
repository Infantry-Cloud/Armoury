// Stories 1.3 and 1.5: the root layout sends a visitor without a session to the sign-in page and loads a user's preferences.
import { isRedirect, type LoadEvent } from '@sveltejs/kit';
import { beforeEach, expect, test, vi } from 'vitest';

const currentUser = vi.hoisted(() => vi.fn());
vi.mock('$lib/auth/session', () => ({ currentUser }));
const loadPreferences = vi.hoisted(() => vi.fn());
vi.mock('$lib/theme/preferences', () => ({ loadPreferences }));

// Typed as optional so that this file compiles before `load` exists; `visit` fails without it.
const layout: { ssr: boolean; load?(event: LoadEvent): unknown } = await import('./+layout');

// Only `fetch` and `url` matter to the guard; the session client gets the load's own fetch.
async function visit(path: string): Promise<unknown> {
	if (!layout.load) throw new Error('+layout.ts exports no load function');
	const event = { fetch: globalThis.fetch, url: new URL(path, 'http://armoury.test') };
	return layout.load(event as unknown as LoadEvent);
}

const preferences = { theme: 'dark', single_key_shortcuts: true };

beforeEach(() => {
	currentUser.mockReset();
	loadPreferences.mockReset().mockResolvedValue(preferences);
});

test('a signed-in visitor gets the user and their preferences from the layout', async () => {
	const user = { username: 'admin', role: 'admin' };
	currentUser.mockResolvedValue(user);

	await expect(visit('/')).resolves.toEqual({ user, preferences });
	expect(currentUser).toHaveBeenCalledWith(globalThis.fetch);
	expect(loadPreferences).toHaveBeenCalledWith(globalThis.fetch);
});

test('a failed preferences read is logged and does not fail the page', async () => {
	currentUser.mockResolvedValue({ username: 'admin', role: 'admin' });
	const failure = new Error('GET /api/v1/me/preferences answered 500');
	loadPreferences.mockRejectedValue(failure);
	const logged = vi.spyOn(console, 'error').mockImplementation(() => {});

	await expect(visit('/')).resolves.toMatchObject({ preferences: null });
	expect(logged).toHaveBeenCalledWith(expect.any(String), failure);
	logged.mockRestore();
});

test('a visitor without a session is redirected to /sign-in', async () => {
	currentUser.mockResolvedValue(null);

	await expect(visit('/issues')).rejects.toSatisfy(
		(error: unknown) => isRedirect(error) && error.location === '/sign-in'
	);
});

test('a signed-in visitor of /sign-in goes to the home page', async () => {
	currentUser.mockResolvedValue({ username: 'admin', role: 'admin' });

	await expect(visit('/sign-in')).rejects.toSatisfy(
		(error: unknown) => isRedirect(error) && error.location === '/'
	);
});

test('the sign-in page itself does not redirect', async () => {
	currentUser.mockResolvedValue(null);

	await expect(visit('/sign-in')).resolves.toEqual({ user: null, preferences: null });
	expect(loadPreferences).not.toHaveBeenCalled();
});
