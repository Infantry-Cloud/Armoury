// Story 3.2 chart render tests (AC 1, NFR9, NFR4): the agent reads pods and their owners with list and watch only, writes only its own identity Secret, pulls from a mirror, and the rules on screen are the rendered rules.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { AGENT_IMAGE, CHART, IMAGES, REPO, agent, environment, ofKind, only, podSpec, render, tool } from './chart-render.mjs';

const READS = ['|pods|list', '|pods|watch', 'apps|replicasets|list', 'apps|replicasets|watch', 'batch|jobs|list', 'batch|jobs|watch'];
const IDENTITY_SECRET = 'armoury-agent-credentials';
const agentContainer = (docs) => only(podSpec(agent(docs)).containers, 'agent container');

// Each rule as `group|resource|verb` (and `|name` when it names objects), one entry per combination.
function flatten(rules) {
	const entries = [];
	for (const rule of rules) {
		assert.equal(rule.nonResourceURLs, undefined, `rule ${JSON.stringify(rule)} names no URL`);
		for (const group of rule.apiGroups ?? [])
			for (const resource of rule.resources ?? [])
				for (const verb of rule.verbs ?? []) {
					const names = rule.resourceNames ?? [];
					if (names.length === 0) entries.push(`${group}|${resource}|${verb}`);
					for (const name of names) entries.push(`${group}|${resource}|${verb}|${name}`);
				}
	}
	return [...new Set(entries)].sort();
}

// The rules bound to the agent ServiceAccount, by the kind of binding that grants them.
function boundRules(docs) {
	const account = podSpec(agent(docs)).serviceAccountName;
	const bound = (binding) => (binding.subjects ?? []).some((subject) => subject.kind === 'ServiceAccount' && subject.name === account);
	const rulesOf = (bindingKind) =>
		ofKind(docs, bindingKind)
			.filter(bound)
			.flatMap((binding) => {
				const role = only(
					ofKind(docs, binding.roleRef.kind).filter((doc) => doc.metadata.name === binding.roleRef.name),
					`${binding.roleRef.kind} ${binding.roleRef.name}`
				);
				return role.rules ?? [];
			});
	return { cluster: flatten(rulesOf('ClusterRoleBinding')), namespace: flatten(rulesOf('RoleBinding')) };
}

const identityRules = (name) => [`|secrets|get|${name}`, `|secrets|patch|${name}`];

test('the agent reads only pods and their owners with list and watch', () => {
	// Cluster scope (the default): the reads come from a ClusterRole, the identity from a namespaced Role.
	const clusterScope = render();
	const cluster = boundRules(clusterScope.docs);
	assert.deepEqual(cluster.cluster, [...READS].sort(), 'the ClusterRole rules of the agent');
	assert.deepEqual(cluster.namespace, identityRules(IDENTITY_SECRET), 'the namespaced rules of the agent');
	assert.ok(!environment(clusterScope.docs, agentContainer(clusterScope.docs)).get('ARMOURY_WATCH_NAMESPACE'), 'cluster scope watches every namespace');

	// Namespace scope (an Okteto namespace): the same reads in a Role, and nothing cluster-wide.
	const namespaceScope = render('--set', 'agent.watch.scope=namespace');
	const scoped = boundRules(namespaceScope.docs);
	assert.deepEqual(scoped.cluster, [], 'no ClusterRole in namespace scope');
	assert.deepEqual(scoped.namespace, [...READS, ...identityRules(IDENTITY_SECRET)].sort());
	assert.equal(environment(namespaceScope.docs, agentContainer(namespaceScope.docs)).get('ARMOURY_WATCH_NAMESPACE'), 'armoury', 'the agent watches its own namespace');
	assert.deepEqual(ofKind(namespaceScope.docs, 'ClusterRole').concat(ofKind(namespaceScope.docs, 'ClusterRoleBinding')).map((doc) => doc.metadata.name), []);

	// Any other scope refuses the render, so a typo never widens the rights.
	const refused = spawnSync('helm', ['template', 'armoury', CHART, '--namespace', 'armoury', ...IMAGES, '--set', 'agent.watch.scope=everything'], { cwd: REPO, encoding: 'utf8', timeout: 60_000 });
	assert.notEqual(refused.status, 0, 'agent.watch.scope=everything renders');
	assert.match(refused.stderr, /agent\.watch\.scope|watch\.scope/);
});

test('the agent writes only its own identity Secret, which the chart makes empty and keeps', () => {
	const { docs } = render();
	const secret = only(
		ofKind(docs, 'Secret').filter((doc) => doc.metadata.name === IDENTITY_SECRET),
		`Secret ${IDENTITY_SECRET}`
	);
	assert.equal(secret.metadata.annotations?.['helm.sh/resource-policy'], 'keep', 'an uninstall keeps the identity');
	assert.equal(secret.data, undefined, 'the chart writes no identity data');
	assert.equal(secret.stringData, undefined, 'the chart writes no identity data');
	assert.equal(environment(docs, agentContainer(docs)).get('ARMOURY_IDENTITY_SECRET'), IDENTITY_SECRET);
	// No create, update or delete anywhere: only get and patch, on that one Secret.
	const { cluster, namespace } = boundRules(docs);
	const writes = [...cluster, ...namespace].filter((entry) => !READS.includes(entry));
	assert.deepEqual(writes, identityRules(IDENTITY_SECRET));
});

test('a mirror image ref renders for an air-gapped install', () => {
	const mirror = `mirror.internal.example:5000/security/armoury-agent@sha256:${'1'.repeat(64)}`;
	const { docs } = render('--set', `agent.image.ref=${mirror}`);
	const workloads = ofKind(docs, 'Deployment').filter((doc) => podSpec(doc).containers.some((container) => container.image === mirror));
	assert.equal(only(workloads, 'agent Deployment from the mirror').metadata.name, 'armoury-agent');
});

test('the rules on screen are the rendered rules of the one-liner install', () => {
	const shown = JSON.parse(readFileSync(join(REPO, 'web/src/lib/clusters/agent-rbac.json'), 'utf8'));
	assert.ok(Array.isArray(shown), 'agent-rbac.json is a list of Kubernetes PolicyRules');
	// The one-liner installs the agent chart alone, as release armoury-agent in cluster scope.
	const yaml = tool('helm', ['template', 'armoury-agent', `${CHART}/charts/agent`, '--namespace', 'armoury-agent', '--set', `image.ref=${AGENT_IMAGE}`]);
	const docs = JSON.parse(tool('yq', ['ea', '-o=json', '[.]', '-'], yaml)).filter(Boolean);
	const { cluster, namespace } = boundRules(docs);
	assert.deepEqual(flatten(shown), [...cluster, ...namespace].sort());
});
