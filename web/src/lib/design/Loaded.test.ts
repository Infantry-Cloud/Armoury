// Story 1.9 (UX-DR35): Loaded shows a layout-shaped skeleton on a cold load, the envelope message with Try again, or the data.
import { createRawSnippet } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, test } from 'vitest';
import { ApiError, NO_ANSWER } from '$lib/envelope';
import Loaded from './Loaded.svelte';
import { text } from './rendered';

describe('Loaded', () => {
	const skeleton = createRawSnippet(() => ({ render: () => '<div data-slot="skeleton"></div>' }));
	const children = createRawSnippet((data: () => unknown) => ({
		render: () => `<p>${String(data())}</p>`
	}));
	const loaded = (query: object) =>
		render(Loaded, {
			props: { query, skeleton, children } as unknown as Parameters<typeof Loaded>[1]
		}).body;

	test('a cold load shows the skeleton and no spinner', () => {
		const body = loaded({ isPending: true, isError: false });
		expect(body).toContain('aria-busy="true"');
		expect(body).toContain('data-slot="skeleton"');
		expect(body).not.toContain('role="alert"');
	});

	test('a failure shows the envelope message with Try again, or the fallback words', () => {
		const error = new ApiError(500, 'Armoury cannot reach its database.', 'GET /x');
		const body = loaded({ isPending: false, isError: true, error, refetch: () => {} });
		expect(body).toContain('role="alert"');
		expect(text(body)).toContain('Armoury cannot reach its database. Try again');
		const offline = {
			isPending: false,
			isError: true,
			error: new TypeError('Failed to fetch'),
			data: undefined
		};
		expect(text(loaded({ ...offline, refetch: () => {} }))).toContain(NO_ANSWER);
	});

	test('loaded data reaches the children', () => {
		expect(text(loaded({ isPending: false, isError: false, data: 'ready' }))).toBe('ready');
	});

	test('a failed background refetch keeps the loaded data on screen', () => {
		const error = new ApiError(500, 'Armoury cannot reach its database.', 'GET /x');
		const body = loaded({ isPending: false, isError: true, error, data: 'ready' });
		expect(text(body)).toBe('ready');
		expect(body).not.toContain('role="alert"');
	});
});
