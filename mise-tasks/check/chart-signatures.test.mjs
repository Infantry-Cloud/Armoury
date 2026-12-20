// Story 4.10 chart render tests: the trusted signers (AC 2) and the Sigstore trusted root (AC 4) reach
// the control plane from the values, no signer is trusted by default, and the README documents both.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { CHART, REPO, armouryContainer, controlPlane, environment, render } from './chart-render.mjs';

const SIGNERS = 'ARMOURY_SIGNATURES_TRUSTED_SIGNERS';
const ROOT = 'ARMOURY_SIGNATURES_TRUSTED_ROOT';
const planeEnv = (docs) => environment(docs, armouryContainer(controlPlane(docs)));
const setJson = (key, value) => ['--set-json', `control-plane.signatures.${key}=${JSON.stringify(value)}`];
const KEY = '-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEZmlyc3Qgb2xkIGtleQ==\n-----END PUBLIC KEY-----\n';
const TRUSTED = [
	{ kind: 'key', publicKey: KEY },
	{ kind: 'keyless', issuer: 'https://token.actions.githubusercontent.com', subject: 'https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v1' }
];

test('no signer is trusted unless a value names one', () => {
	// PROC2, air-gapped too: an install verifies nothing until an admin sets a signer.
	for (const [mode, args] of [['default', []], ['air-gapped', ['--set', 'airGapped=true']]]) {
		const env = planeEnv(render(...args).docs);
		assert.deepEqual(JSON.parse(env.get(SIGNERS) ?? '[]'), [], `${mode}: no trusted signer`);
		assert.ok(!env.get(ROOT), `${mode}: the built-in trusted root`);
	}
});

test('the trusted signers of the value reach the control plane as that list', () => {
	for (const [mode, args] of [['connected', []], ['air-gapped', ['--set', 'airGapped=true']]]) {
		const env = planeEnv(render(...args, ...setJson('trustedSigners', TRUSTED)).docs);
		assert.ok(env.get(SIGNERS), `${mode}: the control plane gets ${SIGNERS}`);
		// The same entries in the same order: the list is the policy, and its order is the order shown.
		assert.deepEqual(JSON.parse(env.get(SIGNERS)), TRUSTED, mode);
	}
});

test('a trusted root of the value replaces the built-in one', () => {
	// The value is the document itself, so an air-gapped install needs no file and no download.
	const root = JSON.stringify({ mediaType: 'application/vnd.dev.sigstore.trustedroot+json;version=0.1', tlogs: [], certificateAuthorities: [], ctlogs: [], timestampAuthorities: [] });
	const env = planeEnv(render('--set', 'airGapped=true', ...setJson('trustedRoot', root)).docs);
	assert.ok(env.get(ROOT), `the control plane gets ${ROOT}`);
	assert.deepEqual(JSON.parse(env.get(ROOT)), JSON.parse(root));
});

test('the README documents both values and the hosts that a signature check never calls', () => {
	const text = readFileSync(join(REPO, CHART, 'README.md'), 'utf8');
	for (const key of ['control-plane.signatures.trustedSigners', 'control-plane.signatures.trustedRoot']) {
		assert.ok(text.includes(`| \`${key}\` |`), `README documents ${key}`);
	}
	const said = (...parts) => text.split(/\n\s*\n/).some((paragraph) => parts.every((part) => part.test(paragraph)));
	assert.ok(said(/Fulcio/, /Rekor/, /TUF/), 'README names Fulcio, Rekor and the TUF repository as hosts that are not called');
});
