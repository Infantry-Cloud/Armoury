// Story 1.3: the root layout sends a visitor without a session to the sign-in page; the preferences are a query (Story 1.6). Story 5.9: /issues leads to /findings.
import { isRedirect, type LoadEvent } from '@sveltejs/kit';
import { beforeEach, expect, test, vi } from 'vitest';
import { load as oldAddress } from './(app)/issues/+page';

const currentUser = vi.hoisted(() => vi.fn());
vi.mock('$lib/auth/session', () => ({ currentUser }));

// Typed as optional so that this file compiles before `load` exists; `visit` fails without it.
const layout: { ssr: boolean; load?(event: LoadEvent): unknown } = await import('./+layout');

// Only `fetch` and `url` matter to the guard; the session client gets the load's own fetch.
async function visit(path: string): Promise<unknown> {
	if (!layout.load) throw new Error('+layout.ts exports no load function');
	const event = { fetch: globalThis.fetch, url: new URL(path, 'http://armoury.test') };
	return layout.load(event as unknown as LoadEvent);
}

beforeEach(() => {
	currentUser.mockReset();
});

test('a signed-in visitor gets the user from the layout', async () => {
	const user = { username: 'admin', role: 'admin' };
	currentUser.mockResolvedValue(user);

	await expect(visit('/')).resolves.toEqual({ user });
	expect(currentUser).toHaveBeenCalledWith(globalThis.fetch);
});

test('a visitor without a session is redirected to /sign-in', async () => {
	currentUser.mockResolvedValue(null);

	await expect(visit('/findings')).rejects.toSatisfy(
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

	await expect(visit('/sign-in')).resolves.toEqual({ user: null });
});

test.each(['', '?review=all&type=licences&q=left%20pad%26%E2%9C%93&group=high&issue=i4'])(
	'the old address /issues%s goes to /findings with the same query',
	(query) => {
		const event = { url: new URL(`/issues${query}`, 'http://armoury.test') };
		let thrown: unknown;
		try {
			oldAddress(event as unknown as Parameters<typeof oldAddress>[0]);
		} catch (error) {
			thrown = error;
		}
		expect(isRedirect(thrown) && thrown.location).toBe(`/findings${query}`);
	}
);
