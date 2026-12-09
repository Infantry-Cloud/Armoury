// Story 2.1 chart render tests: the SeaweedFS ingress policy and port flags (AC 9), the maintenance
// CronJob (AC 3), and the storage health settings with the control plane's one PVC right (AC 10).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import {
	AGE_IMAGE, CHART, EXTERNAL_VALUES, REPO, SEAWEEDFS_IMAGE,
	agent, armouryContainer, controlPlane, environment, migrationJob, ofKind, only, podLabels, podSpec, ports, render, secretNames, selects, statefulSet,
} from './chart-render.mjs';

// An external database with the bundled object store.
const EXTERNAL_DATABASE = ['--set', 'global.postgres.external.host=db.external.example', '--set', 'global.postgres.external.ownerSecret=external-owner-secret', '--set', 'global.postgres.external.appSecret=external-app-secret'];
// Every mode that renders the bundled object store.
const BUNDLED_STORE_MODES = [
	['default', []],
	['air-gapped', ['--set', 'airGapped=true']],
	['egress policy off', ['--set', 'airGapped=true', '--set', 'networkPolicy.enabled=false']],
	['external database', EXTERNAL_DATABASE],
];
const ingressPolicies = (docs) => ofKind(docs, 'NetworkPolicy').filter((doc) => (doc.spec.policyTypes ?? []).includes('Ingress'));
const maintenance = (docs) => only(ofKind(docs, 'CronJob'), 'maintenance CronJob');
const readme = () => readFileSync(join(REPO, CHART, 'README.md'), 'utf8');
const paragraphs = (text) => text.split(/\n\s*\n/);
// The ServiceAccount token reaches a Pod unless the Pod spec or its ServiceAccount turns it off.
function mountsToken(docs, workload) {
	const spec = podSpec(workload);
	const account = ofKind(docs, 'ServiceAccount').find((doc) => doc.metadata.name === (spec.serviceAccountName ?? 'default'));
	return spec.automountServiceAccountToken ?? account?.automountServiceAccountToken ?? true;
}

test('object store admits only Armoury binaries on 8333', () => {
	for (const [mode, args] of BUNDLED_STORE_MODES) {
		const { docs } = render(...args);
		const seaweedfs = statefulSet(docs, SEAWEEDFS_IMAGE, 'SeaweedFS');
		const policy = only(ingressPolicies(docs), `${mode}: ingress NetworkPolicy`);
		assert.deepEqual(policy.spec.policyTypes, ['Ingress'], `${mode}: the policy restricts ingress only`);

		// It selects the SeaweedFS Pod and no other Pod of the release.
		assert.equal(policy.spec.podSelector.matchExpressions, undefined, mode);
		assert.ok(Object.keys(policy.spec.podSelector.matchLabels ?? {}).length > 0, `${mode}: the policy must not select every Pod`);
		assert.ok(selects(policy.spec.podSelector, podLabels(seaweedfs)), `${mode}: the policy selects the SeaweedFS Pod`);
		const others = [controlPlane(docs), migrationJob(docs), agent(docs), ...ofKind(docs, 'StatefulSet').filter((doc) => doc !== seaweedfs)];
		for (const workload of others) assert.ok(!selects(policy.spec.podSelector, podLabels(workload)), `${mode}: the policy does not select the ${workload.metadata.name} Pods`);

		// One rule: the Pods of this namespace that use the object store, on the S3 port.
		const rule = only(policy.spec.ingress, `${mode}: ingress rule`);
		assert.deepEqual(ports(rule), ['TCP/8333'], `${mode}: only the S3 port`);
		assert.ok(rule.from?.length > 0, `${mode}: the rule names its sources`);
		for (const peer of rule.from) {
			assert.deepEqual(Object.keys(peer), ['podSelector'], `${mode}: a source is a Pod of this namespace: ${JSON.stringify(peer)}`);
			assert.equal(peer.podSelector.matchExpressions, undefined, mode);
			assert.ok(Object.keys(peer.podSelector.matchLabels ?? {}).length > 0, `${mode}: a source must not be every Pod`);
		}
		const admits = (workload) => rule.from.some((peer) => selects(peer.podSelector, podLabels(workload)));
		for (const workload of [controlPlane(docs), migrationJob(docs)]) assert.ok(admits(workload), `${mode}: the ${workload.kind} Pods reach the object store`);
		// The maintenance CronJob runs the binary too, but needs no object store (AC 9 names the other two only).
		for (const workload of [agent(docs), maintenance(docs), ...ofKind(docs, 'StatefulSet')]) assert.ok(!admits(workload), `${mode}: the ${workload.metadata.name} Pods do not reach the object store`);
	}

	// An external object store has no SeaweedFS Pod, so there is no ingress policy.
	assert.deepEqual(ingressPolicies(render('--values', EXTERNAL_VALUES).docs), []);
});

