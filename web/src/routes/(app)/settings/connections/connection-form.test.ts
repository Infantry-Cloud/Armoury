// Story 2.6 (AC 1, AC 5): the connection form as rendered: the kinds it offers, a feed's fields against a registry's, Test connection and the air-gapped hint.
import { QueryClient } from '@tanstack/svelte-query';
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import { asPage, section } from '../../home-fixtures';
import Harness from '../../query-harness.svelte';
import { FAILING } from '../../software/software-fixtures';
import FormPage from './form-harness.svelte';
import { instanceKey, type Connection } from './connections';

const npm: Connection = {
	...FAILING,
	kind: 'npm',
	url: 'https://npm.acme.internal',
	auth_type: 'anonymous',
	repositories: ['left-pad', '@team/']
};
const AIR_GAPPED_HINT = 'Air-gapped mode: enter the address of your internal mirror.';

/** The form as rendered: for a new connection, or for `connection`; `airGapped` is the instance's answer, once known. */
function form(connection?: Connection, airGapped?: boolean): string {
	const client = new QueryClient();
	if (airGapped !== undefined) client.setQueryData(instanceKey, airGapped);
	return render(Harness, { props: { client, page: asPage(FormPage), data: { connection } } }).body;
}
const labels = (html: string) =>
	[...html.matchAll(/<label\b[^>]*>([\s\S]*?)<\/label>/g)].map((match) => text(match[1]));
/** The choices of the select `id`, and the one that is selected. */
function choices(html: string, id: string) {
	const select = section(html, `id="${id}"`).split('</select>')[0];
	const options = [...select.matchAll(/<option\b([^>]*)>([\s\S]*?)<\/option>/g)];
	return {
		offered: options.map((option) => text(option[2])),
		selected: options.filter((option) => option[1].includes('selected')).map((o) => text(o[2]))
	};
}
const urlValue = (html: string) => html.match(/<input id="connection-url" value="([^"]*)"/)?.[1];

test('the type offers a container registry and the npm, PyPI, Maven, Cargo and Go feeds', () => {
	const kinds = choices(form(), 'connection-kind');
	expect(kinds.offered).toEqual([
		'Container registry',
		'npm package feed',
		'PyPI package feed',
		'Maven repository',
		'Cargo registry',
		'Go module proxy'
	]);
	expect(kinds.selected).toEqual(['Container registry']);
	expect(choices(form(npm), 'connection-kind').selected).toEqual(['npm package feed']);
});

test('a feed shows its URL, package list and two sign-in choices; a registry shows how to find repositories', () => {
	const feed = form(npm);
	expect(labels(feed)).toEqual(['Connection type', 'Registry URL', 'Sign-in', 'Packages']);
	expect(urlValue(feed)).toBe('https://npm.acme.internal');
	expect(choices(feed, 'connection-auth')).toEqual({
		offered: ['No credentials (public)', 'User name and password or token'],
		selected: ['No credentials (public)']
	});
	expect(feed).toMatch(/<textarea id="connection-packages"[^>]*>left-pad\n@team\/<\/textarea>/);
	expect(text(feed)).toContain('The npm registry, or a mirror of it');
	expect(text(feed)).toContain('a scope such as @team/ to take every package in it.');
	expect(feed).not.toMatch(/connection-mode|How to find repositories|Registry catalogue/);

	const registry = form();
	expect(labels(registry)).toEqual([
		'Connection type',
		'Registry URL',
		'Sign-in',
		'User name',
		'Password or access token',
		'How to find repositories'
	]);
	expect(choices(registry, 'connection-mode').offered).toEqual([
		'Registry catalogue',
		'Provider API (Amazon ECR, Google Cloud, Docker Hub)',
		'Repository list'
	]);
	expect(choices(registry, 'connection-auth').offered).toHaveLength(4);
	expect(registry).not.toContain('connection-packages');
});

test('a PyPI or Cargo feed asks for an index URL, and a basic sign-in for a user name and password', () => {
	for (const kind of ['pypi', 'cargo'] as const) {
		const feed = form({ ...npm, kind, auth_type: 'basic' });
		expect(labels(feed)).toEqual([
			'Connection type',
			'Index URL',
			'Sign-in',
			'User name',
			'Password or access token',
			'Packages'
		]);
		expect(text(feed)).toContain('Leave the credentials empty to keep the stored ones.');
	}
});

test('Test connection stands between Save and Cancel, for a feed and for a registry', () => {
	const buttons = (html: string) => controls(html).filter((control) => control.startsWith('b'));
	expect(buttons(form(npm))).toEqual(['button:Save', 'button:Test connection', 'button:Cancel']);
	expect(buttons(form())).toEqual(['button:Save', 'button:Test connection', 'button:Cancel']);
});

test('air-gapped mode says to enter an internal mirror under a feed URL, and a new form has no URL', () => {
	expect(text(form(npm, true))).toContain(AIR_GAPPED_HINT);
	expect(text(form(npm, false))).not.toContain(AIR_GAPPED_HINT);
	// Until the instance answers, the form claims no mode.
	expect(text(form(npm))).not.toContain(AIR_GAPPED_HINT);
	expect(text(form(undefined, true))).not.toContain(AIR_GAPPED_HINT);
	// NOTE: a feed's public default URL is set on a kind change, which a server render cannot make.
	expect(urlValue(form(undefined, true))).toBe('');
	expect(urlValue(form(undefined, false))).toBe('');
});
