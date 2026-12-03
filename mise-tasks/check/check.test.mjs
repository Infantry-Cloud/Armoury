// `check`, `check:fast` and `ci:cluster` run their steps in order, stop at the first failing step and name it.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const PRODUCT = ['pins', 'workflows', 'lob', 'secrets', 'rust', 'test-rust', 'web', 'chart'];
const FAST = [...PRODUCT, 'test-tasks'];
const HANDOFF = [...PRODUCT, 'api'];
const CLUSTER = ['api', 'test-db', 'test-tasks-cluster'];

// A copy of the three runners beside shim steps that record their name and fail when named in CHECK_FAIL.
function tree(dir) {
	for (const [folder, runner] of [['check', '_default'], ['check', 'fast'], ['ci', 'cluster']]) {
		mkdirSync(join(dir, folder), { recursive: true });
		copyFileSync(fileURLToPath(new URL(`../${folder}/${runner}`, import.meta.url)), join(dir, folder, runner));
		chmodSync(join(dir, folder, runner), 0o755);
	}
	for (const step of new Set([...FAST, ...CLUSTER])) {
		writeFileSync(join(dir, 'check', step), `#!/bin/sh\necho ${step} >> "$CHECK_CALLS"\n[ "$CHECK_FAIL" = ${step} ] && exit 1\nexit 0\n`);
		chmodSync(join(dir, 'check', step), 0o755);
	}
}

let runCount = 0;
function run(dir, runner, failing) {
	const calls = join(dir, `calls-${(runCount += 1)}.log`);
	const result = spawnSync(join(dir, runner), [], {
		encoding: 'utf8',
		env: { ...process.env, CHECK_CALLS: calls, CHECK_FAIL: failing ?? '' },
		timeout: 30_000,
	});
	return {
		status: result.status,
		calls: existsSync(calls) ? readFileSync(calls, 'utf8').split('\n').filter(Boolean) : [],
		namesStep: failing === undefined || `${result.stdout}${result.stderr}`.includes(`FAILED at step '${failing}'`),
	};
}

test('check, check:fast and ci:cluster run their steps in order and stop at the first failure', (t) => {
	const dir = mkdtempSync(join(tmpdir(), 'check-gate-'));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	tree(dir);

	for (const [runner, steps] of [['check/fast', FAST], ['check/_default', HANDOFF], ['ci/cluster', CLUSTER]]) {
		assert.deepEqual(run(dir, runner), { status: 0, calls: steps, namesStep: true }, runner);
		for (const [index, failing] of steps.entries()) {
			assert.deepEqual(run(dir, runner, failing), { status: 1, calls: steps.slice(0, index + 1), namesStep: true }, `${runner} ${failing}`);
		}
	}
});
