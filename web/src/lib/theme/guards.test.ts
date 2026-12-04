// Stories 1.5, 1.7 and 1.9 (UX-DR1 to UX-DR4, UX-DR34, UX-DR36): web/src holds no banned colour, size, family, weight, opacity,
// motion, second modal, drawer, in-product notification, lime outside its jobs, a compact toggle, grade in a list row or celebratory animation.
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
		j('import { prefersReduced', "Motion } from 'svelte/mo", "tion';")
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
	j('<p class="text-slate bg-forest text-amber not-ital', 'ic rounded-sm">'),
	j('<p class="text', '-14/6">'),
	'{#each items as item}{/each} &#123; <a href="#main">',
	j('<span class="wordmark font-mono">'),
	j('<div class="animate-pulse transition-colors">')
])('the guard allows %s', (sample) => {
	expect(scan('sample.svelte', sample)).toEqual([]);
});

const ROUTE = 'routes/x/+page.svelte';
const DENSITY_RULE = j('dens', 'ity toggle');
const NOTIFICATION_RULE = j('toa', 'st or in-product notification');

test.each([
	[
		'modal outside the shared Overlay',
		ROUTE,
		j("import * as Dialog from '$lib/components/ui/dia", "log';")
	],
	[
		'modal outside the shared Overlay',
		'lib/design/Thing.svelte',
		j('import { Dia', "log } from 'bits-ui';")
	],
	['modal outside the shared Overlay', ROUTE, j('import { AlertDia', "log as A } from 'bits-ui';")],
	[
		'modal outside the shared Overlay',
		ROUTE,
		j('import Over', "lay from '$lib/design/Over", "lay.svelte';")
	],
	['drawer or stacked modal', ROUTE, j("import { Drawer } from 'vaul", "-svelte';")],
	['drawer or stacked modal', ROUTE, j("import * as Sheet from '$lib/components/ui/sh", "eet';")],
	[
		'drawer or stacked modal',
		ROUTE,
		j("import * as A from '$lib/components/ui/alert", "-dialog';")
	],
	[NOTIFICATION_RULE, ROUTE, j('toa', "st.error('Save failed');")],
	[NOTIFICATION_RULE, ROUTE, j('toa', "st('Saved');")],
	[NOTIFICATION_RULE, ROUTE, j('import { Toa', "ster } from 'svelte-son", "ner';")],
	[NOTIFICATION_RULE, ROUTE, j('<Toa', 'ster />')],
	[NOTIFICATION_RULE, ROUTE, j("import * as T from '$lib/components/ui/toa", "st';")],
	['lime outside its agreed jobs', ROUTE, j('<span class="bg-li', 'me">')],
	['lime outside its agreed jobs', ROUTE, j('<p class="text-li', 'me">')],
	['lime outside its agreed jobs', ROUTE, j('<p class="bg-primary', '/50">')],
	['lime outside its agreed jobs', ROUTE, j('<p class="text-pri', 'mary">')],
	['lime outside its agreed jobs', ROUTE, j('<p class="ring-sidebar-ri', 'ng">')],
	['lime outside its agreed jobs', ROUTE, j('<p class="bg-lime-wa', 'sh">')],
	['lime outside its agreed jobs', ROUTE, j('p { color: var(--li', 'me); }')],
	['lime outside its agreed jobs', ROUTE, j('p { color: var(--pri', 'mary); }')],
	[
		'lime outside its agreed jobs',
		ROUTE,
		j('<a class="bg-canvas focus-visible:outline-li', 'me">')
	],
	['lime outside its agreed jobs', 'lib/design/Sidebar.svelte', j('<a class="hover:bg-li', 'me">')],
	['lime outside its agreed jobs', 'lib/design/Sidebar.svelte', j('<a class="border-li', 'me">')],
	['lime outside its agreed jobs', ROUTE, j('<p class="data-[state=open]:bg-pri', 'mary">')],
	[DENSITY_RULE, ROUTE, j('let dens', 'ity = 1;')],
	[DENSITY_RULE, ROUTE, j('<button>Comp', 'act</button>')],
	[DENSITY_RULE, ROUTE, j("const options = [{ label: 'Comp", "act' }];")],
	['grade in a list row', 'lib/software/SoftwareRow.svelte', j('<span>{gr', 'ade}</span>')],
	[
		'grade in a list row',
		ROUTE,
		j('<div role="row"><span class="text-d', 'q">{score}</span></div>')
	],
	['grade in a list row', ROUTE, j('<tr><td>{dataQual', 'ity}</td></tr>')],
	['celebratory animation', ROUTE, j('<div class="anim', 'ate-bounce">')],
	['celebratory animation', ROUTE, j('<div class="anim', 'ate-spin">')],
	['celebratory animation', ROUTE, j('<div class="anim', 'ate-in">')],
	['celebratory animation', ROUTE, j('<div class="fa', 'de-in-0">')],
	['celebratory animation', ROUTE, j('<div class="zo', 'om-out-95">')],
	['celebratory animation', ROUTE, j('<div class="sli', 'de-in-from-top-2">')],
	['celebratory animation', ROUTE, j('@keyfr', 'ames pop {}')],
	['celebratory animation', ROUTE, j('conf', 'etti();')],
	['celebratory animation', ROUTE, j("import { fade } from 'svelte/trans", "ition';")],
	['celebratory animation', ROUTE, j("import { flip } from 'svelte/ani", "mate';")],
	['celebratory animation', ROUTE, j('<div transi', 'tion:fade>')],
	['celebratory animation', ROUTE, j('<li anim', 'ate:flip>')],
	['celebratory animation', ROUTE, j('<p i', 'n:fly>')],
	['celebratory animation', ROUTE, j('<p ou', 't:fade>')]
])('the guard reports %s in %s: %s', (rule, file, sample) => {
	expect(scan(file, sample).map((violation) => violation.rule)).toContain(rule);
});

