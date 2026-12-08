// Story 1.9 (UX-DR37): below 1024px the Surface stacks; an open item shows only the detail and its Back button.
import { createRawSnippet } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, test } from 'vitest';
import Surface from './Surface.svelte';
import { controls } from './rendered';

describe('the stacked Surface below 1024px', () => {
	const list = createRawSnippet(() => ({
		render: () => '<nav><a href="/settings/access" aria-current="page">Access</a></nav>'
	}));
	const children = createRawSnippet(() => ({ render: () => '<p>Access panel</p>' }));
	const surface = (open: boolean, stacked = false) =>
		render(Surface, {
			props: { title: 'Settings', summary: 'Summary.', open, stacked, list, children }
		}).body;
	const classOf = (html: string, pattern: RegExp) => html.match(pattern)?.[1] ?? '';
	const listClass = (html: string) => classOf(html, /<section\b[^>]*class="([^"]*)"/);
	const detailClass = (html: string) => classOf(html, /<div\b[^>]*class="([^"]*)"[^>]*data-detail/);

	test('with an item open, only the detail and its Back button show', () => {
		const body = surface(true);
		expect(listClass(body)).toMatch(/\bmax-lg:hidden\b/);
		expect(detailClass(body)).not.toMatch(/\bmax-lg:hidden\b/);
		expect(controls(body)).toEqual(['a:Access', 'button:Back']);
		expect(body).toMatch(/<div class="[^"]*\blg:hidden\b[^"]*">\s*<button\b/);
		expect(body).toContain('aria-current="page"');
	});

	test('with nothing open, only the list shows and there is no Back button', () => {
		const body = surface(false);
		expect(listClass(body)).not.toMatch(/\bmax-lg:hidden\b/);
		expect(detailClass(body)).toMatch(/\bmax-lg:hidden\b/);
		expect(controls(body)).toEqual(['a:Access']);
	});

	test('stacked with nothing open, the detail shows under the list (DW-110); open, only the detail', () => {
		const body = surface(false, true);
		expect(listClass(body)).not.toMatch(/\bmax-lg:hidden\b/);
		expect(detailClass(body)).not.toMatch(/\bmax-lg:hidden\b/);
		expect(listClass(surface(true, true))).toMatch(/\bmax-lg:hidden\b/);
	});
});