test('unused SeaweedFS ports are off', () => {
	const { docs } = render();
	const seaweedfs = statefulSet(docs, SEAWEEDFS_IMAGE, 'SeaweedFS');
	const weed = only(podSpec(seaweedfs).containers.filter((container) => SEAWEEDFS_IMAGE.test(container.image)), 'SeaweedFS container');
	const args = [...(weed.command ?? []), ...(weed.args ?? [])];
	// `weed mini -h` (4.56): WebDAV 7333, the Iceberg and Lance catalogues (8181, 9101) and the legacy
	// admin port have an off switch; the admin interface can stay on loopback.
	for (const flag of ['-s3.port=8333', '-webdav=false', '-s3.port.iceberg=0', '-s3.port.lance=0', '-admin.ui=false', '-admin.port.legacy=0', '-admin.allowInsecureBind=false']) {
		assert.ok(args.includes(flag), `SeaweedFS runs with ${flag}: ${args.join(' ')}`);
	}
	assert.deepEqual(weed.ports.map((port) => port.containerPort), [8333], 'the container declares the S3 port only');
	const service = only(ofKind(docs, 'Service').filter((doc) => selects({ matchLabels: doc.spec.selector }, podLabels(seaweedfs))), 'SeaweedFS Service');
	assert.deepEqual(service.spec.ports.map((port) => port.port), [8333], 'the Service has the S3 port only');
});

test('maintenance CronJob runs daily as the owner login', () => {
	for (const [mode, args] of [['default', []], ['air-gapped', ['--set', 'airGapped=true']], ['external', ['--values', EXTERNAL_VALUES, '--set', 'global.postgres.external.ownerUser=ext_owner']]]) {
		const { docs } = render(...args);
		const cron = maintenance(docs);
		assert.match(cron.spec.schedule, /^(@daily|[0-5]?\d ([01]?\d|2[0-3]) \* \* \*)$/, `${mode}: one run each day`);
		assert.equal(cron.metadata.annotations?.['helm.sh/hook'], undefined, `${mode}: the CronJob is not a hook`);
		assert.equal(cron.spec.concurrencyPolicy, 'Forbid', `${mode}: one maintenance run at a time`);
		// A run that hangs would block every later run, and the partitions would run out.
		assert.ok(cron.spec.jobTemplate.spec.activeDeadlineSeconds > 0, `${mode}: a run has a deadline`);

		const container = armouryContainer(cron);
		assert.deepEqual([...(container.command ?? []), ...(container.args ?? [])].filter((word) => !word.includes('/')), ['maintain'], `${mode}: it runs armoury maintain`);
		// The owner login and its Secret, exactly as the migration Job has them.
		const [env, job] = [environment(docs, container), environment(docs, armouryContainer(migrationJob(docs)))];
		for (const name of ['ARMOURY_DB_HOST', 'ARMOURY_DB_PORT', 'ARMOURY_DB_NAME', 'ARMOURY_DB_USER', 'ARMOURY_DB_PASSWORD', 'ARMOURY_DB_SSLMODE']) {
			assert.ok(job.get(name), `${mode}: the migration Job has ${name}`);
			assert.equal(env.get(name), job.get(name), `${mode}: ${name} as in the migration Job`);
		}
		assert.match(env.get('ARMOURY_DB_PASSWORD'), /^secret:/, `${mode}: the password comes from a Secret`);
		assert.notEqual(env.get('ARMOURY_DB_USER'), environment(docs, armouryContainer(controlPlane(docs))).get('ARMOURY_DB_USER'), `${mode}: not the application login`);
		assert.ok(![...env.keys()].some((name) => name.startsWith('ARMOURY_S3_') || name.startsWith('ARMOURY_OIDC_') || name.startsWith('ARMOURY_BOOTSTRAP_')), `${mode}: no object store, OIDC or admin setting: ${[...env.keys()]}`);
		assert.deepEqual([...secretNames(podSpec(cron))], [env.get('ARMOURY_DB_PASSWORD').replace('secret:', '')], `${mode}: it reads the owner Secret only`);

		// The same hardening as the migration Job, and no Kubernetes API token.
		const spec = podSpec(cron);
		assert.equal(spec.automountServiceAccountToken, false, mode);
		assert.equal(spec.securityContext?.runAsNonRoot, true, mode);
		assert.deepEqual(container.securityContext, armouryContainer(migrationJob(docs)).securityContext, mode);
		assert.ok(['Never', 'OnFailure'].includes(spec.restartPolicy), mode);
		// With the egress policy on, the policy must select the Pods, or they cannot reach the database.
		const egress = ofKind(docs, 'NetworkPolicy').filter((doc) => (doc.spec.policyTypes ?? []).includes('Egress'));
		assert.equal(egress.length, mode === 'air-gapped' ? 1 : 0, `${mode}: egress policies`);
		for (const policy of egress) assert.ok(selects(policy.spec.podSelector, podLabels(cron)), `${mode}: the egress policy selects the maintenance Pods`);
	}
});

