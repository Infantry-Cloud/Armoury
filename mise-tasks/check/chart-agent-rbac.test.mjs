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
const onScreen = (file) => JSON.parse(readFileSync(join(REPO, 'web/src/lib/clusters', file), 'utf8'));
// The values that the one-liner sets: a template may add objects only when they are set.
const INSTALL = onScreen('agent-install.json');
const ONE_LINER = { [INSTALL.values.address]: 'agents.armoury.example:8443', [INSTALL.values.token]: `armoury-enroll-v1.${'A'.repeat(43)}.${'B'.repeat(43)}` };
// The umbrella chart with the same values (none, or those of the one-liner) under `agent.`.
const umbrella = (values, ...args) => render(...Object.entries(values).flatMap(([key, value]) => ['--set', `agent.${key}=${value}`]), ...args);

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
				// An aggregated ClusterRole takes the rules of other roles, which this test cannot see.
				assert.equal(role.aggregationRule, undefined, `${role.kind} ${role.metadata.name} aggregates no rules`);
				return role.rules ?? [];
			});
	return { cluster: flatten(rulesOf('ClusterRoleBinding')), namespace: flatten(rulesOf('RoleBinding')) };
}

const identityRules = (name) => [`|secrets|get|${name}`, `|secrets|patch|${name}`];

test('the agent reads only pods and their owners with list and watch', () => {
	for (const [values, what] of [
		[{}, 'no values'],
		[ONE_LINER, 'the one-liner values']
	]) {
		// Cluster scope (the default): the reads come from a ClusterRole, the identity from a namespaced Role.
		const clusterScope = umbrella(values);
		const cluster = boundRules(clusterScope.docs);
		assert.deepEqual(cluster.cluster, [...READS].sort(), `the ClusterRole rules of the agent, ${what}`);
		assert.deepEqual(cluster.namespace, identityRules(IDENTITY_SECRET), `the namespaced rules of the agent, ${what}`);
		assert.ok(!environment(clusterScope.docs, agentContainer(clusterScope.docs)).get('ARMOURY_WATCH_NAMESPACE'), `cluster scope watches every namespace, ${what}`);

		// Namespace scope (an Okteto namespace): the same reads in a Role, and nothing cluster-wide.
		const namespaceScope = umbrella(values, '--set', 'agent.watch.scope=namespace');
		const scoped = boundRules(namespaceScope.docs);
		assert.deepEqual(scoped.cluster, [], `no ClusterRole in namespace scope, ${what}`);
		assert.deepEqual(scoped.namespace, [...READS, ...identityRules(IDENTITY_SECRET)].sort(), `the Role rules, ${what}`);
		assert.equal(environment(namespaceScope.docs, agentContainer(namespaceScope.docs)).get('ARMOURY_WATCH_NAMESPACE'), 'armoury', `the agent watches its own namespace, ${what}`);
		assert.deepEqual(ofKind(namespaceScope.docs, 'ClusterRole').concat(ofKind(namespaceScope.docs, 'ClusterRoleBinding')).map((doc) => doc.metadata.name), [], `nothing cluster-wide, ${what}`);
	}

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
	// Without a token too: the Okteto deploy hands the token over in its own Secret.
	for (const [values, what] of [
		[{}, 'no values'],
		[ONE_LINER, 'the one-liner values']
	]) {
		const { docs } = umbrella(values);
		const secret = only(
			ofKind(docs, 'Secret').filter((doc) => doc.metadata.name === IDENTITY_SECRET),
			`Secret ${IDENTITY_SECRET}, ${what}`
		);
		assert.equal(secret.metadata.annotations?.['helm.sh/resource-policy'], 'keep', `an uninstall keeps the identity, ${what}`);
		assert.equal(secret.data, undefined, `the chart writes no identity data, ${what}`);
		assert.equal(secret.stringData, undefined, `the chart writes no identity data, ${what}`);
		assert.equal(environment(docs, agentContainer(docs)).get('ARMOURY_IDENTITY_SECRET'), IDENTITY_SECRET);
		// No create, update or delete anywhere: only get and patch, on that one Secret.
		const { cluster, namespace } = boundRules(docs);
		const writes = [...cluster, ...namespace].filter((entry) => !READS.includes(entry));
		assert.deepEqual(writes, identityRules(IDENTITY_SECRET), `the writes of the agent, ${what}`);
	}
});

