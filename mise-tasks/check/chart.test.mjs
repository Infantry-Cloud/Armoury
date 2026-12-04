// Chart render tests: STORY-1.2 VAL-6, VAL-7, VAL-8, VAL-16, VAL-17 (the Okteto deploy command), the Story 1.3 auth settings and the Story 1.4 OIDC settings.
// The tests find objects by what they do (image, hook, selector, reference), not by chart-internal names.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

const REPO = fileURLToPath(new URL('../..', import.meta.url));
const CHART = 'charts/armoury';
// Value files that Dev owns (T7). They set only the documented values, with the sentinel values below.
const EXTERNAL_VALUES = `${CHART}/ci/external-values.yaml`;
const NODEPORT_VALUES = `${CHART}/ci/agent-nodeport-values.yaml`;
const INGRESS_VALUES = `${CHART}/ci/agent-ingress-values.yaml`;
const EXTERNAL = {
	dbHost: 'db.external.example',
	s3Endpoint: 'https://s3.external.example',
	ownerSecret: 'external-owner-secret',
	appSecret: 'external-app-secret',
	s3Secret: 'external-s3-secret',
};
const INGRESS = { className: 'passthrough-class', host: 'agents.external.example', annotation: 'example.test/tls-passthrough' };

// The chart requires images by digest; a probe digest lets the render run without a build.
const PROBE = `sha256:${'0'.repeat(64)}`;
const CONTROL_PLANE_IMAGE = `registry.invalid/armoury-control-plane@${PROBE}`;
const IMAGES = ['--set', `control-plane.image.ref=${CONTROL_PLANE_IMAGE}`, '--set', `agent.image.ref=registry.invalid/armoury-agent@${PROBE}`];
const PINNED = /@sha256:[0-9a-f]{64}$/;
const AGE_IMAGE = /(^|\/)apache\/age:release_PG18_1\.8\.0@sha256:[0-9a-f]{64}$/;
const SEAWEEDFS_IMAGE = /(^|\/)chrislusf\/seaweedfs:4\.56@sha256:[0-9a-f]{64}$/;
const DNS_PEER = {
	namespaceSelector: { matchLabels: { 'kubernetes.io/metadata.name': 'kube-system' } },
	podSelector: { matchLabels: { 'k8s-app': 'kube-dns' } },
};

function tool(command, args, input) {
	const result = spawnSync(command, args, { cwd: REPO, encoding: 'utf8', input, maxBuffer: 64 << 20, timeout: 60_000 });
	assert.equal(result.status, 0, `${command} ${args.join(' ')} failed: ${result.error?.message ?? result.stderr}`);
	return result.stdout;
}

// `helm template` output: the YAML text (with its `# Source:` lines) and the parsed documents.
function render(...args) {
	const yaml = tool('helm', ['template', 'armoury', CHART, '--namespace', 'armoury', ...IMAGES, ...args]);
	const docs = JSON.parse(tool('yq', ['ea', '-o=json', '[.]', '-'], yaml)).filter(Boolean);
	return { yaml, docs };
}

const ofKind = (docs, kind) => docs.filter((doc) => doc.kind === kind);
const podSpec = (workload) => workload.spec.template.spec;
const podLabels = (workload) => workload.spec.template.metadata?.labels ?? {};
const containers = (spec) => [...(spec.initContainers ?? []), ...spec.containers];
// Every Pod spec of the render, also the one inside a CronJob.
const podSpecs = (docs) => docs.map((doc) => ({ doc, spec: doc.spec?.jobTemplate?.spec?.template?.spec ?? doc.spec?.template?.spec })).filter(({ spec }) => spec?.containers);
const selects = (selector, labels) => Object.entries(selector?.matchLabels ?? {}).every(([key, value]) => labels[key] === value);

function only(items, what) {
	assert.equal(items.length, 1, `expected exactly one ${what}, found ${items.length}`);
	return items[0];
}

const controlPlane = (docs) => only(ofKind(docs, 'Deployment').filter((doc) => doc.metadata.labels?.['app.kubernetes.io/name'] === 'armoury-control-plane'), 'control-plane Deployment');
const migrationJob = (docs) => only(ofKind(docs, 'Job').filter((doc) => doc.metadata.annotations?.['helm.sh/hook']), 'migration hook Job');
const statefulSets = (docs, image) => ofKind(docs, 'StatefulSet').filter((doc) => containers(podSpec(doc)).some((container) => image.test(container.image)));
// The container that runs the `armoury` binary, in the Deployment and in the Job (same image).
const armouryContainer = (workload) => only(podSpec(workload).containers.filter((container) => container.image === CONTROL_PLANE_IMAGE), `armoury container in ${workload.kind}`);

