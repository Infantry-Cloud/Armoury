// Banned-pattern scanner for web/src (UX-DR1 to UX-DR4, UX-DR34): raw colours, theme-suffixed tokens, stray sizes, families, weights, opacity, OS-scheme reads and per-component motion.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

export type Violation = { file: string; line: number; rule: string; text: string };

const NINE_SIZES = new Set(['12', '13', '14', '15', '17', '20', '24', '30', '40']);
const SCANNED = /\.(svelte|ts|js|css|html)$/;
const MARKUP = /\.(svelte|html)$/;
/** Generated types, the one file that defines the tokens, and this rule file itself. */
const SKIPPED = ['lib/api/', 'lib/theme/theme.css', 'lib/theme/guards.ts'];
// Tailwind's default palette; `amber`, `lime` and `slate` without a shade are Armoury roles.
const PALETTE =
	'black|white|(?:red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose|slate|gray|zinc|neutral|stone)-\\d{2,3}';
const COLOUR_UTILITIES =
	'bg|text|border|ring|outline|fill|stroke|from|via|to|shadow|decoration|accent|caret|divide|placeholder';

// Each rule finds candidates; `allowed` drops the ones that the rule permits; `files` limits where it applies.
type Rule = {
	name: string;
	pattern: RegExp;
	files?: RegExp;
	allowed?: (match: RegExpExecArray, text: string) => boolean;
};

/** A CSS number or percentage as a fraction; NaN for anything else (a variable, a keyword). */
function fraction(value: string): number {
	return value.endsWith('%') ? Number(value.slice(0, -1)) / 100 : Number(value);
}

const RULES: Rule[] = [
	// `&#123;` is an HTML entity, `{#each}` a Svelte block.
	// ponytail: a link fragment made only of hex letters ("add") also fails; rename the fragment.
	{ name: 'raw hex colour', pattern: /(?<![&\w])#(?:[0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{3,4})\b/gi },
	{ name: 'raw colour function', pattern: /(?<![\w-])(?:rgba?|hsla?|hwb|oklab|oklch|lab|lch)\(/g },
	{
		name: 'colour or radius outside the tokens',
		pattern: new RegExp(
			`(?<![\\w-])(?:(?:${COLOUR_UTILITIES})-(?:${PALETTE})|rounded(?:-[trblse]{1,2})?-\\d?xl)(?![\\w-])`,
			'g'
		)
	},
	{ name: 'theme-suffixed token', pattern: /\b[a-z][a-z0-9]*(?:-[a-z0-9]+)*-dark\b/g },
	{ name: 'OS colour scheme read', pattern: /prefers-colou?r-scheme/g },
	// Reduced motion is one shared setting in theme.css, never a per-component check.
	{
		name: 'motion setting outside theme.css',
		pattern:
			/(?<![\w-])(?:not-)?motion-(?:safe|reduce):|prefers-reduced-motion|prefersReducedMotion/g
	},
	// Two digits at least: `text-2` and `text-3` are the colour role names (`text-text-2` as classes).
	{
		name: 'type size outside the nine',
		pattern: /(?<![\w-])text-(xs|sm|base|lg|\d?xl|\d{2,}|\[[^\]]*\]|\([^)]*\))(?![\w-])/g,
		allowed: (match) => NINE_SIZES.has(match[1])
	},
	// CSS declarations, Svelte `style:` directives, SVG attributes and DOM style writes.
	{
		name: 'font declaration outside theme.css',
		pattern: /\bfont(?:-size|-family|-weight|-style)?\s*[:=]|\.style\.font\w*/g
	},
	{
		name: 'third family or weight outside 400/500/600',
		pattern: /(?<![\w-])font-(?:thin|extralight|light|bold|extrabold|black|serif|\[|\()/g
	},
	// Italic is the wordmark's alone (the `wordmark` utility in theme.css).
	{ name: 'italic outside the wordmark', pattern: /(?<![\w-])italic(?![\w-])/g, files: MARKUP },
	// The variant chain is captured, so `disabled:`, `aria-disabled:` and `data-[disabled]:` all count.
	{
		name: 'opacity below 1',
		pattern: /(?<![\w-])((?:[\w[\]=-]+:)*)opacity-(\d+|\[[^\]]*\]|\([^)]*\))(?![\w-])/g,
		allowed: (match) => match[2] === '100' || (match[2] === '45' && match[1].includes('disabled'))
	},
	{
		name: 'opacity below 1',
		pattern: /\bopacity\s*[:=]\s*["'{]?\s*([^;"'}\s]+)/g,
		allowed: (match, text) => {
			const value = fraction(match[1]);
			return value >= 1 || (value === 0.45 && inDisabledRule(text, match.index));
		}
	},
	// A numeric modifier on a size (`text-14/6`) is a line height, not an alpha.
	{ name: 'text colour with alpha', pattern: /(?<![\w-])text-(?!\d)[\w[\]#-]+\/[\w.[\]%()-]+/g }
];

/** True when the CSS declaration at `index` sits in a rule whose selector holds `:disabled`. */
function inDisabledRule(text: string, index: number): boolean {
	const open = text.lastIndexOf('{', index);
	if (open < 0) return false;
	const selectorStart = Math.max(text.lastIndexOf('}', open), text.lastIndexOf(';', open)) + 1;
	return text.slice(selectorStart, open).includes(':disabled');
}

/** Every banned pattern in one file's text. */
export function scan(file: string, text: string): Violation[] {
	const violations: Violation[] = [];
	for (const rule of RULES) {
		if (rule.files && !rule.files.test(file)) continue;
		for (const match of text.matchAll(rule.pattern)) {
			const found = match as RegExpExecArray;
			if (rule.allowed?.(found, text)) continue;
			const line = text.slice(0, found.index).split('\n').length;
			violations.push({ file, line, rule: rule.name, text: found[0] });
		}
	}
	return violations;
}

/** The scanned files under `root` (web/src) as paths relative to it, with `/` separators. */
export function sourceFiles(root: string): string[] {
	const entries = readdirSync(root, { recursive: true, withFileTypes: true });
	return entries
		.filter((entry) => entry.isFile() && SCANNED.test(entry.name))
		.map((entry) => relative(root, join(entry.parentPath, entry.name)).split(sep).join('/'))
		.filter((path) => !SKIPPED.some((skipped) => path.startsWith(skipped)))
		.sort((left, right) => left.localeCompare(right));
}

/** Every banned pattern in web/src. */
export function scanSources(root: string): Violation[] {
	return sourceFiles(root).flatMap((path) => scan(path, readFileSync(join(root, path), 'utf8')));
}
