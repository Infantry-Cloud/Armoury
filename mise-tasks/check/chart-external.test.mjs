// Chart render tests for the external storage settings and the IPv4 egress rules they produce.
// Not acceptance tests: they extend the chart tests with the settings those leave out.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const REPO = fileURLToPath(new URL('../..', import.meta.url));
const CHART = 'charts/armoury';
const EXTERNAL_VALUES = `${CHART}/ci/external-values.yaml`;
// The chart requires images by digest; a probe digest lets the render run without a build.
const PROBE = `sha256:${'0'.repeat(64)}`;
const CONTROL_PLANE_IMAGE = `registry.invalid/armoury-control-plane@${PROBE}`;
const IMAGES = ['--set', `control-plane.image.ref=${CONTROL_PLANE_IMAGE}`, '--set', `agent.image.ref=registry.invalid/armoury-agent@${PROBE}`];

function tool(command, args, input) {
	const result = spawnSync(command, args, { cwd: REPO, encoding: 'utf8', input, maxBuffer: 64 << 20, timeout: 60_000 });
	assert.equal(result.status, 0, `${command} ${args.join(' ')} failed: ${result.error?.message ?? result.stderr}`);
	return result.stdout;
}

function render(...args) {
	const yaml = tool('helm', ['template', 'armoury', CHART, '--namespace', 'armoury', ...IMAGES, ...args]);
	return JSON.parse(tool('yq', ['ea', '-o=json', '[.]', '-'], yaml)).filter(Boolean);
}

function only(items, what) {
	assert.equal(items.length, 1, `expected exactly one ${what}, found ${items.length}`);
	return items[0];
}

const ofKind = (docs, kind) => docs.filter((doc) => doc.kind === kind);
const armoury = (workload) => only(workload.spec.template.spec.containers.filter((container) => container.image === CONTROL_PLANE_IMAGE), `armoury container in ${workload.kind}`);
const controlPlane = (docs) => armoury(only(ofKind(docs, 'Deployment').filter((doc) => doc.metadata.labels?.['app.kubernetes.io/name'] === 'armoury-control-plane'), 'control-plane Deployment'));
const migrationJob = (docs) => armoury(only(ofKind(docs, 'Job').filter((doc) => doc.metadata.annotations?.['helm.sh/hook']), 'migration hook Job'));

// Literal and ConfigMap values of a container; Secret references are left out.
function environment(docs, container) {
	const values = new Map();
	for (const source of container.envFrom ?? []) {
		if (!source.configMapRef) continue;
		const configMap = only(ofKind(docs, 'ConfigMap').filter((doc) => doc.metadata.name === source.configMapRef.name), `ConfigMap ${source.configMapRef.name}`);
		for (const [key, value] of Object.entries(configMap.data ?? {})) values.set(`${source.prefix ?? ''}${key}`, value);
	}
	for (const variable of container.env ?? []) if (!variable.valueFrom) values.set(variable.name, variable.value);
	return values;
}

// Story 2.1 adds an ingress policy for the bundled object store; these tests read the egress policy.
const egressPolicies = (docs) => ofKind(docs, 'NetworkPolicy').filter((doc) => (doc.spec.policyTypes ?? []).includes('Egress'));
const egressRules = (docs) => only(egressPolicies(docs), 'egress NetworkPolicy').spec.egress;
const ipRule = (rules, cidr) => only(rules.filter((rule) => rule.to?.some((peer) => peer.ipBlock?.cidr === cidr)), `egress rule to ${cidr}`);

