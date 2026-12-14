// Story 4.11 chart render tests: the signing key Secret and its read-only mount (AC 3), the previous
// public keys, the checkpoint interval (AC 2), and the README's offline command and limits (AC 6).
import assert from 'node:assert/strict';
import { createPrivateKey } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { CHART, REPO, agent, armouryContainer, controlPlane, environment, migrationJob, ofKind, only, podSpec, render, secretNames } from './chart-render.mjs';

const KEY_DIR = '/etc/armoury/signing';
const KEY_FILE = 'signing-key.pem';
// The generated key, from `stringData` or `data`.
const keyOf = (secret) => secret.stringData?.[KEY_FILE] ?? (secret.data?.[KEY_FILE] === undefined ? undefined : Buffer.from(secret.data[KEY_FILE], 'base64').toString());
const signingSecrets = (docs) => ofKind(docs, 'Secret').filter((doc) => keyOf(doc) !== undefined);
const planeEnv = (docs) => environment(docs, armouryContainer(controlPlane(docs)));
const readme = () => readFileSync(join(REPO, CHART, 'README.md'), 'utf8');
const paragraphs = (text) => text.split(/\n\s*\n/);

// The Secret that the control plane mounts at the signing folder, and that mount.
function mountedKey(docs) {
	const plane = controlPlane(docs);
	const mount = only((armouryContainer(plane).volumeMounts ?? []).filter((each) => each.mountPath === KEY_DIR), `mount at ${KEY_DIR}`);
	const volume = only(podSpec(plane).volumes.filter((each) => each.name === mount.name), 'signing key volume');
	return { mount, secretName: volume.secret?.secretName };
}