// Every Role and binding except the agent's own (a binding whose only subject is the agent ServiceAccount);
// Story 3.2 gives the agent a ClusterRole for its reads (chart-agent-rbac.test.mjs).
function controlPlaneRights(docs) {
	const agentAccount = podSpec(agent(docs)).serviceAccountName;
	const agentOnly = (binding) => (binding.subjects ?? []).length > 0 && binding.subjects.every((subject) => subject.kind === 'ServiceAccount' && subject.name === agentAccount);
	const others = (roleKind) => {
		const agentRoles = new Set(ofKind(docs, `${roleKind}Binding`).filter(agentOnly).map((binding) => binding.roleRef.name));
		return {
			roles: ofKind(docs, roleKind).filter((role) => !agentRoles.has(role.metadata.name)),
			bindings: ofKind(docs, `${roleKind}Binding`).filter((binding) => !agentOnly(binding))
		};
	};
	const cluster = others('ClusterRole');
	return { ...others('Role'), clusterWide: [...cluster.roles, ...cluster.bindings] };
}

test('control plane may get only the database PVC', () => {
	const { docs } = render();
	const plane = controlPlane(docs);
	const postgres = statefulSet(docs, AGE_IMAGE, 'Postgres-AGE');
	const claim = `${only(postgres.spec.volumeClaimTemplates, 'Postgres volumeClaimTemplate').metadata.name}-${postgres.metadata.name}-0`;
	const env = environment(docs, armouryContainer(plane));
	assert.equal(env.get('ARMOURY_DB_VOLUME_CLAIM'), claim, 'the control plane knows the claim of the database Pod');
	assert.equal(env.get('ARMOURY_DB_BUDGET'), undefined, 'the bundled database has its volume, not a budget');
	assert.equal(env.get('ARMOURY_DB_HEADROOM_WARN_PERCENT'), '80', 'the warning threshold defaults to 80 %');

	// One namespaced rule, bound to the control-plane ServiceAccount only (the agent's own Role: chart-agent.test.mjs).
	const { roles, bindings, clusterWide } = controlPlaneRights(docs);
	assert.deepEqual(clusterWide, [], 'no cluster-wide right');
	const role = only(roles, 'Role');
	assert.deepEqual(role.rules, [{ apiGroups: [''], resources: ['persistentvolumeclaims'], resourceNames: [claim], verbs: ['get'] }]);
	const binding = only(bindings, 'RoleBinding');
	assert.deepEqual({ kind: binding.roleRef.kind, name: binding.roleRef.name }, { kind: 'Role', name: role.metadata.name });
	const subject = only(binding.subjects, 'RoleBinding subject');
	assert.deepEqual({ kind: subject.kind, name: subject.name }, { kind: 'ServiceAccount', name: podSpec(plane).serviceAccountName });
	assert.ok(['armoury', undefined].includes(subject.namespace), 'the subject is in the release namespace');
	assert.equal(mountsToken(docs, plane), true, 'the control plane gets its ServiceAccount token');
	for (const workload of [migrationJob(docs), maintenance(docs), postgres, statefulSet(docs, SEAWEEDFS_IMAGE, 'SeaweedFS')]) {
		assert.equal(mountsToken(docs, workload), false, `${workload.kind} ${workload.metadata.name} gets no token`);
		assert.notEqual(podSpec(workload).serviceAccountName, podSpec(plane).serviceAccountName, `${workload.metadata.name} does not run as the control plane`);
	}

	// The threshold follows its value, also as a float from a values file.
	const tuned = render('--set-json', 'storage.headroomWarningPercent=90').docs;
	assert.equal(environment(tuned, armouryContainer(controlPlane(tuned))).get('ARMOURY_DB_HEADROOM_WARN_PERCENT'), '90');
});