// Every Secret that a Pod spec reads, through an environment variable or a volume.
function secretNames(spec) {
	const names = new Set();
	for (const container of containers(spec)) {
		for (const variable of container.env ?? []) if (variable.valueFrom?.secretKeyRef) names.add(variable.valueFrom.secretKeyRef.name);
		for (const source of container.envFrom ?? []) if (source.secretRef) names.add(source.secretRef.name);
	}
	for (const volume of spec.volumes ?? []) {
		if (volume.secret) names.add(volume.secret.secretName);
		for (const source of volume.projected?.sources ?? []) if (source.secret) names.add(source.secret.name);
	}
	return names;
}

// The environment of a container: a literal value, or `secret:<name>` for a value from a Secret.
function environment(docs, container) {
	const configMap = (name) => only(ofKind(docs, 'ConfigMap').filter((doc) => doc.metadata.name === name), `ConfigMap ${name}`).data ?? {};
	const values = new Map();
	for (const source of container.envFrom ?? []) {
		if (source.secretRef) continue;
		for (const [key, value] of Object.entries(configMap(source.configMapRef.name))) values.set(`${source.prefix ?? ''}${key}`, value);
	}
	for (const variable of container.env ?? []) {
		const from = variable.valueFrom;
		if (from?.secretKeyRef) values.set(variable.name, `secret:${from.secretKeyRef.name}`);
		else if (from?.configMapKeyRef) values.set(variable.name, configMap(from.configMapKeyRef.name)[from.configMapKeyRef.key]);
		else values.set(variable.name, variable.value);
	}
	return values;
}

// The four bundled Secrets, found by which Pods read them.
function bundledSecrets(docs) {
	const read = (workload) => secretNames(podSpec(workload));
	const [plane, job] = [read(controlPlane(docs)), read(migrationJob(docs))];
	const postgres = read(only(statefulSets(docs, AGE_IMAGE), 'Postgres-AGE StatefulSet'));
	const seaweedfs = read(only(statefulSets(docs, SEAWEEDFS_IMAGE), 'SeaweedFS StatefulSet'));
	return {
		plane,
		job,
		// The Postgres Pod reads every database Secret: its init script creates the logins.
		database: postgres,
		owner: only([...job].filter((name) => postgres.has(name) && !plane.has(name)), 'owner Secret (Job and Postgres read it, the control plane does not)'),
		app: only([...plane].filter((name) => postgres.has(name)), 'database Secret that the control plane reads'),
		superuser: only([...postgres].filter((name) => !plane.has(name) && !job.has(name)), 'superuser Secret (only Postgres reads it)'),
		s3: only([...plane].filter((name) => seaweedfs.has(name)), 'S3 Secret (control plane and SeaweedFS read it)'),
	};
}

const secretData = (docs, name) => {
	const secret = only(ofKind(docs, 'Secret').filter((doc) => doc.metadata.name === name), `rendered Secret ${name}`);
	return { ...secret.data, ...secret.stringData };
};
const egressPolicies = (docs) => ofKind(docs, 'NetworkPolicy').filter((doc) => (doc.spec.policyTypes ?? []).includes('Egress'));
const ports = (rule) => (rule.ports ?? []).map((port) => `${port.protocol ?? 'TCP'}/${port.port}`).sort();

// AC-10: no rule may be open to every destination or to every port.
function assertNamedDestinations(rules) {
	for (const rule of rules) {
		assert.ok(rule.to?.length > 0, `an egress rule has no destination: ${JSON.stringify(rule)}`);
		assert.ok(rule.ports?.length > 0, `an egress rule has no port: ${JSON.stringify(rule)}`);
		for (const peer of rule.to) {
			assert.ok(Object.keys(peer).length > 0, `an egress rule has an empty peer: ${JSON.stringify(rule)}`);
			assert.ok(!['0.0.0.0/0', '::/0'].includes(peer.ipBlock?.cidr), `an egress rule allows every address: ${JSON.stringify(rule)}`);
		}
	}
}

function assertDnsRule(rules) {
	const dns = only(rules.filter((rule) => ports(rule).some((port) => port.endsWith('/53'))), 'DNS egress rule');
	assert.deepEqual(ports(dns), ['TCP/53', 'UDP/53']);
	assert.deepEqual(dns.to, [DNS_PEER], 'DNS goes only to the cluster DNS Pods');
	return dns;
}

