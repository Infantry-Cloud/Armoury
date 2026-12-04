// Test helper: reads the DESIGN.md frontmatter and tables and the blocks of theme.css, without a YAML or CSS dependency.
import { readFileSync } from 'node:fs';

const DESIGN_MD = new URL(
	'../../../../_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/DESIGN.md',
	import.meta.url
);
const THEME_CSS = new URL('./theme.css', import.meta.url);

export const designText = () => readFileSync(DESIGN_MD, 'utf8');
export const themeText = () => readFileSync(THEME_CSS, 'utf8');

/** The `key: value` lines of one top-level frontmatter section; quotes and comments removed. */
export function frontmatterSection(section: string, text = designText()): Record<string, string> {
	const frontmatter = text.split(/^---$/m)[1] ?? '';
	const entries: Record<string, string> = {};
	let inside = false;
	for (const line of frontmatter.split('\n')) {
		if (/^\S/.test(line)) inside = line.startsWith(`${section}:`);
		// A quoted value can hold `#`; outside quotes `#` starts a comment.
		const entry = inside && /^ {2}([\w-]+):\s*('[^']*'|[^#\s][^#]*?)\s*(?:#.*)?$/.exec(line);
		if (entry) entries[entry[1]] = entry[2].replace(/^'(.*)'$/, '$1');
	}
	return entries;
}

/** The colour roles of one theme by unsuffixed name; `print-*` belongs to the Typst template only. */
export function designColours(theme: 'light' | 'dark'): Record<string, string> {
	const colours: Record<string, string> = {};
	for (const [key, value] of Object.entries(frontmatterSection('colors'))) {
		const dark = key.endsWith('-dark');
		if (key.startsWith('print-') || dark !== (theme === 'dark')) continue;
		colours[dark ? key.slice(0, -'-dark'.length) : key] = value;
	}
	return colours;
}

/** The DESIGN.md "shadcn mapping" table as shadcn variable -> colour role. */
export function shadcnMapping(text = designText()): Record<string, string> {
	const table = text.split('### shadcn mapping')[1]?.split('\n\n')[1] ?? '';
	const mapping: Record<string, string> = {};
	for (const row of table.split('\n').slice(2)) {
		const [variables, roles] = row.split('|').slice(1, 3);
		let names = [...variables.matchAll(/`--([\w-]+)`/g)].map((match) => match[1]);
		const targets = [...roles.matchAll(/\{colors\.([\w-]+)\}/g)].map((match) => match[1]);
		// "`--chart-1` … `--chart-3`" is a range.
		const range = variables.includes('…') && /^(.*-)(\d+)$/.exec(names[1] ?? '');
		if (range) names = targets.map((_, index) => `${range[1]}${index + 1}`);
		names.forEach((name, index) => (mapping[name] = targets[targets.length === 1 ? 0 : index]));
	}
	return mapping;
}

/** The declarations of the one theme.css block whose selector or at-rule is exactly `head`. */
export function cssBlock(head: string, text = themeText()): Record<string, string> {
	const escaped = head.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
	// A selector list line (`:root,`) belongs to another block; a second block would ship unchecked values.
	const starts = [...text.matchAll(new RegExp(`(?<!,)\\n${escaped} \\{`, 'g'))];
	if (starts.length !== 1)
		throw new Error(`theme.css needs one "${head} {" block, not ${starts.length}`);
	const start = starts[0].index;
	const body = text.slice(text.indexOf('{', start) + 1, text.indexOf('\n}', start));
	const declarations: Record<string, string> = {};
	for (const match of body.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([\w*-]+)\s*:\s*([^;]+);/g)) {
		declarations[match[1]] = match[2].trim();
	}
	return declarations;
}

/** The colour roles that theme.css ships for one theme, without the `--` prefix. */
export function themeColours(theme: 'light' | 'dark', text = themeText()): Record<string, string> {
	const block = cssBlock(theme === 'light' ? ':root' : '.dark', text);
	return Object.fromEntries(
		Object.entries(block)
			.filter(([name]) => name.startsWith('--'))
			.map(([name, value]) => [name.slice(2), value])
	);
}