test('an external database has a budget and no Kubernetes right', () => {
	// No default budget: the health endpoint then reports sizes only.
	const plain = render('--values', EXTERNAL_VALUES).docs;
	const env = environment(plain, armouryContainer(controlPlane(plain)));
	assert.equal(env.get('ARMOURY_DB_BUDGET'), undefined, 'no default budget');
	assert.equal(env.get('ARMOURY_DB_VOLUME_CLAIM'), undefined, 'no claim to read');
	assert.equal(env.get('ARMOURY_DB_HEADROOM_WARN_PERCENT'), '80');
	const { roles, bindings, clusterWide } = controlPlaneRights(plain);
	assert.deepEqual([...roles, ...bindings, ...clusterWide], [], 'no Kubernetes right');
	assert.equal(mountsToken(plain, controlPlane(plain)), false, 'the control plane gets no token');

	const budgeted = render('--values', EXTERNAL_VALUES, '--set', 'global.postgres.external.budget=200Gi').docs;
	assert.equal(environment(budgeted, armouryContainer(controlPlane(budgeted))).get('ARMOURY_DB_BUDGET'), '200Gi');
	// A whole number from a values file is a float in Helm; `parse_quantity` reads this form (its unit test).
	const inBytes = render('--values', EXTERNAL_VALUES, '--set-json', 'global.postgres.external.budget=214748364800').docs;
	assert.equal(environment(inBytes, armouryContainer(controlPlane(inBytes))).get('ARMOURY_DB_BUDGET'), '2.147483648e+11');
});

test('README lists the open SeaweedFS ports, the CNI need and the storage health values', () => {
	const text = readme();
	const store = paragraphs(text).filter((paragraph) => /SeaweedFS/.test(paragraph));
	// The ports that `weed mini` cannot turn off share the bind address of S3: only the policy closes them.
	for (const port of ['8333', '8888', '9333', '9340']) assert.ok(store.some((paragraph) => new RegExp(`\\b${port}\\b`).test(paragraph)), `README lists the SeaweedFS port ${port}`);
	assert.ok(paragraphs(text).some((paragraph) => /CNI/.test(paragraph) && /enforces?/i.test(paragraph) && /SeaweedFS|object store/i.test(paragraph) && /ingress/i.test(paragraph)), 'README says that the object store ingress policy needs a CNI that enforces NetworkPolicy');
	for (const key of ['global.postgres.external.budget', 'storage.headroomWarningPercent']) assert.ok(text.includes(`| \`${key}\` |`), `README documents ${key}`);
	assert.ok(text.includes('no budget set — headroom unknown'), 'README gives the note of an external database without a budget');
	assert.ok(paragraphs(text).some((paragraph) => /networkPolicy\.extraEgress/.test(paragraph) && /API server/i.test(paragraph) && /volume size not readable/.test(paragraph)), 'README tells how to admit the API server in air-gapped mode, and what the health endpoint reports otherwise');
});