test('VAL-6 bundled install separates the logins and pins every image', () => {
	const { docs } = render();
	const postgres = only(statefulSets(docs, AGE_IMAGE), 'Postgres-AGE StatefulSet with the pinned apache/age image');
	const seaweedfs = only(statefulSets(docs, SEAWEEDFS_IMAGE), 'SeaweedFS StatefulSet with the pinned chrislusf/seaweedfs image');
	for (const { doc, spec } of podSpecs(docs)) {
		for (const container of containers(spec)) {
			assert.match(container.image, PINNED, `${doc.kind} ${doc.metadata.name} image is not pinned by digest`);
		}
	}

	// Separate Secrets: of the database Secrets, the control plane reads only the application one.
	const secrets = bundledSecrets(docs);
	assert.equal(new Set([secrets.owner, secrets.app, secrets.superuser, secrets.s3]).size, 4, 'owner, application, superuser and S3 are four Secrets');
	assert.deepEqual([...secrets.plane].filter((name) => secrets.database.has(name)), [secrets.app]);
	assert.ok(secrets.job.has(secrets.owner), 'the migration Job reads the owner Secret');
	assert.ok(secrets.job.has(secrets.s3), 'the migration Job reads the S3 Secret to create the bucket');

	// No default password: generated values differ between two renders and between the database Secrets.
	const again = render().docs;
	const generated = (name) => Object.entries(secretData(docs, name)).filter(([key, value]) => secretData(again, name)[key] !== value).map(([, value]) => value);
	for (const name of [secrets.owner, secrets.app, secrets.superuser, secrets.s3]) {
		assert.ok(generated(name).length > 0, `Secret ${name} holds no generated value: two renders are equal`);
	}
	const passwords = [secrets.owner, secrets.app, secrets.superuser].flatMap(generated);
	assert.equal(new Set(passwords).size, passwords.length, 'the database passwords differ from each other');

	// The Job is a hook that stays for inspection when it fails.
	const annotations = migrationJob(docs).metadata.annotations;
	assert.deepEqual(annotations['helm.sh/hook'].split(',').map((hook) => hook.trim()).sort(), ['post-install', 'pre-upgrade']);
	assert.equal(annotations['helm.sh/hook-delete-policy'], 'before-hook-creation');

	const plane = armouryContainer(controlPlane(docs));
	assert.equal(plane.readinessProbe.httpGet.path, '/api/v1/readyz');
	assert.equal(plane.livenessProbe.httpGet.path, '/api/v1/healthz');

	const weed = only(podSpec(seaweedfs).containers.filter((container) => SEAWEEDFS_IMAGE.test(container.image)), 'SeaweedFS container');
	assert.ok([...(weed.command ?? []), ...(weed.args ?? [])].includes('-master.telemetry=false'), 'SeaweedFS runs with -master.telemetry=false');

	for (const [workload, size] of [[postgres, '20Gi'], [seaweedfs, '50Gi']]) {
		const claim = only(workload.spec.volumeClaimTemplates ?? [], `volumeClaimTemplate of ${workload.metadata.name}`);
		assert.equal(claim.spec.resources.requests.storage, size);
		assert.equal(claim.spec.storageClassName, undefined, 'the default is the cluster default StorageClass');
	}
});

test('VAL-7 external values render no bundled storage', () => {
	const values = readFileSync(join(REPO, EXTERNAL_VALUES), 'utf8');
	for (const sentinel of Object.values(EXTERNAL)) assert.ok(values.includes(sentinel), `${EXTERNAL_VALUES} must set ${sentinel}`);
	const bundled = bundledSecrets(render().docs);
	const { yaml, docs } = render('--values', EXTERNAL_VALUES);

	for (const subchart of ['postgres-age', 'seaweedfs']) {
		assert.ok(!yaml.includes(`# Source: armoury/charts/${subchart}/`), `the ${subchart} subchart still renders objects`);
	}
	assert.deepEqual([...statefulSets(docs, /apache\/age/), ...statefulSets(docs, /seaweedfs/)], []);
	const rendered = ofKind(docs, 'Secret').map((doc) => doc.metadata.name);
	for (const name of [bundled.owner, bundled.app, bundled.superuser, bundled.s3]) {
		assert.ok(!rendered.includes(name), `the bundled Secret ${name} still renders`);
	}

	const plane = environment(docs, armouryContainer(controlPlane(docs)));
	const job = environment(docs, armouryContainer(migrationJob(docs)));
	for (const [name, env] of [['control plane', plane], ['migration Job', job]]) {
		assert.equal(env.get('ARMOURY_DB_HOST'), EXTERNAL.dbHost, name);
		assert.equal(env.get('ARMOURY_S3_ENDPOINT'), EXTERNAL.s3Endpoint, name);
		assert.equal(env.get('ARMOURY_S3_SECRET_ACCESS_KEY'), `secret:${EXTERNAL.s3Secret}`, name);
	}
	assert.equal(plane.get('ARMOURY_DB_PASSWORD'), `secret:${EXTERNAL.appSecret}`);
	assert.equal(job.get('ARMOURY_DB_PASSWORD'), `secret:${EXTERNAL.ownerSecret}`);
	assert.ok(!secretNames(podSpec(controlPlane(docs))).has(EXTERNAL.ownerSecret), 'the control plane must not read the owner Secret');
});

