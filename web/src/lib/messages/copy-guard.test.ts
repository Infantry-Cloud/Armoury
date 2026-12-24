// Story 1.7 (UX-DR33): web/src has no hard-coded user-facing string outside the message catalogue.
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';
import { scan, scanSources, sourceFiles } from './copy-guard';

const SRC = fileURLToPath(new URL('../../', import.meta.url));

test('web/src has no hard-coded copy', () => {
	const files = sourceFiles(SRC);
	expect(files).toContain('lib/design/Sidebar.svelte');
	expect(files).toContain('lib/auth/session.ts');
	expect(files.some((file) => /catalogue\.ts$|\.test\.ts$|^lib\/api\//.test(file))).toBe(false);
	expect(scanSources(SRC)).toEqual([]);
});

test.each([
	['template text', 'Component.svelte', '<p>Hello</p>'],
	['template text', 'Component.svelte', '<kbd>⌘K</kbd>'],
	['template text', 'Component.svelte', '<svg><text x="1">Critical</text></svg>'],
	[
		'template text',
		'Component.svelte',
		'<svelte:head><title>{title} · Armoury</title></svelte:head>'
	],
	['static aria-label', 'Component.svelte', '<nav aria-label="Main"></nav>'],
	['static aria-label', 'Component.svelte', '<nav aria-label={"main menu"}></nav>'],
	['static title', 'Component.svelte', '<Surface title="Home" summary={x} />'],
	['static summary', 'Component.svelte', '<Surface title={x} summary="nothing yet." />'],
	['static alt', 'Component.svelte', '<img src="/a.png" alt="a shield" />'],
	['static placeholder', 'Component.svelte', '<input placeholder="Find a package" />'],
	['static message', 'Component.svelte', '<InlineError message={`Went ${x}`} />'],
	['static label', 'Component.svelte', '<Field label="Name {x}" />'],
	['copy-like literal', 'Component.svelte', "<script>const t = 'Light';</script>"],
	[
		'copy-like literal',
		'Component.svelte',
		"<script>let e = $state('');\ne = 'Sign-out did not work.';</script>"
	],
	['copy-like literal', 'Component.svelte', "{@render rows([['Bootstrap admin', value]])}"],
	['copy-like literal', 'Component.svelte', "{@const word = 'Off'}"],
	[
		'copy-like literal',
		'Component.svelte',
		"<button onclick={() => (error = 'Try again')}></button>"
	],
	['copy-like literal', 'module.ts', "export const NAV = [{ label: 'Home', href: '/' }];"],
	['copy-like literal', 'module.ts', "error(404, 'There is no such settings panel.');"],
	['copy-like literal', 'module.ts', 'const words = `Nobody holds ${role}`;'],
	['copy-like literal', 'module.ts', "const off = 'SSO is off';"],
	['copy-like literal', 'module.ts', "const found = '3 findings found';"],
	['copy-like literal', 'module.ts', 'const words = `OIDC users whose ${c} claim has ${v}`;'],
	['copy-like literal', 'module.ts', 'const limit = `${n} failed sign-ins in ${w}`;'],
	['static aria-label', 'Component.svelte', '<nav aria-label={open ? "main menu" : x}></nav>'],
	['static heading', 'Component.svelte', '<Panel heading="Access denied" />'],
	['static hint', 'Component.svelte', '<Field hint={"Lower case only"} />'],
	['static value', 'Component.svelte', '<input type="submit" value="Save changes" />']
])('the guard reports %s in %s: %s', (rule, file, sample) => {
	expect(scan(file, sample).map((violation) => violation.rule)).toContain(rule);
});

test.each([
	['Component.svelte', '<p>{message}</p><span>·</span><span>.</span>'],
	[
		'Component.svelte',
		'<a href="/settings/{slug}" class="flex text-15" aria-current="page">{label}</a>'
	],
	[
		'Component.svelte',
		'<!-- A comment with Words. --><p class={active ? "bg-forest" : "text-text"}></p>'
	],
	[
		'Component.svelte',
		"<script lang=\"ts\">import Search from '@lucide/svelte/icons/search';\nconsole.error('Sign-out failed', e);</script>"
	],
	['Component.svelte', '<style>p::after { content: "Hi"; }</style>'],
	['module.ts', "import type { User } from '$lib/auth/session';\ntype Role = Schema['Role'];"],
	['module.ts', "throw new Error('GET /api/v1/me answered 500');\nnew Error('Bad thing');"],
	[
		'module.ts',
		"const x = { Label: 1 };\nconst y = 'flex items-center';\nclass A { name = 'ApiError'; }"
	],
	['module.ts', "const method = 'GET';\nconst kind: 'Light' | 'Dark' = theme;"],
	['module.ts', "this.name = 'ApiError';\nconst status = response['Status'];"],
	['module.ts', 'const at = `${method} ${path}`;\nconst css = `flex items-center ${x}`;'],
	['Component.svelte', '<Icon class="size-5 shrink-0" /><option value="dark"></option>'],
	['Component.svelte', '<Panel id="panel-title" kind="flat" href="/settings/{slug}" />']
])('the guard allows %s: %s', (file, sample) => {
	expect(scan(file, sample)).toEqual([]);
});
