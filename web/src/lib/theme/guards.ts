// Banned-pattern scanner for web/src (UX-DR1 to UX-DR4, UX-DR34, UX-DR36): colours, sizes, families, weights, opacity, motion, modals, toasts, lime, density, grades and animation.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { limeJob } from './lime';

export type Violation = { file: string; line: number; rule: string; text: string };

const NINE_SIZES = new Set(['12', '13', '14', '15', '17', '20', '24', '30', '40']);
const SCANNED = /\.(svelte|ts|js|css|html)$/;
const MARKUP = /\.(svelte|html)$/;
/** Generated types, the one file that defines the tokens, and the rule files themselves. */
const SKIPPED = ['lib/api/', 'lib/theme/theme.css', 'lib/theme/guards.ts', 'lib/theme/lime.ts'];
// Tailwind's default palette; `amber`, `lime` and `slate` without a shade are Armoury roles.
const PALETTE =
	'black|white|(?:red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose|slate|gray|zinc|neutral|stone)-\\d{2,3}';
const COLOUR_UTILITIES =
	'bg|text|border|ring|outline|fill|stroke|from|via|to|shadow|decoration|accent|caret|divide|placeholder';

const LIME = 'lime(?:-hover|-wash|-ring)?|primary|sidebar-primary|sidebar-ring';
// The one modal's files: the dialog primitive, the shared Overlay, and the palette and test harness that use it.
const DIALOG_PRIMITIVE = /^lib\/components\/ui\/dialog\//;
const OVERLAY = /^lib\/design\/Overlay\.svelte$/;
const OVERLAY_USERS = /^lib\/(?:command\/Palette|design\/overlay-harness)\.svelte$/;
// The files that may provide a one-modal slot: the (app) layout, the slot module and its test harness.
const SLOT_PROVIDERS =
	/^(?:routes\/\(app\)\/\+layout\.svelte|lib\/design\/overlay(?:\.ts|-harness\.svelte|\.test\.ts))$/;
const ALLOWED_ANIMATIONS = new Set(['pulse', 'none']);

