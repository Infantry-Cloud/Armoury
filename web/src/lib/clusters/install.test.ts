// Story 3.2 (AC 6, UX-DR28, UX-DR42): the agent install block shows the helm one-liner with the address and the token, the trust text and the exact rules before install, with Copy.
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import { controls, text } from '$lib/design/rendered';
import AgentInstall from './AgentInstall.svelte';
import rules from './agent-rbac.json';
import { oneLiner } from './install';

const ADDRESS = 'armoury-agent-port.armoury.svc:8443';
const TOKEN = `armoury-enroll-v1.${'A'.repeat(43)}.${'B'.repeat(42)}A`;
const TRUST =
	'Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own.';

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
	// Every rule of agent-rbac.json shows as one line, with its group, verbs and names.
	expect(rules.length).toBe(4);
	const lines = [...html.matchAll(/<li\b[^>]*>([\s\S]*?)<\/li>/g)].map(([, inner]) => text(inner));
	expect(lines).toEqual([
		'list, watch on pods',
		'list, watch on apps/replicasets',
		'list, watch on batch/jobs',
		'get, patch on secrets named armoury-agent-credentials'
	]);
	// The trust text comes before the command that installs the agent.
	expect(words.indexOf(TRUST)).toBeLessThan(words.indexOf('helm install'));
});

test('an unknown address shows a placeholder and how to fill it, never a blank value', () => {
	const html = render(AgentInstall, { props: { address: ' ', token: TOKEN } }).body;
	// svelte/server escapes `<` and `>` in text.
	const words = text(html).replaceAll('&lt;', '<').replaceAll('&gt;', '>');
	expect(words).toContain(oneLiner('<agent-port-address>', TOKEN));
	expect(words).not.toContain('controlPlane.address= ');
	expect(words).toContain('control-plane.agentPort.address');
});
