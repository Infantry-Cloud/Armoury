// Story 3.1 chart render tests: the agent's address and enrollment token, its one Secret right, and the agent listener settings of the control plane.
// Story 3.2: the chart makes the identity Secret, so the agent has no `create`; the control plane gets the one-liner address.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { CHART, REPO, agent, armouryContainer, controlPlane, environment, migrationJob, ofKind, only, podSpec, render, secretNames } from './chart-render.mjs';

const ADDRESS = 'agents.armoury.example:8443';
// The form of a real token; the value is a probe.
const TOKEN = `armoury-enroll-v1.${'A'.repeat(43)}.${'B'.repeat(42)}A`;
const ENROLLING = ['--set', `agent.controlPlane.address=${ADDRESS}`, '--set', `agent.enrollment.token=${TOKEN}`];
const agentContainer = (docs) => only(podSpec(agent(docs)).containers, 'agent container');
const secretValues = (secret) => [...Object.values(secret.stringData ?? {}), ...Object.values(secret.data ?? {}).map((value) => Buffer.from(value, 'base64').toString())];
const namesSecrets = (rule) => (rule.resources ?? []).some((resource) => resource === 'secrets' || resource === '*');

test('agent gets the control-plane address as a value and the token from a Secret', () => {
	const { docs } = render(...ENROLLING);
	const env = [...environment(docs, agentContainer(docs))];

	const [name] = only(
		env.filter(([, value]) => value === ADDRESS),
		'agent variable with the control-plane address'
	);
	assert.equal(name, 'ARMOURY_CONTROL_PLANE_ADDRESS', 'the name that agent/src/identity reads');

	const holder = only(
		ofKind(docs, 'Secret').filter((secret) => secretValues(secret).includes(TOKEN)),
		'Secret with the enrollment token'
	);
	const [tokenName] = only(
		env.filter(([, value]) => value === `secret:${holder.metadata.name}`),
		'agent variable from the token Secret'
	);
	assert.equal(tokenName, 'ARMOURY_ENROLLMENT_TOKEN', 'the name that agent/src/identity reads');
	// The token is in that Secret only: not in the Pod template, a ConfigMap or an annotation.
	const others = docs.filter((doc) => doc !== holder).filter((doc) => JSON.stringify(doc).includes(TOKEN));
	assert.deepEqual(
		others.map((doc) => `${doc.kind}/${doc.metadata.name}`),
		[]
	);
	// The control plane never reads the agent's token.
	for (const workload of [controlPlane(docs), migrationJob(docs)]) {
		assert.ok(!secretNames(podSpec(workload)).has(holder.metadata.name), `${workload.kind} ${workload.metadata.name} reads no enrollment token`);
	}
});

test('agent may write one Secret of its own, in its namespace only', () => {
	const { docs } = render();
	const spec = podSpec(agent(docs));
	const bound = (binding) => (binding.subjects ?? []).some((subject) => subject.kind === 'ServiceAccount' && subject.name === spec.serviceAccountName);

	const binding = only(ofKind(docs, 'RoleBinding').filter(bound), 'RoleBinding of the agent ServiceAccount');
	assert.equal(binding.roleRef.kind, 'Role', 'a namespaced Role, not a ClusterRole');
	const role = only(
		ofKind(docs, 'Role').filter((doc) => doc.metadata.name === binding.roleRef.name),
		'Role of the agent'
	);
	assert.ok(role.rules.length > 0, 'the Role has rules');
	const verbs = new Set();
	const named = new Set();
	for (const rule of role.rules) {
		assert.deepEqual(rule.apiGroups, [''], 'core API group only');
		assert.deepEqual(rule.resources, ['secrets'], 'Secrets only');
		// Every verb names the one identity Secret, which the chart makes: the agent never creates one.
		assert.equal(rule.resourceNames?.length, 1, `rule ${JSON.stringify(rule)} names one Secret`);
		named.add(rule.resourceNames[0]);
		for (const verb of rule.verbs) verbs.add(verb);
	}
	assert.deepEqual([...verbs].sort(), ['get', 'patch'], 'the agent reads and patches its identity: no create, update, list, watch or delete');
	const identity = only([...named], 'identity Secret name');
	assert.equal(environment(docs, agentContainer(docs)).get('ARMOURY_IDENTITY_SECRET'), identity, 'the agent stores its identity in the Secret that its Role names');
	// With both in one namespace, the agent must not reach the master key or a database password.
	for (const workload of [controlPlane(docs), migrationJob(docs)]) {
		assert.ok(!secretNames(podSpec(workload)).has(identity), `${identity} is not a Secret of ${workload.kind} ${workload.metadata.name}`);
	}

	// No cluster-wide right on Secrets, in any render: Story 3.2 adds a ClusterRole for pods and their owners.
	for (const args of [[], ENROLLING]) {
		const clusterWide = ofKind(render(...args).docs, 'ClusterRole').filter((doc) => (doc.rules ?? []).some(namesSecrets));
		assert.deepEqual(
			clusterWide.map((doc) => doc.metadata.name),
			[],
			'no ClusterRole names Secrets'
		);
	}
	assert.equal(agentContainer(docs).securityContext.readOnlyRootFilesystem, true, 'the identity is in the Secret, not on disk');
});