test('VAL-8 agent port has its own Service in each exposure mode', () => {
	for (const file of [NODEPORT_VALUES, INGRESS_VALUES]) assert.ok(readFileSync(join(REPO, file), 'utf8').length > 0);
	const ingressValues = readFileSync(join(REPO, INGRESS_VALUES), 'utf8');
	for (const sentinel of Object.values(INGRESS)) assert.ok(ingressValues.includes(sentinel), `${INGRESS_VALUES} must set ${sentinel}`);

	const modes = [
		{ name: 'default', args: [], type: 'LoadBalancer', ingress: false },
		{ name: 'NodePort', args: ['--values', NODEPORT_VALUES], type: 'NodePort', ingress: false },
		{ name: 'Ingress', args: ['--values', INGRESS_VALUES], type: 'ClusterIP', ingress: true },
	];
	for (const mode of modes) {
		const { docs } = render(...mode.args);
		const services = ofKind(docs, 'Service');
		const main = only(services.filter((service) => service.metadata.name === 'armoury-control-plane'), `${mode.name}: main Service`);
		assert.equal(main.spec.type, 'ClusterIP', `${mode.name}: the main Service is unchanged`);
		assert.deepEqual(main.spec.ports, [{ name: 'http', port: 8080, targetPort: 'http' }], `${mode.name}: the main Service is unchanged`);

		const agent = only(services.filter((service) => (service.spec.ports ?? []).some((port) => port.port === 8443)), `${mode.name}: Service with port 8443`);
		assert.notEqual(agent.metadata.name, main.metadata.name, `${mode.name}: the agent port has its own Service`);
		assert.equal(agent.spec.type, mode.type, mode.name);
		assert.equal(only(agent.spec.ports, `${mode.name}: agent Service port`).targetPort, 'agent');
		assert.deepEqual(agent.spec.selector, main.spec.selector, `${mode.name}: the agent Service selects the control plane`);
		const containerPorts = armouryContainer(controlPlane(docs)).ports;
		assert.ok(containerPorts.some((port) => port.name === 'agent' && port.containerPort === 8443), `${mode.name}: container port agent 8443`);

		const backends = (ingress) => (ingress.spec.rules ?? []).flatMap((rule) => (rule.http?.paths ?? []).map((path) => ({ host: rule.host, service: path.backend.service })));
		const ingresses = ofKind(docs, 'Ingress').filter((ingress) => backends(ingress).some((backend) => backend.service.name === agent.metadata.name));
		if (!mode.ingress) {
			assert.deepEqual(ingresses, [], `${mode.name}: no Ingress for the agent port`);
			continue;
		}
		const ingress = only(ingresses, 'Ingress for the agent Service');
		assert.equal(ingress.spec.ingressClassName, INGRESS.className);
		assert.equal(ingress.metadata.annotations[INGRESS.annotation], 'true');
		const backend = only(backends(ingress), 'agent Ingress backend');
		assert.equal(backend.host, INGRESS.host);
		assert.ok(backend.service.port.number === 8443 || backend.service.port.name === agent.spec.ports[0].name, 'the Ingress sends to the agent port');
	}
});