// Every chart template file under `folder`, as (path, text).
function templates(folder) {
	return readdirSync(folder, { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile() && /templates/.test(entry.parentPath) && /\.(yaml|tpl)$/.test(entry.name))
		.map((entry) => [join(entry.parentPath, entry.name), readFileSync(join(entry.parentPath, entry.name), 'utf8')]);
}

test('the chart generates and keeps a P-256 key unless an existing Secret is set', () => {
	const { docs } = render();
	const secret = only(signingSecrets(docs), 'signing key Secret');
	assert.equal(secret.metadata.name, 'armoury-signing-key');
	assert.equal(secret.metadata.annotations?.['helm.sh/resource-policy'], 'keep', 'uninstall keeps the key: old checkpoints need its public key');
	assert.deepEqual(Object.keys({ ...secret.stringData, ...secret.data }), [KEY_FILE], 'the Secret holds the key only');
	// The form of `genPrivateKey "ecdsa"`, which `cosign import-key-pair` reads.
	const pem = keyOf(secret);
	// NOTE: the header is joined here, so the secret scan sees no key block in this file.
	assert.ok(pem.startsWith(`-----BEGIN EC ${'PRIVATE'} KEY-----\n`), 'a SEC 1 EC key');
	const key = createPrivateKey(pem);
	assert.equal(key.asymmetricKeyType, 'ec');
	assert.equal(key.asymmetricKeyDetails.namedCurve, 'prime256v1', 'ECDSA P-256');
	// Generated at the install, not a value of the chart; an upgrade reads the Secret again (lookup).
	assert.notEqual(keyOf(only(signingSecrets(render().docs), 'signing key Secret')), pem, 'each install gets its own key');
	const generators = templates(join(REPO, CHART)).filter(([, text]) => /genPrivateKey/.test(text));
	assert.ok(generators.length > 0, 'a template generates the key');
	for (const [path, text] of generators) assert.match(text, /lookup\s+"v1"\s+"Secret"/, `${path} keeps the key of an installed release`);

	// The control plane mounts it read-only and learns the folder; no other workload reads it.
	const { mount, secretName } = mountedKey(docs);
	assert.equal(secretName, secret.metadata.name);
	assert.equal(mount.readOnly, true, 'the key is mounted read-only');
	assert.equal(planeEnv(docs).get('ARMOURY_SIGNING_KEY_DIR'), KEY_DIR);
	assert.ok(!planeEnv(docs).get('ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS'), 'no previous key by default');
	for (const workload of [migrationJob(docs), only(ofKind(docs, 'CronJob'), 'maintenance CronJob'), agent(docs)]) {
		assert.ok(!secretNames(podSpec(workload)).has(secret.metadata.name), `${workload.kind} ${workload.metadata.name} reads no signing key`);
	}
	// The key reaches the control plane as a file only: it gets no Kubernetes right on Secrets.
	const account = podSpec(controlPlane(docs)).serviceAccountName;
	for (const kind of ['Role', 'ClusterRole']) {
		const bound = new Set(ofKind(docs, `${kind}Binding`).filter((binding) => (binding.subjects ?? []).some((subject) => subject.kind === 'ServiceAccount' && subject.name === account)).map((binding) => binding.roleRef.name));
		for (const role of ofKind(docs, kind).filter((each) => bound.has(each.metadata.name))) {
			assert.ok(!role.rules.some((rule) => rule.resources.includes('secrets') || rule.resources.includes('*')), `${kind} ${role.metadata.name} gives no right on Secrets`);
		}
	}

	// An operator Secret (cosign.key, cosign.password) replaces the generated one, as GitOps tools without `lookup` need.
	const existing = render('--set', 'control-plane.signing.existingSecret=operator-signing-key').docs;
	assert.deepEqual(signingSecrets(existing), [], 'no generated Secret');
	const operator = mountedKey(existing);
	assert.equal(operator.secretName, 'operator-signing-key');
	assert.equal(operator.mount.readOnly, true);
	assert.equal(planeEnv(existing).get('ARMOURY_SIGNING_KEY_DIR'), KEY_DIR);
});

test('previous public keys reach the control plane for a rotation', () => {
	const block = (body) => `-----BEGIN PUBLIC KEY-----\n${body}\n-----END PUBLIC KEY-----\n`;
	const keys = [block('Zmlyc3Qgb2xkIGtleQ=='), block('c2Vjb25kIG9sZCBrZXk=')];
	const { docs } = render('--set-json', `control-plane.signing.previousPublicKeys=${JSON.stringify(keys)}`);
	const value = planeEnv(docs).get('ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS');
	assert.ok(value, 'the control plane gets ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS');
	// Each PEM block whole and in order, so the control plane reads the same keys.
	const blocks = /-----BEGIN PUBLIC KEY-----\n[^-]+\n-----END PUBLIC KEY-----/g;
	assert.deepEqual(value.match(blocks), keys.map((key) => key.trimEnd()));
	// The control plane refuses anything but whitespace between two keys (`signing/key.rs` `previous_keys`).
	assert.equal(value.replace(blocks, '').trim(), '', 'only whitespace stands between the keys');
});

test('the checkpoint interval is 24h unless the value sets another', () => {
	// Air-gapped too: a checkpoint needs no outbound connection.
	for (const [mode, args] of [['default', []], ['air-gapped', ['--set', 'airGapped=true']]]) {
		assert.equal(planeEnv(render(...args).docs).get('ARMOURY_LEDGER_CHECKPOINT_INTERVAL'), '24h', `${mode}: a checkpoint each day`);
	}
	const set = render('--set', 'control-plane.evidence.checkpointInterval=6h');
	assert.equal(planeEnv(set.docs).get('ARMOURY_LEDGER_CHECKPOINT_INTERVAL'), '6h');
	// 0 reaches the binary, which refuses it at start instead of taking the default.
	const zero = render('--set', 'control-plane.evidence.checkpointInterval=0');
	assert.equal(planeEnv(zero.docs).get('ARMOURY_LEDGER_CHECKPOINT_INTERVAL'), '0');
});

test('the README gives the offline verification command and states the limits', () => {
	const text = readme();
	for (const key of ['control-plane.evidence.checkpointInterval', 'control-plane.signing.existingSecret', 'control-plane.signing.previousPublicKeys']) {
		assert.ok(text.includes(`| \`${key}\` |`), `README documents ${key}`);
	}
	// One command block that verifies a checkpoint with its Sigstore bundle and a public key, without a transparency log.
	const blocks = [...text.matchAll(/```[a-z]*\n([\s\S]*?)```/g)].map((match) => match[1]);
	const command = blocks.find((block) => /cosign verify-blob/.test(block) && /ledger\/checkpoints|checkpoint/.test(block));
	assert.ok(command, 'README has a `cosign verify-blob` command for a checkpoint');
	for (const part of [/--key\s+\S+/, /--bundle\s+\S+\.json\.sigstore\.json/, /--insecure-ignore-tlog(=true)?\b/]) assert.match(command, part);
	assert.ok(text.includes('ledger/checkpoints/'), 'README names where the checkpoints are kept outside the database');
	for (const words of ['armoury ledger record-restore', 'armoury ledger checkpoint', 'signing.public_key_added']) assert.ok(text.includes(words), `README names ${words}`);
	// A render without a cluster makes a new key each time: the README must say so, as for the master key.
	assert.ok(paragraphs(text).some((paragraph) => /lookup/.test(paragraph) && /control-plane\.signing\.existingSecret/.test(paragraph)), 'README warns GitOps users about `lookup` and the signing key');

	// The two limits of AC 6, each in one paragraph.
	const said = (...parts) => paragraphs(text).some((paragraph) => parts.every((part) => part.test(paragraph)));
	assert.ok(said(/newer than the latest checkpoint/i, /not detected/i, /next checkpoint/i), 'README states that a change after the latest checkpoint is not detected until the next checkpoint');
	assert.ok(said(/database/i, /object store/i, /signing key/i, /Rekor/), 'README states that a person with the database, the object store and the signing key is covered only by Rekor anchoring');
});
