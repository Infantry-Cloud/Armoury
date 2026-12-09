// Story 3.2 chart render tests (AC 1, NFR9, NFR4): the agent reads pods and their owners with list and watch only, writes only its own identity Secret, pulls from a mirror, and the rules and the one-liner on screen match the rendered chart.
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

// The agent chart alone, as the one-liner installs it: `release` in `namespace`, cluster scope, with `values` as `--set key=value`.
function agentAlone(release, namespace, values = {}) {
	const sets = Object.entries({ 'image.ref': AGENT_IMAGE, ...values }).flatMap(([key, value]) => ['--set', `${key}=${value}`]);
	const yaml = tool('helm', ['template', release, `${CHART}/charts/agent`, '--namespace', namespace, ...sets]);
	return JSON.parse(tool('yq', ['ea', '-o=json', '[.]', '-'], yaml)).filter(Boolean);
}

// The rules bound to the agent ServiceAccount of the release `namespace`, by the kind of binding that grants them.
function boundRules(docs, namespace = 'armoury') {
	const account = podSpec(agent(docs)).serviceAccountName;
	const bound = (binding) =>
		(binding.subjects ?? []).some((subject) => {
			if (subject.kind !== 'ServiceAccount' || subject.name !== account) return false;
			// A subject in another namespace binds nothing: the agent would get 403 on every list.
			assert.equal(subject.namespace, namespace, `${binding.kind} ${binding.metadata.name} names the ServiceAccount of the release namespace`);
			return true;
		});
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

	// Any other scope refuses the render, so a typo never widens the rights; an empty or null value too.
	for (const scope of ['everything', '', 'null']) {
		const refused = spawnSync('helm', ['template', 'armoury', CHART, '--namespace', 'armoury', ...IMAGES, '--set', `agent.watch.scope=${scope}`], { cwd: REPO, encoding: 'utf8', timeout: 60_000 });
		assert.notEqual(refused.status, 0, `agent.watch.scope=${scope} renders`);
		assert.match(refused.stderr, /agent\.watch\.scope|watch\.scope/);
	}
});

test('two cluster-scope installs never share a ClusterRole name', () => {
	const names = (release, namespace) => ['ClusterRole', 'ClusterRoleBinding'].map((kind) => only(ofKind(agentAlone(release, namespace), kind), kind).metadata.name);
	// With a hyphen between them, both installs would get `a-b-c-agent-workloads`; a namespace holds no colon.
	assert.deepEqual(names('c-agent', 'a-b'), ['a-b:c-agent-workloads', 'a-b:c-agent-workloads']);
	assert.deepEqual(names('b-c-agent', 'a'), ['a:b-c-agent-workloads', 'a:b-c-agent-workloads']);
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

const onScreen = (file) => JSON.parse(readFileSync(join(REPO, 'web/src/lib/clusters', file), 'utf8'));

test('the rules on screen are the rendered rules of the one-liner install', () => {
	const shown = onScreen('agent-rbac.json');
	assert.ok(Array.isArray(shown), 'agent-rbac.json is a list of Kubernetes PolicyRules');
	// The one-liner installs the agent chart alone, with its release and namespace, in cluster scope.
	const install = onScreen('agent-install.json');
	const { cluster, namespace } = boundRules(agentAlone(install.release, install.namespace), install.namespace);
	assert.deepEqual(flatten(shown), [...cluster, ...namespace].sort());
	// The reach on screen is the kind that grants the rule: `cluster` a ClusterRole, `namespace` a Role.
	for (const rule of shown) assert.match(rule.scope ?? '', /^(cluster|namespace)$/, `rule ${JSON.stringify(rule)} names its scope`);
	// `flatten` reads the PolicyRule keys only, so the comparison is without `scope`.
	const scoped = (scope) => flatten(shown.filter((rule) => rule.scope === scope));
	assert.deepEqual(scoped('cluster'), cluster, 'the rules shown as "in every namespace" are the ClusterRole rules');
	assert.deepEqual(scoped('namespace'), namespace, 'the rules shown as "in its own namespace" are the Role rules');
});

test('the one-liner on screen sets the values that the agent chart reads', () => {
	const install = onScreen('agent-install.json');
	const address = 'agents.armoury.example:8443';
	const token = `armoury-enroll-v1.${'A'.repeat(43)}.${'B'.repeat(43)}`;
	const docs = agentAlone(install.release, install.namespace, { [install.values.address]: address, [install.values.token]: token });
	const settings = environment(docs, agentContainer(docs));
	// A renamed chart value would leave these empty, and the agent would wait and never enrol.
	assert.equal(settings.get('ARMOURY_CONTROL_PLANE_ADDRESS'), address, `--set ${install.values.address} reaches the agent`);
	const reference = settings.get('ARMOURY_ENROLLMENT_TOKEN') ?? '';
	assert.match(reference, /^secret:.+/, `--set ${install.values.token} gives the agent an enrollment Secret`);
	const secret = only(
		ofKind(docs, 'Secret').filter((doc) => doc.metadata.name === reference.slice('secret:'.length)),
		'enrollment Secret'
	);
	const held = secret.stringData?.token ?? Buffer.from(secret.data?.token ?? '', 'base64').toString('utf8');
	assert.equal(held, token, 'the enrollment Secret holds the token');
});
