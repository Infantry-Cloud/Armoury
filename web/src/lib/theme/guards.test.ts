// Stories 1.5 and 1.7 (UX-DR1 to UX-DR4, UX-DR34, DESIGN.md opacity rule): web/src holds no banned colour, size, family, weight, opacity, OS-scheme read or per-component motion.
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';
import { scan, scanSources, sourceFiles } from './guards';

const SRC = fileURLToPath(new URL('../../', import.meta.url));

// NOTE: every sample is joined at run time, so this file itself passes the scan.
const j = (...parts: string[]) => parts.join('');

test('web/src has no banned pattern', () => {
	const files = sourceFiles(SRC);
	expect(files).toContain('routes/sign-in/+page.svelte');
	expect(files).toContain('routes/layout.css');
	expect(files).toContain('app.html');
	expect(files.some((file) => file.startsWith('lib/api/') || file.endsWith('theme.css'))).toBe(
		false
	);
	expect(scanSources(SRC)).toEqual([]);
});

test.each([
	['raw hex colour', j('<p style="color: #', 'c8f169">')],
	['raw hex colour', j('<div class="bg-[#', 'fff]">')],
	['raw colour function', j('p { color: rgb', '(200, 241, 105); }')],
	['raw colour function', j('<div class="bg-[okl', 'ch(0.9_0.2_120)]">')],
	['colour or radius outside the tokens', j('<div class="bg-bl', 'ack/50">')],
	['colour or radius outside the tokens', j('<p class="hover:text-wh', 'ite">')],
	['colour or radius outside the tokens', j('<p class="text-red', '-500">')],
	['colour or radius outside the tokens', j('<div class="rounded', '-xl">')],
	['OS colour scheme read', j("matchMedia('(prefers-color", "-scheme: dark)')")],
	['motion setting outside theme.css', j('<div class="motion', '-safe:animate-pulse">')],
	['motion setting outside theme.css', j('<div class="motion', '-reduce:transition-none">')],
	['motion setting outside theme.css', j('@media (prefers-reduced', '-motion: reduce) {}')],
	['motion setting outside theme.css', j("matchMedia('(prefers-reduced", "-motion)')")],
	['motion setting outside theme.css', j('<div class="not-motion', '-safe:hidden">')],
	[
		'motion setting outside theme.css',
		j('import { prefersReduced', "Motion } from 'svelte/motion';")
	],
	['theme-suffixed token', j('background: var(--canvas', '-dark);')],
	['theme-suffixed token', j('<p class="text-text-2', '-dark">')],
	['type size outside the nine', j('<p class="text', '-sm">')],
	['type size outside the nine', j('<p class="text', '-16">')],
	['type size outside the nine', j('<p class="text', '-[13.5px]">')],
	['type size outside the nine', j('<p class="text', '-(length:--size)">')],
	['font declaration outside theme.css', j('<p style:font', '-size="13px">')],
	['font declaration outside theme.css', j('node.style', ".fontSize = '13px';")],
	['font declaration outside theme.css', j('em { font', '-style: italic; }')],
	['font declaration outside theme.css', j('p { font', '-size: 15px; }')],
	['font declaration outside theme.css', j('p { font', '-family: Arial; }')],
	['font declaration outside theme.css', j('<b style="font', '-weight: 700">')],
	['third family or weight outside 400/500/600', j('<b class="font', '-bold">')],
	['third family or weight outside 400/500/600', j('<p class="font', '-serif">')],
	['third family or weight outside 400/500/600', j('<p class="font', '-[Inter]">')],
	['third family or weight outside 400/500/600', j('<p class="font', '-(--weight)">')],
	['italic outside the wordmark', j('<em class="ital', 'ic">')],
	['opacity below 1', j('<p class="opacity', '-50">')],
	['opacity below 1', j('<p class="hover:opacity', '-45">')],
	['opacity below 1', j('p { opacity', ': 0.6; }')],
	['opacity below 1', j('p { opacity', ': 0.45; }')],
	['opacity below 1', j('p { opacity', ': 50%; }')],
	['opacity below 1', j('p { opacity', ': var(--dim); }')],
	['opacity below 1', j('<p style:opacity', '={0.5}>')],
	['opacity below 1', j('<p class="opacity', '-(--dim)">')],
	['opacity below 1', j('<p style="opacity', ': 0.45">button:disabled {}')],
	['text colour with alpha', j('<p class="text-foreground', '/50">')],
	['text colour with alpha', j('<p class="text-foreground', '/(--alpha)">')]
])('the guard reports %s in %s', (rule, sample) => {
	expect(scan('sample.svelte', sample).map((violation) => violation.rule)).toContain(rule);
});

test.each([
	j('<p class="text', '-14 font-semibold text-text-2">'),
	j('<button class="disabled:opacity', '-45 opacity-100">'),
	j('button:disabled { opacity', ': 0.45; }'),
	j('<button class="data-[disabled]:opacity', '-45 aria-disabled:opacity-45">'),
	j('<p class="text-slate bg-lime text-amber not-ital', 'ic rounded-sm">'),
	j('<p class="text', '-14/6">'),
	'{#each items as item}{/each} &#123; <a href="#main">',
	j('<span class="wordmark font-mono">'),
	j('<div class="animate-pulse transition-colors">')
])('the guard allows %s', (sample) => {
	expect(scan('sample.svelte', sample)).toEqual([]);
});
