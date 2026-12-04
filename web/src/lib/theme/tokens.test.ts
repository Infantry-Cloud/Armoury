// Story 1.5 (UX-DR1 to UX-DR3): theme.css ships exactly the DESIGN.md tokens for Light and Dark.
import { describe, expect, test } from 'vitest';
import {
	cssBlock,
	designColours,
	frontmatterSection,
	shadcnMapping,
	themeColours,
	themeText
} from './design';

const NINE_SIZES = [12, 13, 14, 15, 17, 20, 24, 30, 40];
const rem = (px: number) => `${px / 16}rem`;

describe.each(['light', 'dark'] as const)('the %s theme', (theme) => {
	test('has every non-print DESIGN.md colour role with its exact value, and nothing else', () => {
		const design = designColours(theme);
		expect(Object.keys(design)).toHaveLength(45);
		// Prettier writes hex in lower case; the value is the same colour.
		const lower = (colours: Record<string, string>) =>
			Object.fromEntries(Object.entries(colours).map(([role, hex]) => [role, hex.toLowerCase()]));
		expect(themeColours(theme)).toEqual(lower(design));
	});
});

test('Dark redefines the Light names, no name ends in -dark and no print token ships', () => {
	expect(Object.keys(themeColours('dark'))).toEqual(Object.keys(themeColours('light')));
	const names = [...themeText().matchAll(/--([\w-]+)\s*:/g)].map((match) => match[1]);
	expect(names.filter((name) => name.endsWith('-dark'))).toEqual([]);
	expect(names.filter((name) => name.startsWith('print-'))).toEqual([]);
	expect(cssBlock(':root')['color-scheme']).toBe('light');
	expect(cssBlock('.dark')['color-scheme']).toBe('dark');
});

test('the shadcn variables follow the DESIGN.md mapping table in both themes', () => {
	const mapping = shadcnMapping();
	// Spot checks that the table parser reads each row shape.
	expect(mapping).toMatchObject({
		popover: 'canvas',
		'primary-foreground': 'ink',
		'chart-3': 'slate-dot',
		'chart-5': 'text-3',
		'destructive-foreground': 'canvas',
		'sidebar-accent-foreground': 'on-ink',
		'sidebar-ring': 'lime'
	});
	const expected = Object.fromEntries(
		Object.entries(mapping).map(([name, role]) => [`--${name}`, `var(--${role})`])
	);
	expect(cssBlock(':root,\n.dark')).toEqual(expected);
	const colours = cssBlock('@theme inline');
	for (const name of [...Object.keys(mapping), ...Object.keys(designColours('light'))]) {
		expect(colours[`--color-${name}`], name).toBe(`var(--${name})`);
	}
	expect(colours['--color-*']).toBe('initial');
});

test('the type scale has only the nine sizes, three weights and two families', () => {
	const theme = cssBlock('@theme');
	const sizes = Object.keys(theme).filter((name) => /^--text-[^-]+$/.test(name));
	expect(sizes).toEqual(['--text-*', ...NINE_SIZES.map((px) => `--text-${px}`)]);
	for (const px of NINE_SIZES) expect(theme[`--text-${px}`]).toBe(rem(px));
	expect(theme['--text-*']).toBe('initial');

	const weights = Object.entries(theme).filter(([name]) => name.startsWith('--font-weight-'));
	expect(Object.fromEntries(weights)).toEqual({
		'--font-weight-*': 'initial',
		'--font-weight-normal': '400',
		'--font-weight-medium': '500',
		'--font-weight-semibold': '600'
	});
	const families = Object.keys(theme).filter((name) => /^--font-(?!weight-)/.test(name));
	expect(families).toEqual(['--font-*', '--font-sans', '--font-mono']);
	expect(theme['--font-sans']).toMatch(/^'IBM Plex Sans Variable',/);
	expect(theme['--font-mono']).toMatch(/^'IBM Plex Mono',/);
});

test('the wordmark is the one 22px Bold Italic exception', () => {
	const wordmark = cssBlock('@utility wordmark');
	expect(wordmark).toMatchObject({
		'font-size': rem(22),
		'font-style': 'italic',
		'font-weight': '700',
		'letter-spacing': '-0.03em'
	});
});

test('radii and layout tokens equal DESIGN.md, under the same names', () => {
	const theme = cssBlock('@theme');
	const { DEFAULT, ...radii } = frontmatterSection('rounded');
	expect(Object.keys(radii)).toEqual(['xs', 'sm', 'md', 'lg', 'pill', 'full']);
	const shipped = Object.entries(theme).filter(([name]) => name.startsWith('--radius-'));
	expect(Object.fromEntries(shipped)).toEqual({
		'--radius-*': 'initial',
		...Object.fromEntries(Object.entries(radii).map(([name, value]) => [`--radius-${name}`, value]))
	});
	expect(theme['--radius']).toBe(DEFAULT);

	const spacing = frontmatterSection('spacing');
	expect(spacing['sidebar-width']).toBe('252px');
	const layout = Object.entries(theme).filter(([name]) => name.startsWith('--spacing-'));
	expect(Object.fromEntries(layout)).toEqual(
		Object.fromEntries(Object.entries(spacing).map(([name, value]) => [`--spacing-${name}`, value]))
	);
});

test('the fonts are bundled from the pinned npm packages, never a URL', () => {
	const imports = [...themeText().matchAll(/@import '([^']+)'/g)].map((match) => match[1]);
	expect(imports).toEqual([
		'@fontsource-variable/ibm-plex-sans/wght.css',
		'@fontsource-variable/ibm-plex-sans/wght-italic.css',
		'@fontsource/ibm-plex-mono/400.css'
	]);
	expect(themeText()).not.toMatch(/url\(|https?:/);
});
