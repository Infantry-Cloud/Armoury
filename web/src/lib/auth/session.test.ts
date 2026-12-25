// Stories 1.3 and 1.4: the session client turns each server answer into the message or user that the pages show.
import { QueryClient } from '@tanstack/svelte-query';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { currentUser, leave, signIn, signInErrorMessage, signInOptions, signOut } from './session';

const ORIGIN = 'http://armoury.test';
const user = { username: 'admin', role: 'admin' };

// Node's Request needs an absolute URL; the browser resolves the client's relative paths itself.
class OriginRequest extends Request {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(typeof input === 'string' ? new URL(input, ORIGIN) : input, init);
	}
}

const json = (status: number, body: unknown) =>
	new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
const envelope = (status: number, code: string, message: string) =>
	json(status, { error: { code, message } });

let answer: (request: Request) => Response | Promise<Response>;
const fetch = vi.fn(async (input: RequestInfo | URL) => answer(input as Request));

beforeEach(() => {
	vi.stubGlobal('Request', OriginRequest);
	vi.stubGlobal('fetch', fetch);
});
afterEach(() => vi.unstubAllGlobals());

test.each([
	['a wrong credential', () => envelope(401, 'invalid_credentials', 'Wrong.'), 'Wrong.'],
	['a blocked username', () => envelope(429, 'too_many_attempts', 'Wait.'), 'Wait.'],
	[
		'a plain-text 400',
		() => new Response('bad body', { status: 400 }),
		'Enter a username and a password.'
	],
	[
		'an empty 500',
		() => new Response(null, { status: 500 }),
		'The server could not sign you in. Try again.'
	],
	[
		'a proxy 502',
		() => new Response('bad gateway', { status: 502 }),
		'The server could not sign you in. Try again.'
	],
	[
		'no answer',
		() => Promise.reject(new TypeError('network')),
		'The server did not answer. Try again.'
	]
])('sign-in shows the message for %s', async (_case, respond, message) => {
	answer = respond;
	await expect(signIn('admin', 'secret')).resolves.toEqual({ error: message });
});

test('a successful sign-in gives the user only when the browser kept the cookie', async () => {
	const signedIn = (request: Request) => request.method === 'POST' && json(201, user);
	answer = (request) => signedIn(request) || json(200, user);
	await expect(signIn('admin', 'secret')).resolves.toEqual({ user });

	// The cookie was dropped: the next request has no session.
	answer = (request) => signedIn(request) || envelope(401, 'unauthenticated', 'Sign in.');
	await expect(signIn('admin', 'secret')).resolves.toEqual({
		error: expect.stringContaining('did not keep the sign-in cookie')
	});
});

test('the current user is null without a session and an error on other failures', async () => {
	answer = () => json(200, user);
	await expect(currentUser(fetch)).resolves.toEqual(user);
	answer = () => envelope(401, 'unauthenticated', 'Sign in.');
	await expect(currentUser(fetch)).resolves.toBeNull();
	answer = () => new Response('bad gateway', { status: 502 });
	await expect(currentUser(fetch)).rejects.toThrow('502');
});

test('sign-out accepts an ended session and fails on a server error', async () => {
	answer = () => new Response(null, { status: 204 });
	await expect(signOut()).resolves.toBeUndefined();
	answer = () => envelope(401, 'unauthenticated', 'Sign in.');
	await expect(signOut()).resolves.toBeUndefined();
	answer = () => envelope(500, 'internal', 'Try again.');
	await expect(signOut()).rejects.toThrow('500');
});

test('leaving clears the cached answers, but not while the session still stands', async () => {
	const cache = new QueryClient();
	cache.setQueryData(['findings'], ['of ada']);
	answer = () => envelope(500, 'internal', 'Try again.');
	await expect(leave(cache)).rejects.toThrow('500');
	expect(cache.getQueryData(['findings'])).toEqual(['of ada']);
	answer = () => new Response(null, { status: 204 });
	await leave(cache);
	expect(cache.getQueryCache().getAll()).toEqual([]);
});

test('the sign-in options follow oidc_sign_in of the instance', async () => {
	answer = () => json(200, { air_gapped: false, oidc_sign_in: true });
	await expect(signInOptions(fetch)).resolves.toEqual({ oidc: true });
	answer = () => json(200, { air_gapped: false, oidc_sign_in: false });
	await expect(signInOptions(fetch)).resolves.toEqual({ oidc: false });
	expect(fetch.mock.lastCall?.[0]).toHaveProperty('url', `${ORIGIN}/api/v1/instance`);
	answer = () => new Response('bad gateway', { status: 502 });
	await expect(signInOptions(fetch)).rejects.toThrow('502');
});

test('each OIDC sign-in error has its own message, and an unknown code shows none', () => {
	const messages = ['no_role', 'idp_unavailable', 'oidc_failed'].map(signInErrorMessage);
	for (const message of messages) expect(message).toMatch(/\S/);
	expect(new Set(messages).size).toBe(3);
	// A user without a mapped role learns why, not only that the sign-in failed.
	expect(messages[0]).toMatch(/role/i);
	// The query is attacker-controlled: it is never shown as it is.
	expect(signInErrorMessage('<b>owned</b>')).toBeNull();
	expect(signInErrorMessage(null)).toBeNull();
});
