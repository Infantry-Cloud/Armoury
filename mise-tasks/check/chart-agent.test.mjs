// Story 3.1 chart render tests: the agent's address and enrollment token, its one Secret right, and the agent listener settings of the control plane.
// Story 3.2: the chart makes the identity Secret, so the agent has no `create`; the control plane gets the one-liner address.
// Story 3.4 (AC 1, AC 2, DW-115, DW-127): the agent's transport, proxy and CA bundle; the operator's TLS Secret on the agent port; the Ingress host as the default address.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { CHART, IMAGES, REPO, agent, armouryContainer, controlPlane, environment, migrationJob, ofKind, only, podSpec, render, secretNames } from './chart-render.mjs';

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
	// Story 3.4: the agent reads its proxy and CA bundle at the start too, also without a token.
	const settings = (...args) => agent(render('--set', `agent.controlPlane.address=${ADDRESS}`, ...args).docs).spec.template.metadata.annotations ?? {};
	const proxied = settings('--set', 'agent.proxy.url=http://proxy.corp.example:3128');
	assert.notDeepEqual(proxied, settings(), 'a proxy rolls the Pod');
	assert.notDeepEqual(settings('--set', 'agent.proxy.url=http://proxy.corp.example:8080'), proxied, 'a new proxy rolls the Pod');
	const bundled = settings('--set', 'agent.controlPlane.caBundle=one');
	assert.notDeepEqual(bundled, settings(), 'a bundle rolls the Pod');
	assert.notDeepEqual(settings('--set', 'agent.controlPlane.caBundle=two'), bundled, 'a new bundle rolls the Pod');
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

const agentEnvironment = (...args) => {
	const { docs } = render(...args);
	return { docs, env: environment(docs, agentContainer(docs)) };
};

test('the agent gets its transport, proxy and CA bundle', () => {
	const plain = agentEnvironment();
	assert.equal(plain.env.get('ARMOURY_AGENT_TRANSPORT'), 'auto', 'gRPC first, then the long-poll fallback, by default');
	for (const transport of ['grpc', 'long-poll']) {
		assert.equal(agentEnvironment('--set', `agent.transport=${transport}`).env.get('ARMOURY_AGENT_TRANSPORT'), transport);
	}
	// Any other value refuses the render: `long_poll` is the API's word, not the setting's.
	for (const transport of ['websocket', 'long_poll', '']) {
		const refused = spawnSync('helm', ['template', 'armoury', CHART, '--namespace', 'armoury', ...IMAGES, '--set', `agent.transport=${transport}`], { cwd: REPO, encoding: 'utf8', timeout: 60_000 });
		assert.notEqual(refused.status, 0, `agent.transport=${transport} renders`);
		assert.match(refused.stderr, /agent\.transport must be auto, grpc or long-poll/);
	}

	// Without a proxy value the agent gets no proxy variable, also not an ambient one.
	for (const name of ['ARMOURY_PROXY_URL', 'HTTPS_PROXY', 'https_proxy', 'HTTP_PROXY', 'http_proxy', 'ALL_PROXY', 'NO_PROXY']) {
		assert.ok(!plain.env.has(name), `no ${name} by default`);
	}
	const PASSWORD = 's3cr3t-pr0be';
	const PROXY = `http://scanner:${PASSWORD}@proxy.corp.example:3128`;
	const proxied = agentEnvironment('--set', `agent.proxy.url=${PROXY}`);
	const holder = only(
		ofKind(proxied.docs, 'Secret').filter((secret) => secretValues(secret).includes(PROXY)),
		'Secret with the proxy URL'
	);
	assert.equal(proxied.env.get('ARMOURY_PROXY_URL'), `secret:${holder.metadata.name}`, 'the proxy URL holds a password, so it comes from a Secret');
	const reference = only(
		(agentContainer(proxied.docs).env ?? []).filter((entry) => entry.name === 'ARMOURY_PROXY_URL'),
		'agent variable of the proxy URL'
	).valueFrom.secretKeyRef;
	const held = holder.stringData?.[reference.key] ?? Buffer.from(holder.data?.[reference.key] ?? '', 'base64').toString('utf8');
	assert.equal(held, PROXY, 'the variable reads the key that holds the URL');
	const others = proxied.docs.filter((doc) => doc !== holder).filter((doc) => JSON.stringify(doc).includes(PASSWORD));
	assert.deepEqual(
		others.map((doc) => `${doc.kind}/${doc.metadata.name}`),
		[],
		'the proxy password is in that Secret only'
	);
	for (const workload of [controlPlane(proxied.docs), migrationJob(proxied.docs), only(ofKind(proxied.docs, 'CronJob'), 'maintenance CronJob')]) {
		assert.ok(!secretNames(podSpec(workload)).has(holder.metadata.name), `${workload.kind} ${workload.metadata.name} reads no agent proxy URL`);
	}

	// The CA bundle is public: a ConfigMap, mounted read-only, and the variable names its file.
	assert.ok(!plain.env.has('ARMOURY_CONTROL_PLANE_CA_FILE'), 'no bundle by default: the agent trusts the built-in CA');
	const PEM = '-----BEGIN CERTIFICATE-----\nMIIBprobeprobeprobe\n-----END CERTIFICATE-----';
	const folder = mkdtempSync(join(tmpdir(), 'armoury-chart-'));
	try {
		writeFileSync(join(folder, 'ca.pem'), `${PEM}\n`);
		const bundled = agentEnvironment('--set-file', `agent.controlPlane.caBundle=${join(folder, 'ca.pem')}`);
		const holds = (map) => Object.entries(map.data ?? {}).filter(([, value]) => value.trim() === PEM);
		const map = only(
			ofKind(bundled.docs, 'ConfigMap').filter((doc) => holds(doc).length > 0),
			'ConfigMap with the CA bundle'
		);
		const [key] = only(holds(map), 'key of the CA bundle');
		const volume = only(
			(podSpec(agent(bundled.docs)).volumes ?? []).filter((candidate) => candidate.configMap?.name === map.metadata.name),
			'agent volume of the CA bundle'
		);
		const mount = only(
			(agentContainer(bundled.docs).volumeMounts ?? []).filter((candidate) => candidate.name === volume.name),
			'agent mount of the CA bundle'
		);
		assert.equal(mount.readOnly, true);
		assert.equal(mount.subPath, undefined, 'the whole ConfigMap is mounted');
		const file = volume.configMap.items?.find((item) => item.key === key)?.path ?? key;
		assert.equal(bundled.env.get('ARMOURY_CONTROL_PLANE_CA_FILE'), `${mount.mountPath}/${file}`, 'the name that agent/src/identity reads');
		assert.equal(agentContainer(bundled.docs).securityContext.readOnlyRootFilesystem, true);
	} finally {
		rmSync(folder, { recursive: true, force: true });
	}
});

