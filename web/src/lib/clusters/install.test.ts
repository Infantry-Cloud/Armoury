// Story 3.2 (AC 6, UX-DR28, UX-DR42): the agent install block shows the helm one-liner with the address and the token, the trust text and the exact rules with their reach before install, with Copy.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import AgentInstall from './AgentInstall.svelte';
import AgentRules from './AgentRules.svelte';
import rules from './agent-rbac.json';
import { oneLiner } from './install';

const ADDRESS = 'armoury-agent-port.armoury.svc:8443';
const TOKEN = `armoury-enroll-v1.${'A'.repeat(43)}.${'B'.repeat(42)}A`;
const TRUST =
	'Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own.';
/** Each rule with its reach: the reads are cluster-wide, the Secret is in the agent's namespace. */
const RULE_LINES = [
	'list, watch on pods in every namespace',
	'list, watch on apps/replicasets in every namespace',
	'list, watch on batch/jobs in every namespace',
	'get, patch on secrets named armoury-agent-credentials in its own namespace'
];
const items = (html: string) =>
	[...html.matchAll(/<li\b[^>]*>([\s\S]*?)<\/li>/g)].map(([, inner]) => text(inner));

test('the one-liner holds the address and the token', () => {
	expect(oneLiner(ADDRESS, TOKEN)).toBe(
		'helm install armoury-agent oci://ghcr.io/infantry-cloud/charts/armoury-agent' +
			' --namespace armoury-agent --create-namespace' +
			` --set controlPlane.address=${ADDRESS} --set enrollment.token=${TOKEN}`
	);
});

test('the trust text and the rules show before install, with the one-liner in a code block with Copy', () => {
	const html = render(AgentInstall, { props: { address: ADDRESS, token: TOKEN } }).body;
	const code = [...html.matchAll(/<code\b[^>]*>([\s\S]*?)<\/code>/g)].map(([, inner]) =>
		text(inner)
	);
	expect(code).toContain(oneLiner(ADDRESS, TOKEN));
	expect(controls(html)).toContain('button:Copy');
	expect(html).toMatch(/<button[^>]*aria-label="Copy the install command"/);
	const words = text(html);
	expect(words).toContain(TRUST);
	// Every rule of agent-rbac.json shows as one line, with its group, verbs, names and reach.
	expect(rules.length).toBe(4);
	expect(items(html)).toEqual(RULE_LINES);
	// The trust text comes before the command that installs the agent.
	expect(words.indexOf(TRUST)).toBeLessThan(words.indexOf('helm install'));
});

test('the trust text and the rules stand alone, and a caller that shows them gets a block without them', () => {
	const alone = render(AgentRules).body;
	expect(text(alone)).toContain(TRUST);
	expect(items(alone)).toEqual(RULE_LINES);
	expect(controls(alone)).toEqual([]);
	const block = render(AgentInstall, { props: { address: ADDRESS, token: TOKEN, rules: false } });
	expect(text(block.body)).not.toContain(TRUST);
	expect(items(block.body)).toEqual([]);
	expect(text(block.body)).toContain(oneLiner(ADDRESS, TOKEN));
});

test('a long command scrolls in a paper block that the keyboard reaches, and Copy stays beside it (UX-DR42)', () => {
	const html = render(AgentInstall, { props: { address: ADDRESS, token: TOKEN } }).body;
	const block =
		/<div\b([^>]*)>\s*<code\b([^>]*)>[^<]*<\/code>\s*<\/div>\s*(?:<!--[^-]*-->\s*)*<button\b/.exec(
			html
		);
	const [, scroller = '', code = ''] = block ?? [];
	expect(scroller).toMatch(/class="[^"]*\boverflow-x-auto\b[^"]*\bbg-paper\b/);
	expect(scroller).toMatch(/tabindex="0"/);
	expect(scroller).toMatch(/aria-label="The install command"/);
	expect(code).toMatch(/class="[^"]*\bfont-mono\b[^"]*\btext-12\b[^"]*\bwhitespace-nowrap\b/);
	// The command is never cut or broken inside a token.
	expect(html).not.toMatch(/break-all|truncate|text-ellipsis|overflow-hidden/);
});

test('an unknown address shows a placeholder and how to fill it, never a blank value', () => {
	const html = render(AgentInstall, { props: { address: ' ', token: TOKEN } }).body;
	// svelte/server escapes `<` and `>` in text.
	const words = text(html).replaceAll('&lt;', '<').replaceAll('&gt;', '>');
	expect(words).toContain(oneLiner('<agent-port-address>', TOKEN));
	expect(words).not.toContain('controlPlane.address= ');
	expect(words).toContain('control-plane.agentPort.address');
});

// Story 3.4 (DW-127): the default address is the in-cluster Service, which an agent in another cluster cannot dial.
test('a .svc address says that it works only inside the control plane’s cluster', () => {
	const NOTE = /works only inside the control plane[’']s cluster/;
	const words = (address: string) =>
		text(render(AgentInstall, { props: { address, token: TOKEN } }).body);
	for (const address of [ADDRESS, 'armoury-agent-port.armoury.svc.cluster.local:8443']) {
		expect(words(address), address).toMatch(NOTE);
	}
	for (const address of ['agents.armoury.example:8443', 'agents.external.example:443']) {
		expect(words(address), address).not.toMatch(NOTE);
	}
});
