// Story 2.2 chart render tests: the master key Secret of the stored registry credentials (ARCH17).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { CHART, REPO, agent, armouryContainer, controlPlane, environment, migrationJob, ofKind, only, podSpec, render, secretNames } from './chart-render.mjs';

const MASTER_KEY = 'ARMOURY_MASTER_KEY';
const PREVIOUS = 'ARMOURY_PREVIOUS_MASTER_KEY';
const variable = (workload, name) => (armouryContainer(workload).env ?? []).find((entry) => entry.name === name);
const masterKeySecrets = (docs) => ofKind(docs, 'Secret').filter((doc) => doc.stringData?.['master-key'] !== undefined);

test('master key Secret is kept and reaches only the control plane', () => {
	const { docs } = render();
	const secret = only(masterKeySecrets(docs), 'master key Secret');
	assert.equal(secret.metadata.name, 'armoury-master-key');
	assert.equal(secret.metadata.annotations?.['helm.sh/resource-policy'], 'keep', 'uninstall keeps the key with the database');
	assert.match(secret.stringData['master-key'], /^[A-Za-z0-9]{64}$/, '64 random characters');

	const current = variable(controlPlane(docs), MASTER_KEY);
	assert.deepEqual(current.valueFrom.secretKeyRef, { name: secret.metadata.name, key: 'master-key' });
	const previous = variable(controlPlane(docs), PREVIOUS);
	assert.deepEqual(previous.valueFrom.secretKeyRef, { name: secret.metadata.name, key: 'previous-master-key', optional: true }, 'the rotation key is optional');

	// The migration Job, the maintenance CronJob and the agent never see the key.
	const others = [migrationJob(docs), only(ofKind(docs, 'CronJob'), 'maintenance CronJob'), agent(docs)];
	for (const workload of others) {
		assert.ok(!secretNames(podSpec(workload)).has(secret.metadata.name), `${workload.kind} ${workload.metadata.name} reads no master key`);
	}
	for (const workload of [migrationJob(docs), only(ofKind(docs, 'CronJob'), 'maintenance CronJob')]) {
		assert.ok(!environment(docs, armouryContainer(workload)).has(MASTER_KEY), `${workload.kind}: no ${MASTER_KEY}`);
	}
});

test('an existing master key Secret replaces the generated one', () => {
	const { docs } = render('--set', 'global.credentials.existingSecret=gitops-master-key');
	assert.deepEqual(masterKeySecrets(docs), [], 'no generated Secret');
	assert.equal(environment(docs, armouryContainer(controlPlane(docs))).get(MASTER_KEY), 'secret:gitops-master-key');
	assert.equal(variable(controlPlane(docs), PREVIOUS).valueFrom.secretKeyRef.name, 'gitops-master-key');
});

test('the README documents generation, GitOps and rotation', () => {
	const readme = readFileSync(join(REPO, CHART, 'README.md'), 'utf8');
	for (const words of ['global.credentials.existingSecret', 'previous-master-key', 'lookup', 're-wraps every data key', 'credentials_unreadable']) {
		assert.ok(readme.includes(words), `the README names ${words}`);
	}
});