test('the control plane mounts the agent TLS Secret', () => {
	const FILES = ['ARMOURY_AGENT_TLS_CERT_FILE', 'ARMOURY_AGENT_TLS_KEY_FILE'];
	const SECRET = 'agent-port-tls';
	const plain = render();
	const builtIn = environment(plain.docs, armouryContainer(controlPlane(plain.docs)));
	for (const name of FILES) assert.ok(!builtIn.has(name), `no ${name} by default: the port presents the built-in chain`);

	const { docs } = render('--set', `control-plane.agentPort.tls.secretName=${SECRET}`);
	const workload = controlPlane(docs);
	const container = armouryContainer(workload);
	const volume = only(
		(podSpec(workload).volumes ?? []).filter((candidate) => candidate.secret?.secretName === SECRET),
		'control-plane volume of the agent TLS Secret'
	);
	const mount = only(
		(container.volumeMounts ?? []).filter((candidate) => candidate.name === volume.name),
		'control-plane mount of the agent TLS Secret'
	);
	assert.equal(mount.readOnly, true);
	// The keys of a `kubernetes.io/tls` Secret.
	const env = environment(docs, container);
	assert.deepEqual(
		FILES.map((name) => env.get(name)),
		[`${mount.mountPath}/tls.crt`, `${mount.mountPath}/tls.key`]
	);
	// The operator makes the Secret (for example cert-manager); the chart only reads it.
	assert.deepEqual(
		ofKind(docs, 'Secret').filter((secret) => secret.metadata.name === SECRET),
		[]
	);
	// Only the serving Pod holds the port's private key.
	assert.ok(!secretNames(podSpec(migrationJob(docs))).has(SECRET), 'the migration Job reads no agent TLS key');
	assert.ok(!secretNames(podSpec(only(ofKind(docs, 'CronJob'), 'maintenance CronJob'))).has(SECRET), 'the maintenance CronJob reads no agent TLS key');
	assert.ok(!secretNames(podSpec(agent(docs))).has(SECRET), 'the agent reads no agent TLS key');
});

test('an ingress host is the default address', () => {
	const address = (...args) => {
		const { docs } = render(...args);
		return environment(docs, armouryContainer(controlPlane(docs))).get('ARMOURY_AGENT_ADDRESS');
	};
	// DW-127: a passthrough Ingress listens on 443, and an agent in another cluster cannot dial a `.svc` name.
	const INGRESS = ['-f', `${CHART}/ci/agent-ingress-values.yaml`];
	assert.equal(address(...INGRESS), 'agents.external.example:443');
	assert.equal(address(...INGRESS, '--set', `control-plane.agentPort.address=${ADDRESS}`), ADDRESS, 'an explicit address wins');
	assert.equal(address('--set', 'control-plane.agentPort.ingress.host=agents.external.example'), 'armoury-agent-port.armoury.svc:8443', 'a host without the Ingress changes nothing');
});

test('README documents the fallback, the proxy and the operator certificate', () => {
	const readme = readFileSync(join(REPO, CHART, 'README.md'), 'utf8').replace(/\s+/g, ' ');
	for (const words of [
		'agent.transport',
		'long-poll',
		'agent.proxy.url',
		'CONNECT',
		'agent.controlPlane.caBundle',
		'control-plane.agentPort.tls.secretName',
		'kubernetes.io/tls',
		// The Never rows: no ambient proxy, and no TLS-inspecting proxy on the agent port.
		'The agent never reads `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` or `NO_PROXY`.',
		'exempt the agent port from TLS inspection'
	]) {
		assert.ok(readme.includes(words), `the README names ${words}`);
	}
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
