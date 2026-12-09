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
	// Every rule of agent-rbac.json shows: its resources and its verbs.
	expect(rules.length).toBeGreaterThan(0);
	for (const rule of rules as {
		resources: string[];
		verbs: string[];
		resourceNames?: string[];
	}[]) {
		for (const word of [...rule.resources, ...rule.verbs, ...(rule.resourceNames ?? [])]) {
			expect(words).toContain(word);
		}
	}
	// The trust text comes before the command that installs the agent.
	expect(words.indexOf(TRUST)).toBeLessThan(words.indexOf('helm install'));
});
