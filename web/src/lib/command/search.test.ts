// Story 1.8 (UX-DR6): the palette ranks a label prefix over a word start over a substring over a keyword, with no fuzzy match.
import { expect, test } from 'vitest';
import { baseActions, type Action } from './registry';
import { resultCount, search } from './search';

const BASE = baseActions(
	() => {},
	() => {}
);
const action = (
	id: string,
	label: string,
	group: Action['group'],
	keywords?: string[]
): Action => ({
	id,
	label,
	group,
	keywords,
	run: () => {}
});
const ids = (query: string, actions = BASE) =>
	search(actions, query).map(({ group, items }) => [group, items.map((item) => item.id)]);

test('"fin" finds Go to Findings alone, with "Fin" as the match', () => {
	expect(search(BASE, 'fin')).toMatchObject([
		{ group: 'actions', items: [{ id: 'go.findings', range: [6, 9] }] }
	]);
	expect(resultCount(search(BASE, 'fin'))).toBe(1);
});

test('an empty query lists every action in group order and registration order', () => {
	const extra = action('issue.one', 'log4j-core', 'issues');
	const groups = search([...BASE, extra], '  ');
	expect(groups.map((group) => group.group)).toEqual(['issues', 'actions']);
	expect(groups[1].items.map((item) => item.id)).toEqual(BASE.map((item) => item.id));
	expect(groups.flatMap((group) => group.items).every((item) => item.range === null)).toBe(true);
});

test('a prefix beats a word start, a word start a substring, a substring a keyword', () => {
	const actions = [
		action('keyword', 'Unrelated', 'actions', ['report']),
		action('substring', 'Misreported', 'actions'),
		action('word', 'Open report', 'actions'),
		action('prefix', 'Reports', 'actions')
	];
	expect(ids('report', actions)).toEqual([['actions', ['prefix', 'word', 'substring', 'keyword']]]);
	const [prefix, word, substring, keyword] = search(actions, 'report')[0].items;
	expect([prefix.range, word.range, substring.range, keyword.range]).toEqual([
		[0, 6],
		[5, 11],
		[3, 9],
		null
	]);
});

test('a later word start wins over an earlier substring of the same label', () => {
	const [hit] = search([action('a', 'Thesis thesis', 'actions')], 'sis')[0].items;
	expect(hit.range).toEqual([3, 6]);
	const [start] = search([action('b', 'Crisis sister', 'actions')], 'sis')[0].items;
	expect(start.range).toEqual([7, 10]);
});

test('groups follow their best result; ties keep Findings · Software · Exposure · Actions', () => {
	const actions = [
		action('a', 'Go to log', 'actions'),
		action('e', 'Log answer', 'exposure'),
		action('s', 'Logger', 'software'),
		action('i', 'Catalogue', 'issues')
	];
	expect(ids('log', actions)).toEqual([
		['software', ['s']],
		['exposure', ['e']],
		['actions', ['a']],
		['issues', ['i']]
	]);
});

test('no fuzzy matching: letters out of order or apart match nothing', () => {
	expect(search(BASE, 'gti')).toEqual([]);
	expect(search(BASE, 'zzz')).toEqual([]);
});

test('Switch theme… is found by its keywords', () => {
	expect(ids('dark')).toEqual([['actions', ['palette.theme']]]);
});

test('a label whose length changes when lower-cased still matches, with no range', () => {
	const city = action('city', 'İstanbul', 'exposure');
	expect(search([city], 'bul')).toMatchObject([
		{ group: 'exposure', items: [{ id: 'city', range: null }] }
	]);
});