// Each rule finds candidates; `allowed` drops the ones that the rule permits; `files` limits where it applies, `except` exempts files.
type Rule = {
	name: string;
	pattern: RegExp;
	files?: RegExp;
	except?: RegExp;
	allowed?: (match: RegExpExecArray, text: string, file: string) => boolean;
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
	{ name: 'text colour with alpha', pattern: /(?<![\w-])text-(?!\d)[\w[\]#-]+\/[\w.[\]%()-]+/g },
	// One modal, the ⌘K dialog: only the shared Overlay opens the dialog primitive, and only the palette opens the Overlay.
	{
		name: 'modal outside the shared Overlay',
		pattern: /['"`][^'"`\n]*(?:\/ui|\.\.)\/dialog(?:\/[^'"`\n]*)?['"`]/g,
		except: new RegExp(`${OVERLAY.source}|${DIALOG_PRIMITIVE.source}`)
	},
	{
		name: 'modal outside the shared Overlay',
		pattern:
			/(?:import|export)\s*(?:type\s*)?\{[^}]*\b(?:Dialog|AlertDialog)\b[^}]*\}\s*from\s*['"]bits-ui['"]|import\s*\*\s*as\s+\w+\s+from\s*['"]bits-ui['"]/g,
		except: DIALOG_PRIMITIVE
	},
	// A hand-made modal skips the slot claim.
	{
		name: 'modal outside the shared Overlay',
		pattern: /<dialog\b|\.showModal\s*\(|role=["'{]*(?:alert)?dialog\b|aria-modal/g,
		except: DIALOG_PRIMITIVE
	},
	{
		name: 'modal outside the shared Overlay',
		pattern: /provideModalSlot\s*\(|overlay-harness/g,
		except: SLOT_PROVIDERS
	},
	{
		name: 'modal outside the shared Overlay',
		pattern: /['"][^'"\n]*\/Overlay(?:\.svelte)?['"]/g,
		except: OVERLAY_USERS
	},
	{
		name: 'drawer or stacked modal',
		pattern: /['"][^'"\n]*(?:\/ui\/(?:sheet|drawer|alert-dialog)\b|vaul-svelte)[^'"\n]*['"]/g
	},
	// Failures use InlineError in the panel where the action was taken (UX-DR41).
	{
		name: 'toast or in-product notification',
		pattern: /toast|sonner|\bnew\s+Notification\b/gi
	},
	{
		name: 'lime outside its agreed jobs',
		pattern: new RegExp(
			`(?<![\\w-])(?:inset-|drop-|text-)?(?:${COLOUR_UTILITIES}|ring-offset)(?:-[xytrblse]{1,2})?-(?:${LIME})(?:\\/[\\w.%]+)?(?![\\w-])|var\\(\\s*--(?:color-)?(?:${LIME})(?![\\w-])[^)]*\\)|(?<![\\w-])--(?:color-)?(?:${LIME})(?![\\w-])`,
			'g'
		),
		allowed: (match, text, file) =>
			limeJob(file, tokenAt(text, match.index, match[0].length), quotedAt(text, match.index)) !==
			undefined
	},
	// One density only; the icon rail's `compact` prop is layout, not density.
	{ name: 'density toggle', pattern: /\bdensit(?:y|ies)\b/gi },
	{ name: 'density toggle', pattern: /\bCompact\b/g },
	// ponytail: per file, so a row that imports a grade from another file escapes it, and any row file naming data quality fails.
	// Upgrade path: a server-render case per list that checks its rows.
	{
		name: 'grade in a list row',
		pattern: /(?<![a-z])grades?\b|Grades?|[dD]ata[\s_-]?[qQ]uality|\bdq[\w-]*/g,
		files: MARKUP,
		allowed: (_match, text, file) =>
			!/Rows?\.svelte$/.test(file) && !/role=["'{]*(?:row|listitem)\b|<(?:tr|li)\b/.test(text)
	},
	{
		name: 'celebratory animation',
		pattern: /(?<![\w-])animate-([\w-]+|\[[^\]]*\]|\([^)]*\))/g,
		allowed: (match) => ALLOWED_ANIMATIONS.has(match[1])
	},
	// tw-animate-css enter and exit utilities (`fade-in-0`, `zoom-out-95`, `slide-in-from-top-2`).
	{
		name: 'celebratory animation',
		pattern: /(?<![\w/-]|cursor:\s*)(?:fade|zoom|spin|slide)-(?:in|out)(?![a-z])/g
	},
	// The CSS property and the Web Animations API run motion that no animation class names.
	{
		name: 'celebratory animation',
		pattern: /(?<![\w-])animation(?:-name)?\s*:(?!\s*none\b)|\.animate\s*\(/g
	},
	{ name: 'celebratory animation', pattern: /@keyframes\b|confetti/gi },
	// Svelte transitions run on the Web Animations API, which the reduced-motion rule in theme.css cannot stop.
	{ name: 'celebratory animation', pattern: /['"]svelte\/(?:transition|animate|motion)['"]/g },
	{
		name: 'celebratory animation',
		pattern: /(?<=\s)(?:transition|in|out|animate):(?=[\w$])/g,
		files: MARKUP
	}
];

const TOKEN_EDGE = /[\s"'`{}(),;]/;

/** The whole class token around a match, variants included (`[&_*:focus-visible]:outline-lime`). */
function tokenAt(text: string, index: number, length: number): string {
	let start = index;
	while (start > 0 && !TOKEN_EDGE.test(text[start - 1])) start -= 1;
	let end = index + length;
	while (end < text.length && !TOKEN_EDGE.test(text[end])) end += 1;
	return text.slice(start, end);
}

/** The quoted string around `index` (a class list), or the empty string outside quotes. */
function quotedAt(text: string, index: number): string {
	const open = Math.max(...['"', "'", '`'].map((quote) => text.lastIndexOf(quote, index)));
	if (open < 0) return '';
	const close = text.indexOf(text[open], index);
	return close < 0 ? '' : text.slice(open + 1, close);
}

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
		if (rule.except?.test(file)) continue;
		for (const match of text.matchAll(rule.pattern)) {
			const found = match as RegExpExecArray;
			if (rule.allowed?.(found, text, file)) continue;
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