test.each([
	[
		j('lib/design/Over', 'lay.svelte'),
		j("import * as Dialog from '$lib/components/ui/dia", "log';")
	],
	[
		j('lib/components/ui/dia', 'log/dialog.svelte'),
		j('import { Dia', "log as D } from 'bits-ui';")
	],
	['lib/command/Palette.svelte', j('import Over', "lay from '$lib/design/Over", "lay.svelte';")],
	['lib/components/ui/dropdown-menu/x.svelte', "import { DropdownMenu as P } from 'bits-ui';"],
	['lib/design/InlineError.svelte', '<p role="alert">{message}</p>'],
	[ROUTE, j('<button class="bg-pri', 'mary text-primary-foreground hover:bg-lime-ho', 'ver">')],
	[ROUTE, j('<a class="bg-forest text-on-forest focus-visible:outline-li', 'me">')],
	[ROUTE, j("active ? 'bg-forest focus-visible:outline-li", "me' : 'text-text'")],
	['lib/design/Sidebar.svelte', j('<a class="bg-li', 'me text-ink">')],
	['lib/design/Sidebar.svelte', j('<div class="bg-ink [&_*:focus-visible]:outline-li', 'me">')],
	['lib/design/Sidebar.svelte', j('<path class="fill-li', 'me" />')],
	[ROUTE, j('<p class="selection:bg-li', 'me">')],
	['lib/exposure/ExposureMap.svelte', j('<circle class="fill-li', 'me" />')],
	['lib/design/AllClear.svelte', j('<div class="bg-lime-wa', 'sh ring-lime-ri', 'ng">')],
	[
		'lib/design/UserMenu.svelte',
		'<UserMenu {user} compact />\n<span class={compact ? "p-1" : "px-2"}>'
	],
	[ROUTE, j('<p>{gr', 'ade}</p><p>Data qual', 'ity</p>')],
	[ROUTE, '<div class="animate-pulse animate-none transition-colors">'],
	[ROUTE, '<style>p { transition: none; }</style><p>Sign in: now</p>'],
	['routes/layout.css', "@import 'tw-animate-css';"]
])('the guard allows, in %s, %s', (file, sample) => {
	expect(scan(file, sample)).toEqual([]);
});
