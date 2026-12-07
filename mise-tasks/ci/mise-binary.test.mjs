// `ci:mise-binary` keeps a valid shared mise binary, and replaces a missing or corrupt one in one rename.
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
const BINARY = '#!/bin/sh\necho mise 2026.11.8\n';
const sha256 = (text) => createHash('sha256').update(text).digest('hex');

// A release tarball with mise/bin/mise, as GitHub serves it, and an empty data folder.
function fixture() {
	const root = mkdtempSync(join(tmpdir(), 'mise-binary-'));
	mkdirSync(join(root, 'release/mise/bin'), { recursive: true });
	writeFileSync(join(root, 'release/mise/bin/mise'), BINARY);
	const tarball = join(root, 'mise.tar.gz');
	assert.equal(spawnSync('tar', ['-czf', tarball, '-C', join(root, 'release'), 'mise']).status, 0);
	return { data: join(root, 'data'), url: pathToFileURL(tarball).href };
}

function run({ data, url }, sha = sha256(BINARY)) {
	const env = { ...process.env, MISE_DATA_DIR: data, ARMOURY_MISE_URL: url, ARMOURY_MISE_SHA256: sha };
	const result = spawnSync(SCRIPT, [], { encoding: 'utf8', env, timeout: 30_000 });
	return { status: result.status, output: `${result.stdout}${result.stderr}` };
}

const installed = (data) => readFileSync(join(data, 'bin/mise'), 'utf8');
const leftovers = (data) => readdirSync(join(data, 'bin')).filter((name) => name !== 'mise');

test('a missing or corrupt binary is replaced; nothing else stays in bin', () => {
	const setup = fixture();
	assert.equal(run(setup).status, 0);
	assert.equal(installed(setup.data), BINARY);

	writeFileSync(join(setup.data, 'bin/mise'), BINARY.slice(0, 10));
	const outcome = run(setup);
	assert.equal(outcome.status, 0, outcome.output);
	assert.equal(installed(setup.data), BINARY);
	assert.deepEqual(leftovers(setup.data), []);
});

test('a valid binary is kept without a download', () => {
	const setup = fixture();
	assert.equal(run(setup).status, 0);
	const outcome = run({ ...setup, url: `${setup.url}.missing` });
	assert.equal(outcome.status, 0, outcome.output);
	assert.match(outcome.output, /is mise 2026\.11\.8/);
});

// A Renovate bump of one pin alone brings the race back: the action replaces the script's binary.
test('every ARC job runs mise-binary before mise-action, and both pin one mise version', () => {
	const pinned = readFileSync(SCRIPT, 'utf8').match(/ARMOURY_MISE_VERSION:-([0-9.]+)/)?.[1];
	assert.ok(pinned, 'the script pins a mise version');
	for (const file of readdirSync(WORKFLOWS).filter((name) => name.endsWith('.yml'))) {
		const parsed = spawnSync('yq', ['-o=json', '.', join(WORKFLOWS, file)], { encoding: 'utf8' });
		assert.equal(parsed.status, 0, parsed.stderr);
		for (const [name, job] of Object.entries(JSON.parse(parsed.stdout).jobs ?? {})) {
			const steps = job.steps ?? [];
			const action = steps.findIndex((step) => String(step.uses ?? '').startsWith('jdx/mise-action@'));
			if (action === -1) continue;
			assert.equal(String(steps[action].with?.version), pinned, `${file} job ${name}: mise-action version`);
			if (![job['runs-on']].flat().includes('armoury-arc')) continue;
			const binary = steps.findIndex((step) => String(step.run ?? '').includes('mise-tasks/ci/mise-binary'));
			assert.ok(binary !== -1 && binary < action, `${file} job ${name}: run mise-tasks/ci/mise-binary before mise-action`);
		}
	}
});

test('a download with another hash fails and leaves the old binary', () => {
	const setup = fixture();
	mkdirSync(join(setup.data, 'bin'), { recursive: true });
	writeFileSync(join(setup.data, 'bin/mise'), 'old');
	const outcome = run(setup, sha256('another build'));
	assert.equal(outcome.status, 1);
	assert.match(outcome.output, /not [0-9a-f]{64}/);
	assert.equal(installed(setup.data), 'old');
	assert.deepEqual(leftovers(setup.data), []);
});