test('external settings reach the control plane and the migration Job', () => {
	const docs = render(
		'--values', EXTERNAL_VALUES,
		'--set', 'global.postgres.external.ownerUser=ext_owner',
		'--set', 'global.postgres.external.appUser=ext_app',
		'--set', 'global.postgres.external.port=6543',
		'--set', 'global.objectStore.external.pathStyle=false',
	);
	const plane = environment(docs, controlPlane(docs));
	const job = environment(docs, migrationJob(docs));
	for (const [name, env] of [['control plane', plane], ['migration Job', job]]) {
		assert.equal(env.get('ARMOURY_DB_HOST'), 'db.external.example', name);
		assert.equal(env.get('ARMOURY_DB_PORT'), '6543', name);
		assert.equal(env.get('ARMOURY_DB_SSLMODE'), 'verify-full', name);
		assert.equal(env.get('ARMOURY_S3_REGION'), 'eu-west-1', name);
		assert.equal(env.get('ARMOURY_S3_PATH_STYLE'), 'false', name);
	}
	assert.equal(plane.get('ARMOURY_DB_USER'), 'ext_app', 'the control plane logs in as the application login');
	assert.equal(job.get('ARMOURY_DB_USER'), 'ext_owner', 'the Job logs in as the owner login');
	assert.equal(job.get('ARMOURY_DB_APP_USER'), 'ext_app', 'the Job grants to the application login');
	assert.equal(plane.get('ARMOURY_DB_APP_USER'), undefined, 'only the Job grants');
});

test('air-gapped external storage given by IPv4 address gets /32 egress rules with its ports', () => {
	const airGapped = (endpoint) => egressRules(render(
		'--values', EXTERNAL_VALUES,
		'--set', 'airGapped=true',
		'--set', 'global.postgres.external.host=192.0.2.20',
		'--set', 'global.postgres.external.port=6543',
		'--set', `global.objectStore.external.endpoint=${endpoint}`,
	));
	const ports = (rule) => rule.ports.map((port) => `${port.protocol}/${port.port}`);

	const withPort = airGapped('http://192.0.2.30:9000');
	assert.deepEqual(ports(ipRule(withPort, '192.0.2.20/32')), ['TCP/6543']);
	assert.deepEqual(ports(ipRule(withPort, '192.0.2.30/32')), ['TCP/9000']);

	const portless = airGapped('https://192.0.2.31');
	assert.deepEqual(ports(ipRule(portless, '192.0.2.31/32')), ['TCP/443']);
});

test('air-gapped external storage given by host name gets only the DNS and extraEgress rules', () => {
	const extra = { to: [{ ipBlock: { cidr: '198.51.100.0/24' } }], ports: [{ protocol: 'TCP', port: 5432 }] };
	const rules = egressRules(render('--values', EXTERNAL_VALUES, '--set', 'airGapped=true', '--set-json', `networkPolicy.extraEgress=${JSON.stringify([extra])}`));
	const dns = (rule) => rule.to?.every((peer) => peer.podSelector?.matchLabels?.['k8s-app'] === 'kube-dns' && peer.namespaceSelector);
	assert.equal(rules.filter(dns).length, 1, 'one DNS rule');
	assert.deepEqual(rules.filter((rule) => !dns(rule)), [extra], 'besides DNS, only the extraEgress rule');
});

test('a string airGapped value follows its text, in the policy and in the control plane', () => {
	for (const value of ['false', 'true']) {
		const docs = render('--set-string', `airGapped=${value}`);
		assert.equal(egressPolicies(docs).length, value === 'true' ? 1 : 0, `airGapped "${value}"`);
		assert.equal(environment(docs, controlPlane(docs)).get('ARMOURY_AIR_GAPPED'), value);
	}
});

test('generated Secrets survive helm uninstall and the readiness probe outlasts a slow dependency', () => {
	const docs = render();
	const secrets = ofKind(docs, 'Secret');
	assert.ok(secrets.length >= 4, `the bundled install renders its generated Secrets, found ${secrets.length}`);
	for (const secret of secrets) assert.equal(secret.metadata.annotations?.['helm.sh/resource-policy'], 'keep', `Secret ${secret.metadata.name}`);
	// readyz may wait 3 s for the database and 5 s for the object store.
	assert.ok(controlPlane(docs).readinessProbe.timeoutSeconds >= 8, 'readiness probe timeoutSeconds');
});