test('VAL-16 egress policy follows the air-gap mode', () => {
	const airGapped = (docs) => environment(docs, armouryContainer(controlPlane(docs))).get('ARMOURY_AIR_GAPPED');
	const extra = [{ to: [{ ipBlock: { cidr: '192.0.2.10/32' } }], ports: [{ protocol: 'TCP', port: 6432 }] }];

	// Default values: no egress policy, and the control plane is told that it is not air-gapped.
	const defaults = render().docs;
	assert.deepEqual(egressPolicies(defaults), []);
	assert.equal(airGapped(defaults), 'false');

	// airGapped=true, bundled storage: DNS, database and object store only.
	const { docs } = render('--set', 'airGapped=true');
	assert.equal(airGapped(docs), 'true');
	const policy = only(egressPolicies(docs), 'egress NetworkPolicy');
	assert.deepEqual(policy.spec.policyTypes, ['Egress'], 'the policy must not restrict ingress');
	assert.equal(policy.spec.podSelector.matchExpressions, undefined);
	assert.ok(Object.keys(policy.spec.podSelector.matchLabels ?? {}).length > 0, 'the policy must not select every Pod');
	for (const workload of [controlPlane(docs), migrationJob(docs)]) {
		assert.ok(selects(policy.spec.podSelector, podLabels(workload)), `the policy selects the ${workload.kind} Pods`);
	}
	for (const image of [AGE_IMAGE, SEAWEEDFS_IMAGE]) {
		assert.ok(!selects(policy.spec.podSelector, podLabels(only(statefulSets(docs, image), 'storage StatefulSet'))), 'the policy does not select a storage Pod');
	}
	const rules = policy.spec.egress;
	assertNamedDestinations(rules);
	assert.equal(rules.length, 3, 'DNS, database and object store rules only');
	assertDnsRule(rules);
	for (const [image, port] of [[AGE_IMAGE, 'TCP/5432'], [SEAWEEDFS_IMAGE, 'TCP/8333']]) {
		const labels = podLabels(only(statefulSets(docs, image), 'storage StatefulSet'));
		const rule = only(rules.filter((candidate) => ports(candidate).includes(port)), `egress rule for ${port}`);
		assert.deepEqual(ports(rule), [port]);
		const peer = only(rule.to, `destination of the ${port} rule`);
		assert.deepEqual(Object.keys(peer), ['podSelector'], `${port}: a Pod of this namespace`);
		assert.ok(Object.keys(peer.podSelector.matchLabels ?? {}).length > 0 && selects(peer.podSelector, labels), `${port}: the rule selects the storage Pod`);
	}

	// extraEgress rules appear unchanged, after the three rules.
	const withExtra = only(egressPolicies(render('--set', 'airGapped=true', '--set-json', `networkPolicy.extraEgress=${JSON.stringify(extra)}`).docs), 'egress NetworkPolicy').spec.egress;
	assert.equal(withExtra.length, 4);
	assert.ok(withExtra.some((rule) => isDeepStrictEqual(rule, extra[0])), `extraEgress rule not found in ${JSON.stringify(withExtra)}`);

	// External storage: DNS stays, every rule names its destination, and no rule selects a bundled Pod.
	const external = only(egressPolicies(render('--values', EXTERNAL_VALUES, '--set', 'airGapped=true').docs), 'egress NetworkPolicy').spec.egress;
	assertNamedDestinations(external);
	const externalDns = assertDnsRule(external);
	for (const peer of external.filter((rule) => rule !== externalDns).flatMap((rule) => rule.to)) {
		assert.equal(peer.podSelector, undefined, `external storage has no bundled Pod to select: ${JSON.stringify(peer)}`);
	}

	// networkPolicy.enabled overrides the default in both modes.
	assert.deepEqual(egressPolicies(render('--set', 'airGapped=true', '--set', 'networkPolicy.enabled=false').docs), []);
	const forced = render('--set', 'networkPolicy.enabled=true').docs;
	assert.equal(egressPolicies(forced).length, 1);
	assert.equal(airGapped(forced), 'false');
});

