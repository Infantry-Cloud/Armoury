// Every signed-in route, discovered from src/routes/(app), so a later story's page is checked with no edit to the specs.
import { readdirSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = fileURLToPath(new URL('../src/routes/(app)/', import.meta.url));

/** Sample values for each dynamic segment; a new `[param]` without samples fails the spec. */
export const SAMPLES: Record<string, string[]> = {
	// The Settings panels without a folder of their own.
	panel: ['connections', 'sources', 'policy', 'signals']
};

/** The URL paths of every `+page.svelte` under `root`, with `(group)` segments dropped and each `[param]` expanded. */
export function appRoutes(root = APP, samples = SAMPLES): string[] {
	const pages = readdirSync(root, { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile() && entry.name === '+page.svelte')
		.map((entry) => relative(root, entry.parentPath).split(sep).filter(Boolean));
	const paths = pages.flatMap((segments) => expand(segments, samples, join(root, ...segments)));
	return [...new Set(paths)].sort((left, right) => left.localeCompare(right));
}

function expand(segments: string[], samples: Record<string, string[]>, where: string): string[] {
	let paths = [''];
	for (const segment of segments) {
		if (/^\(.+\)$/.test(segment)) continue;
		const param = /^\[{1,2}(?:\.\.\.)?([^\]=]+)(?:=[^\]]+)?\]{1,2}$/.exec(segment)?.[1];
		const values = param === undefined ? [segment] : samples[param];
		if (!values?.length) throw new Error(`no sample values for [${param}] in ${where}`);
		paths = paths.flatMap((path) => values.map((value) => `${path}/${value}`));
	}
	return paths.map((path) => path || '/');
}
