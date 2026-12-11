// `ci:mise-binary` keeps each mise version in its own folder, replaces a corrupt one by one rename, and puts it on PATH.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SCRIPT = fileURLToPath(new URL('./mise-binary', import.meta.url));
const WORKFLOWS = fileURLToPath(new URL('../../.github/workflows', import.meta.url));
const PINNED = readFileSync(SCRIPT, 'utf8').match(/ARMOURY_MISE_VERSION:-([0-9.]+)/)?.[1];
const binary = (version) => `#!/bin/sh\necho mise ${version}\n`;
const sha256 = (text) => createHash('sha256').update(text).digest('hex');

// A release tarball with mise/bin/mise, as GitHub serves it, beside an empty data folder.
function fixture(root, version) {
	const release = join(root, `release-${version}`);
	mkdirSync(join(release, 'mise/bin'), { recursive: true });
	writeFileSync(join(release, 'mise/bin/mise'), binary(version));
	const tarball = join(root, `mise-${version}.tar.gz`);
	assert.equal(spawnSync('tar', ['-czf', tarball, '-C', release, 'mise']).status, 0);
	return { version, url: pathToFileURL(tarball).href, sha: sha256(binary(version)) };
}

function setup() {
	const root = mkdtempSync(join(tmpdir(), 'mise-binary-'));
	writeFileSync(join(root, 'path'), '');
	writeFileSync(join(root, 'env'), '');
	return { root, data: join(root, 'data'), release: fixture(root, '2026.11.8') };
}

function run({ root, data }, { version, url, sha }) {
	const env = {
		...process.env,
		MISE_DATA_DIR: data,
		ARMOURY_MISE_VERSION: version,
		ARMOURY_MISE_URL: url,
		ARMOURY_MISE_SHA256: sha,
		GITHUB_PATH: join(root, 'path'),
		GITHUB_ENV: join(root, 'env'),
		GITHUB_WORKSPACE: '/work/Armoury',
	};
	const result = spawnSync(SCRIPT, [], { encoding: 'utf8', env, timeout: 30_000 });
	return { status: result.status, output: `${result.stdout}${result.stderr}` };
}

const folder = (data, version) => join(data, 'self', version);
const installed = (data, version) => readFileSync(join(folder(data, version), 'mise'), 'utf8');
const leftovers = (data, version) => readdirSync(folder(data, version)).filter((name) => name !== 'mise');

test('the binary goes on PATH and the job trusts its checkout', () => {
	const at = setup();
	const outcome = run(at, at.release);
	assert.equal(outcome.status, 0, outcome.output);
	assert.equal(installed(at.data, '2026.11.8'), binary('2026.11.8'));
	assert.equal(readFileSync(join(at.root, 'path'), 'utf8'), `${folder(at.data, '2026.11.8')}\n`);
	assert.equal(readFileSync(join(at.root, 'env'), 'utf8'), 'MISE_TRUSTED_CONFIG_PATHS=/work/Armoury\nMISE_YES=1\n');
});

// CI run 48643152216: a branch that wanted another mise deleted the binary that a parallel job ran.
test('another version never touches the file of the first', () => {
	const at = setup();
	assert.equal(run(at, at.release).status, 0);
	const newer = run(at, fixture(at.root, '2026.12.6'));
	assert.equal(newer.status, 0, newer.output);
	assert.equal(installed(at.data, '2026.11.8'), binary('2026.11.8'));
	assert.equal(installed(at.data, '2026.12.6'), binary('2026.12.6'));
});

test('a corrupt binary is replaced; nothing else stays in its folder', () => {
	const at = setup();
	assert.equal(run(at, at.release).status, 0);
	writeFileSync(join(folder(at.data, '2026.11.8'), 'mise'), 'a partial copy');
	const outcome = run(at, at.release);
	assert.equal(outcome.status, 0, outcome.output);
	assert.equal(installed(at.data, '2026.11.8'), binary('2026.11.8'));
	assert.deepEqual(leftovers(at.data, '2026.11.8'), []);
});

test('a valid binary is kept without a download', () => {
	const at = setup();
	assert.equal(run(at, at.release).status, 0);
	const outcome = run(at, { ...at.release, url: `${at.release.url}.missing` });
	assert.equal(outcome.status, 0, outcome.output);
	assert.match(outcome.output, /is mise 2026\.11\.8/);
});

test('a download with another hash fails and leaves the old binary', () => {
	const at = setup();
	mkdirSync(folder(at.data, '2026.11.8'), { recursive: true });
	writeFileSync(join(folder(at.data, '2026.11.8'), 'mise'), 'old');
	const outcome = run(at, { ...at.release, sha: sha256('another build') });
	assert.equal(outcome.status, 1);
	assert.match(outcome.output, /not [0-9a-f]{64}/);
	assert.equal(installed(at.data, '2026.11.8'), 'old');
	assert.deepEqual(leftovers(at.data, '2026.11.8'), []);
});

// mise-action keeps one bin/mise for every version, so an ARC job must never use it; the hosted jobs keep the pin.
test('ARC jobs install mise with mise-binary only, and every mise-action pins the same version', () => {
	assert.ok(PINNED, 'the script pins a mise version');
	for (const file of readdirSync(WORKFLOWS).filter((name) => name.endsWith('.yml'))) {
		const parsed = spawnSync('yq', ['-o=json', '.', join(WORKFLOWS, file)], { encoding: 'utf8' });
		assert.equal(parsed.status, 0, parsed.stderr);
		for (const [name, job] of Object.entries(JSON.parse(parsed.stdout).jobs ?? {})) {
			const steps = job.steps ?? [];
			const action = steps.findIndex((step) => String(step.uses ?? '').startsWith('jdx/mise-action@'));
			const where = `${file} job ${name}`;
			if (![job['runs-on']].flat().includes('armoury-arc')) {
				if (action !== -1) assert.equal(String(steps[action].with?.version), PINNED, `${where}: mise-action version`);
				continue;
			}
			assert.equal(action, -1, `${where}: use mise-tasks/ci/mise-binary, not mise-action`);
			const binaryStep = steps.findIndex((step) => String(step.run ?? '').trim() === 'mise-tasks/ci/mise-binary');
			const install = steps.findIndex((step) => String(step.run ?? '').trim() === 'mise install --locked');
			const firstMise = steps.findIndex((step) => /\bmise run\b/.test(String(step.run ?? '')));
			assert.ok(binaryStep !== -1 && binaryStep < install && install < firstMise, `${where}: mise-binary, then mise install --locked, then mise run`);
		}
	}
});