test('VAL-17 okteto deploys the chart with one helm command and default values', () => {
	const manifest = JSON.parse(tool('yq', ['-o=json', '.', 'okteto.yaml']));
	const commands = manifest.deploy.commands.map((entry) => (typeof entry === 'string' ? entry : entry.command));
	const helm = only(commands.filter((command) => /(^|\s)helm4?\s/.test(command)), 'helm command in okteto.yaml deploy');
	const tokens = helm.split(/\s+/).filter(Boolean);
	for (const word of ['upgrade', '--install', CHART]) assert.ok(tokens.includes(word), `the deploy command has no ${word}`);

	const banned = ['--wait', '--atomic', '--rollback-on-failure', '--values', '-f', '--set-file', '--set-string'];
	for (const token of tokens) {
		const flag = token.split('=')[0];
		assert.ok(!banned.includes(flag) && !flag.startsWith('--wait'), `the deploy command must not use ${token}`);
	}

	const allowed = ['control-plane.image.ref', 'agent.image.ref', 'airGapped', 'networkPolicy.extraEgress'];
	const assignments = tokens.flatMap((token, index) => {
		if (token === '--set' || token === '--set-json') return [tokens[index + 1] ?? ''];
		const inline = /^--set(?:-json)?=(.*)$/.exec(token);
		return inline ? [inline[1]] : [];
	});
	assert.ok(assignments.length > 0, 'the deploy command sets the image references');
	for (const assignment of assignments) {
		const key = assignment.replace(/^["']/, '').split('=')[0];
		assert.ok(allowed.includes(key), `the deploy command sets ${key}; only ${allowed.join(', ')} are default-install values`);
		// `--set a=1,b=2` would hide a second key.
		assert.ok(!/,[\w.-]+=/.test(assignment) || key === 'networkPolicy.extraEgress', `the deploy command sets several values in ${assignment}`);
	}
});

// Story 1.3: the Helm defaults of `global.auth`, as the control plane reads them.
const AUTH_DEFAULTS = {
	ARMOURY_BOOTSTRAP_ADMIN_USERNAME: 'admin',
	ARMOURY_SESSION_IDLE_TIMEOUT: '8h',
	ARMOURY_SESSION_MAX_LIFETIME: '24h',
	ARMOURY_SIGN_IN_USERNAME_FAILURES: '5',
	ARMOURY_SIGN_IN_USERNAME_WINDOW: '15m',
	ARMOURY_SIGN_IN_USERNAME_BLOCK: '15m',
	ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS: '20',
	ARMOURY_SIGN_IN_ADDRESS_WINDOW: '15m',
};
const ADMIN_PASSWORD = 'ARMOURY_BOOTSTRAP_ADMIN_PASSWORD';
// A `kubectl` command that decodes the `password` key of the Secret that the control plane reads.
// NOTE: the NOTES are not rendered here, so this names the helper that `armoury.secretEnv` also uses.
const RETRIEVAL = /kubectl[^\n]*get secret \{\{ include "armoury\.bootstrapAdmin\.secret" \. \}\}[^\n]*\{\.data\.password\}[^\n]*base64 (-d|--decode)/;

// The Secret that the control plane reads the bootstrap admin password from, and its key.
function adminPasswordSource(docs) {
	const variable = only((armouryContainer(controlPlane(docs)).env ?? []).filter((entry) => entry.name === ADMIN_PASSWORD), `${ADMIN_PASSWORD} in the control plane`);
	assert.ok(variable.valueFrom?.secretKeyRef, `${ADMIN_PASSWORD} comes from a Secret`);
	return variable.valueFrom.secretKeyRef;
}

test('bootstrap admin password is a generated, kept Secret that only the control plane reads', () => {
	const { docs } = render();
	const plane = environment(docs, armouryContainer(controlPlane(docs)));
	for (const [name, value] of Object.entries(AUTH_DEFAULTS)) assert.equal(plane.get(name), value, name);

	const source = adminPasswordSource(docs);
	assert.equal(source.key, 'password');
	const secret = only(ofKind(docs, 'Secret').filter((doc) => doc.metadata.name === source.name), `rendered Secret ${source.name}`);
	assert.equal(secret.metadata.annotations?.['helm.sh/resource-policy'], 'keep', 'helm uninstall keeps the credential');
	const password = secretData(docs, source.name).password;
	assert.ok(password, `Secret ${source.name} has the key password`);
	assert.notEqual(secretData(render().docs, source.name).password, password, 'the password is generated: two renders differ');

	// The migration Job must not wait for this Secret (pre-upgrade hook, deferred-work.md).
	const job = migrationJob(docs);
	assert.ok(!environment(docs, armouryContainer(job)).has(ADMIN_PASSWORD), `the migration Job gets no ${ADMIN_PASSWORD}`);
	assert.ok(!secretNames(podSpec(job)).has(source.name), 'the migration Job does not read the bootstrap admin Secret');
	// The cookie is Secure in every environment, so no setting may reach the control plane to change it.
	assert.deepEqual([...plane.keys()].filter((key) => /SECURE|COOKIE/.test(key)), []);
});

test('bootstrap admin, session and sign-in settings follow their Helm values', () => {
	const values = {
		'bootstrapAdmin.username': ['root', 'ARMOURY_BOOTSTRAP_ADMIN_USERNAME'],
		'session.idleTimeout': ['2h', 'ARMOURY_SESSION_IDLE_TIMEOUT'],
		'session.maxLifetime': ['12h', 'ARMOURY_SESSION_MAX_LIFETIME'],
		'signInLimits.usernameFailures': ['3', 'ARMOURY_SIGN_IN_USERNAME_FAILURES'],
		'signInLimits.usernameWindow': ['10m', 'ARMOURY_SIGN_IN_USERNAME_WINDOW'],
		'signInLimits.usernameBlock': ['30m', 'ARMOURY_SIGN_IN_USERNAME_BLOCK'],
		'signInLimits.addressAttempts': ['50', 'ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS'],
		'signInLimits.addressWindow': ['5m', 'ARMOURY_SIGN_IN_ADDRESS_WINDOW'],
	};
	const { docs } = render(...Object.entries(values).flatMap(([key, [value]]) => ['--set', `global.auth.${key}=${value}`]));
	const plane = environment(docs, armouryContainer(controlPlane(docs)));
	for (const [key, [value, name]] of Object.entries(values)) assert.equal(plane.get(name), value, `global.auth.${key} -> ${name}`);
	// A values file gives numbers as floats; a large one must not render as `1e+06`.
	const large = render('--set-json', 'global.auth.signInLimits.addressAttempts=1000000').docs;
	assert.equal(environment(large, armouryContainer(controlPlane(large))).get('ARMOURY_SIGN_IN_ADDRESS_ATTEMPTS'), '1000000');
});

test('an existing bootstrap admin Secret replaces the generated one', () => {
	const generated = adminPasswordSource(render().docs).name;
	for (const args of [[], ['--values', EXTERNAL_VALUES]]) {
		const { docs } = render(...args, '--set', 'global.auth.bootstrapAdmin.existingSecret=site-admin');
		assert.deepEqual(adminPasswordSource(docs), { name: 'site-admin', key: 'password' }, `values ${args.join(' ') || 'default'}`);
		assert.ok(!ofKind(docs, 'Secret').some((doc) => doc.metadata.name === generated), `the generated Secret ${generated} is not rendered`);
	}
});

test('NOTES and README tell how to read the bootstrap credential without printing it', () => {
	// NOTE: `helm template` does not render NOTES.txt, so this reads the template text.
	const notes = readFileSync(join(REPO, CHART, 'templates/NOTES.txt'), 'utf8');
	assert.match(notes, RETRIEVAL, 'NOTES has a kubectl command that decodes the password');
	assert.ok(!/\blookup\b|b64dec|randAlphaNum/.test(notes), 'NOTES must not read or make the Secret value: it would print the password');

	const readme = readFileSync(join(REPO, CHART, 'README.md'), 'utf8');
	assert.match(readme, /kubectl[^\n]*get secret[^\n]*\{\.data\.password\}[^\n]*base64 (-d|--decode)/, 'README has the retrieval command');
	const documented = ['bootstrapAdmin.username', 'bootstrapAdmin.existingSecret', 'session.idleTimeout', 'session.maxLifetime', 'signInLimits.usernameFailures', 'signInLimits.usernameWindow', 'signInLimits.usernameBlock', 'signInLimits.addressAttempts', 'signInLimits.addressWindow'];
	for (const key of documented) assert.ok(readme.includes(`| \`global.auth.${key}\` |`), `README documents global.auth.${key}`);
});

// Story 1.4: OIDC sign-in from Helm values only; the client secret comes from an existing Secret.
const OIDC_VALUES = `${CHART}/ci/oidc-values.yaml`;
const OIDC_CLIENT_SECRET = 'ARMOURY_OIDC_CLIENT_SECRET';
const oidcSettings = (env) => [...env.keys()].filter((name) => name.startsWith('ARMOURY_OIDC_')).sort();

test('the default install has no OIDC settings, so only the bootstrap admin can sign in', () => {
	for (const args of [[], ['--values', EXTERNAL_VALUES]]) {
		const { docs } = render(...args);
		assert.deepEqual(oidcSettings(environment(docs, armouryContainer(controlPlane(docs)))), [], `values ${args.join(' ') || 'default'}`);
		assert.deepEqual(oidcSettings(environment(docs, armouryContainer(migrationJob(docs)))), [], `migration Job, values ${args.join(' ') || 'default'}`);
	}
});

test('OIDC values reach the control plane, and only it reads the client secret', () => {
	const { docs } = render('--values', OIDC_VALUES);
	const plane = environment(docs, armouryContainer(controlPlane(docs)));
	assert.equal(plane.get('ARMOURY_OIDC_ISSUER'), 'https://idp.example.com/realms/armoury');
	assert.equal(plane.get('ARMOURY_OIDC_CLIENT_ID'), 'armoury');
	assert.equal(plane.get('ARMOURY_OIDC_REDIRECT_URL'), 'https://armoury.example.com/api/v1/auth/oidc/callback');
	assert.equal(plane.get('ARMOURY_OIDC_SCOPES'), 'openid profile email groups');
	assert.equal(plane.get('ARMOURY_OIDC_USERNAME_CLAIM'), 'email');
	assert.equal(plane.get('ARMOURY_OIDC_ROLE_CLAIM'), 'roles');
	assert.deepEqual(JSON.parse(plane.get('ARMOURY_OIDC_ROLES')), {
		admin: ['armoury-admins'],
		analyst: ['armoury-analysts', 'security-team'],
		auditor: ['armoury-auditors'],
	});

	const variable = only((armouryContainer(controlPlane(docs)).env ?? []).filter((entry) => entry.name === OIDC_CLIENT_SECRET), `${OIDC_CLIENT_SECRET} in the control plane`);
	assert.deepEqual(variable.valueFrom?.secretKeyRef, { name: 'armoury-oidc', key: 'client-secret' });
	// The migration Job must not wait for this Secret (pre-upgrade hook), and the chart never makes it.
	const job = migrationJob(docs);
	assert.deepEqual(oidcSettings(environment(docs, armouryContainer(job))), [], 'the migration Job gets no OIDC setting');
	assert.ok(!secretNames(podSpec(job)).has('armoury-oidc'), 'the migration Job does not read the OIDC Secret');
	assert.ok(!ofKind(docs, 'Secret').some((doc) => doc.metadata.name === 'armoury-oidc'), 'the chart does not render the OIDC Secret');
	const configKeys = ofKind(docs, 'ConfigMap').flatMap((doc) => Object.keys(doc.data ?? {}));
	assert.ok(configKeys.includes('ARMOURY_OIDC_ISSUER'), 'the settings ConfigMap holds the OIDC settings');
	assert.deepEqual(configKeys.filter((key) => /client.?secret/i.test(key)), [], 'no ConfigMap holds a client secret');

	// The defaults of the optional values equal the binary defaults.
	const defaults = render('--set', 'global.auth.oidc.issuer=https://idp.example.com', '--set', 'global.auth.oidc.clientId=armoury', '--set', 'global.auth.oidc.redirectUrl=https://armoury.example.com/api/v1/auth/oidc/callback').docs;
	const minimal = environment(defaults, armouryContainer(controlPlane(defaults)));
	assert.equal(minimal.get('ARMOURY_OIDC_SCOPES'), 'openid profile email');
	assert.equal(minimal.get('ARMOURY_OIDC_USERNAME_CLAIM'), 'preferred_username');
	assert.equal(minimal.get('ARMOURY_OIDC_ROLE_CLAIM'), 'groups');
	assert.deepEqual(JSON.parse(minimal.get('ARMOURY_OIDC_ROLES')), { admin: [], analyst: [], auditor: [] });
	assert.ok(!minimal.has(OIDC_CLIENT_SECRET), 'without existingSecret the client is public (PKCE only)');
});

test('an OIDC issuer needs a client ID and a redirect URL', () => {
	for (const missing of ['clientId', 'redirectUrl']) {
		const values = { issuer: 'https://idp.example.com', clientId: 'armoury', redirectUrl: 'https://armoury.example.com/api/v1/auth/oidc/callback' };
		delete values[missing];
		const sets = Object.entries(values).flatMap(([key, value]) => ['--set', `global.auth.oidc.${key}=${value}`]);
		const result = spawnSync('helm', ['template', 'armoury', CHART, '--namespace', 'armoury', ...IMAGES, ...sets], { cwd: REPO, encoding: 'utf8', timeout: 60_000 });
		assert.notEqual(result.status, 0, `the render fails without global.auth.oidc.${missing}`);
		assert.match(result.stderr, new RegExp(`global\\.auth\\.oidc\\.${missing}`), `the error names global.auth.oidc.${missing}`);
	}
});

test('README documents the OIDC values, the IdP redirect URI and the egress rule', () => {
	const readme = readFileSync(join(REPO, CHART, 'README.md'), 'utf8');
	for (const key of ['issuer', 'clientId', 'existingSecret', 'redirectUrl', 'scopes', 'usernameClaim', 'roleClaim', 'roles']) {
		assert.ok(readme.includes(`| \`global.auth.oidc.${key}\` |`), `README documents global.auth.oidc.${key}`);
	}
	assert.ok(readme.includes('/api/v1/auth/oidc/callback'), 'README gives the redirect URI to register at the IdP');
	assert.ok(readme.split('\n').some((line) => /issuer/i.test(line) && line.includes('networkPolicy.extraEgress')), 'README tells to allow the issuer in networkPolicy.extraEgress');
});
