// Story 2.11 (DESIGN.md pager): "1–25 of N · page 1 of M", Previous and Next only where there is a page, nothing for an empty list.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import Pager from './Pager.svelte';
import { keepPage, nextPage, previousPage } from './pager';
import { controls, text } from './rendered';

const pager = (props: { total: number; shown: number; next?: string }) =>
	render(Pager, { props: { pageSize: 25, ...props } }).body;

test('the first page names its rows and pages, with Next only', () => {
	const html = pager({ total: 3_847, shown: 25, next: 'c' });
	expect(text(html)).toBe('1–25 of 3,847 · page 1 of 154');
	expect(controls(html)).toEqual(['button:']);
	expect(html).toContain('aria-label="Next"');
});

test('a single page has no buttons, and an empty list no pager', () => {
	expect(controls(pager({ total: 4, shown: 4 }))).toEqual([]);
	expect(text(pager({ total: 4, shown: 4 }))).toBe('1–4 of 4 · page 1 of 1');
	expect(pager({ total: 0, shown: 0 })).not.toContain('data-pager');
});

test('a full last page has no Next, though the server gave a cursor', () => {
	const html = pager({ total: 25, shown: 25, next: 'c' });
	expect(text(html)).toBe('1–25 of 25 · page 1 of 1');
	expect(controls(html)).toEqual([]);
});

test('keepPage keeps the previous page of the same list only', () => {
	const keep = keepPage(['artifact', 'a', 'packages']);
	expect(keep('page 1', { queryKey: ['artifact', 'a', 'packages', null] })).toBe('page 1');
	expect(keep('page 1', { queryKey: ['artifact', 'b', 'packages', null] })).toBeUndefined();
	expect(keep('page 1', undefined)).toBeUndefined();
});

test('the trail goes forward and back over the visited cursors', () => {
	const second = nextPage({ visited: [] }, 'c2');
	const third = nextPage(second, 'c3');
	expect(third).toEqual({ cursor: 'c3', visited: [undefined, 'c2'] });
	expect(previousPage(third)).toEqual(second);
	expect(previousPage(second)).toEqual({ cursor: undefined, visited: [] });
});