test('the agent chart alone takes the Story 3.4 values without the agent. prefix and refuses one with it', () => {
	// The one-liner's chart: `agent.proxy.url` is the umbrella's name, and Helm would ignore it here without a word.
	const docs = agentAlone('armoury-agent', 'armoury-agent', { transport: 'long-poll', 'proxy.url': 'http://proxy.corp.example:3128' });
	const alone = environment(docs, agentContainer(docs));
	assert.equal(alone.get('ARMOURY_AGENT_TRANSPORT'), 'long-poll');
	assert.equal(alone.get('ARMOURY_PROXY_URL'), 'secret:armoury-agent-enrollment');
	for (const value of ['agent.proxy.url=http://proxy.corp.example:3128', 'agent.transport=long-poll', 'agent.controlPlane.caBundle=pem']) {
		const refused = spawnSync('helm', ['template', 'armoury-agent', `${CHART}/charts/agent`, '--namespace', 'armoury-agent', '--set', `image.ref=${AGENT_IMAGE}`, '--set', value], { cwd: REPO, encoding: 'utf8', timeout: 60_000 });
		assert.notEqual(refused.status, 0, `${value} renders in the agent chart alone`);
		assert.match(refused.stderr, /without the agent\. prefix/);
	}
});

test('a mirror image ref renders for an air-gapped install', () => {
	const mirror = `mirror.internal.example:5000/security/armoury-agent@sha256:${'1'.repeat(64)}`;
	const { docs } = render('--set', `agent.image.ref=${mirror}`);
	const workloads = ofKind(docs, 'Deployment').filter((doc) => podSpec(doc).containers.some((container) => container.image === mirror));
	assert.equal(only(workloads, 'agent Deployment from the mirror').metadata.name, 'armoury-agent');
});

test('the rules on screen are the rendered rules of the one-liner install', () => {
	const shown = onScreen('agent-rbac.json');
	assert.ok(Array.isArray(shown), 'agent-rbac.json is a list of Kubernetes PolicyRules');
	// The one-liner installs the agent chart alone, with its release, namespace and values, in cluster scope.
	const { cluster, namespace } = boundRules(agentAlone(INSTALL.release, INSTALL.namespace, ONE_LINER), INSTALL.namespace);
	assert.deepEqual(flatten(shown), [...cluster, ...namespace].sort());
	// The reach on screen is the kind that grants the rule: `cluster` a ClusterRole, `namespace` a Role.
	for (const rule of shown) assert.match(rule.scope ?? '', /^(cluster|namespace)$/, `rule ${JSON.stringify(rule)} names its scope`);
	// `flatten` reads the PolicyRule keys only, so the comparison is without `scope`.
	const scoped = (scope) => flatten(shown.filter((rule) => rule.scope === scope));
	assert.deepEqual(scoped('cluster'), cluster, 'the rules shown as "in every namespace" are the ClusterRole rules');
	assert.deepEqual(scoped('namespace'), namespace, 'the rules shown as "in its own namespace" are the Role rules');
});

test('the one-liner on screen sets the values that the agent chart reads', () => {
	const [address, token] = [ONE_LINER[INSTALL.values.address], ONE_LINER[INSTALL.values.token]];
	const docs = agentAlone(INSTALL.release, INSTALL.namespace, ONE_LINER);
	const settings = environment(docs, agentContainer(docs));
	// A renamed chart value would leave these empty, and the agent would wait and never enrol.
	assert.equal(settings.get('ARMOURY_CONTROL_PLANE_ADDRESS'), address, `--set ${INSTALL.values.address} reaches the agent`);
	const reference = settings.get('ARMOURY_ENROLLMENT_TOKEN') ?? '';
	assert.match(reference, /^secret:.+/, `--set ${INSTALL.values.token} gives the agent an enrollment Secret`);
	const secret = only(
		ofKind(docs, 'Secret').filter((doc) => doc.metadata.name === reference.slice('secret:'.length)),
		'enrollment Secret'
	);
	const held = secret.stringData?.token ?? Buffer.from(secret.data?.token ?? '', 'base64').toString('utf8');
	assert.equal(held, token, 'the enrollment Secret holds the token');
});