test('a new enrollment token rolls the agent Pod, so the agent reads it', () => {
	const annotations = (token) => agent(render('--set', `agent.controlPlane.address=${ADDRESS}`, '--set', `agent.enrollment.token=${token}`).docs).spec.template.metadata.annotations ?? {};
	const first = annotations(TOKEN);
	assert.notDeepEqual(annotations(TOKEN.replace('A.', 'C.')), first);
	assert.deepEqual(annotations(TOKEN), first, 'the same token keeps the Pod');
	// The old Pod stops first, so two Pods never write the one identity Secret.
	assert.equal(agent(render('--set', `agent.controlPlane.address=${ADDRESS}`).docs).spec.strategy?.type, 'Recreate');
});

test('control plane gets the agent listener address, the lifetimes and the connection thresholds', () => {
	const settings = (...args) => {
		const { docs } = render(...args);
		const env = environment(docs, armouryContainer(controlPlane(docs)));
		return ['ARMOURY_AGENT_LISTEN_ADDR', 'ARMOURY_AGENT_CERTIFICATE_LIFETIME', 'ARMOURY_AGENT_TOKEN_LIFETIME', 'ARMOURY_AGENT_ADDRESS', 'ARMOURY_AGENT_STALE_AFTER', 'ARMOURY_AGENT_DISCONNECTED_AFTER'].map((name) => env.get(name));
	};
	// 30 days and 1 hour are the defaults (architecture, Agent enrollment and identity); the one-liner
	// address defaults to the in-cluster Service (Story 3.2); stale after 5 min, disconnected after 60 min (Story 3.3).
	assert.deepEqual(settings(), ['0.0.0.0:8443', '720h', '1h', 'armoury-agent-port.armoury.svc:8443', '5m', '60m']);
	const changed = ['control-plane.agentPort.port=9443', 'control-plane.agentPort.certificateLifetime=24h', 'control-plane.agentPort.tokenLifetime=15m', 'control-plane.agentPort.staleAfter=10m', 'control-plane.agentPort.disconnectedAfter=2h'].flatMap((value) => ['--set', value]);
	assert.deepEqual(settings(...changed), ['0.0.0.0:9443', '24h', '15m', 'armoury-agent-port.armoury.svc:9443', '10m', '2h']);
	assert.equal(settings('--set', `control-plane.agentPort.address=${ADDRESS}`)[3], ADDRESS);
});

test('README documents the agent values, the one Secret and TLS inspection', () => {
	// One space for each run of white space, so a wrapped sentence still matches.
	const readme = readFileSync(join(REPO, CHART, 'README.md'), 'utf8').replace(/\s+/g, ' ');
	for (const words of [
		'agent.controlPlane.address',
		'agent.enrollment.token',
		'control-plane.agentPort.certificateLifetime',
		'control-plane.agentPort.tokenLifetime',
		'control-plane.agentPort.staleAfter',
		'control-plane.agentPort.disconnectedAfter',
		'control-plane.agentPort.address',
		'agent.watch.scope',
		// Story 3.2 (DW-121): the trust text of Settings → Connections.
		'Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own.',
		// The installer's rights in cluster scope, and what stays after an uninstall.
		'needs the right to create cluster-scoped RBAC objects',
		'revoke the cluster in Settings → Connections, then delete that Secret',
		'TLS inspection'
	]) {
		assert.ok(readme.includes(words), `the README names ${words}`);
	}
});
