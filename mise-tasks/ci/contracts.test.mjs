// AR L13/R23: `ci:contracts` needs all six JUnit reports, binds each one, and exits with the validator's status.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const TASK = fileURLToPath(new URL('./contracts', import.meta.url));
const REPORTS = ['rust.xml', 'rust-db.xml', 'web-unit.xml', 'e2e.xml', 'tasks.xml', 'tasks-cluster.xml'];

// A copy of the task with shims for the adapter, uv and jj; each records `<tool> <args>`.
function tree() {
	const dir = mkdtempSync(join(tmpdir(), 'ci-contracts-'));
	mkdirSync(join(dir, 'mise-tasks', 'ci'), { recursive: true });
	mkdirSync(join(dir, 'bin'));
	copyFileSync(TASK, join(dir, 'mise-tasks', 'ci', 'contracts'));
	chmodSync(join(dir, 'mise-tasks', 'ci', 'contracts'), 0o755);
	const shims = {
		'mise-tasks/ci/junit-contract': 'echo "junit-contract $*" >> "$CC_CALLS"\nfor a; do from="$to"; to="$a"; done\ncp "$from" "$to"',
		'bin/uv': 'echo "uv $*" >> "$CC_CALLS"\ncase "$*" in *--json*) echo "{}" ;; esac\nexit "${CC_UV_EXIT:-0}"',
		'bin/jj': 'echo "jj $*" >> "$CC_CALLS"',
	};
	for (const [path, body] of Object.entries(shims)) {
		writeFileSync(join(dir, path), `#!/bin/sh\n${body}\n`);
		chmodSync(join(dir, path), 0o755);
	}
	return dir;
}

let runCount = 0;
function run(dir, { reports = REPORTS, uvExit = 0, env = {} } = {}) {
	const junit = mkdtempSync(join(dir, 'junit-'));
	for (const report of reports) writeFileSync(join(junit, report), '<testsuites/>\n');
	const calls = join(dir, `calls-${(runCount += 1)}.log`);
	const base = { ...process.env };
	for (const name of ['GITHUB_ACTIONS', 'GITHUB_STEP_SUMMARY', 'GITHUB_RUN_ID', 'GITHUB_SHA', 'RUNNER_TEMP']) delete base[name];
	const result = spawnSync(join(dir, 'mise-tasks', 'ci', 'contracts'), [], {
		encoding: 'utf8',
		env: { ...base, PATH: `${join(dir, 'bin')}${delimiter}${process.env.PATH}`, ARMOURY_JUNIT_DIR: junit, CC_CALLS: calls, CC_UV_EXIT: String(uvExit), ...env },
	});
	const recorded = existsSync(calls) ? readFileSync(calls, 'utf8').split('\n').filter(Boolean) : [];
	return { status: result.status, output: `${result.stdout}${result.stderr}`, calls: recorded };
}

test('AR L13 ci:contracts needs every report and exits with the validator status', (t) => {
	const dir = tree();
	t.after(() => rmSync(dir, { recursive: true, force: true }));

	const valid = run(dir);
	assert.equal(valid.status, 0, valid.output);
	assert.equal(valid.calls.filter((call) => call.startsWith('junit-contract ')).length, REPORTS.length, 'each report is bound');
	const validation = valid.calls.find((call) => call.startsWith('uv ') && !call.includes('--json'));
	assert.match(validation, / ci --require-jj /);
	assert.equal(validation.match(/--junit /g).length, REPORTS.length, 'every bound report reaches the validator');
	assert.ok(!valid.calls.some((call) => call.startsWith('jj git')), 'no jj import outside GitHub Actions');

	const invalid = run(dir, { uvExit: 1 });
	assert.equal(invalid.status, 1, 'a failing validator fails the step');
	assert.match(invalid.output, /exit 1/);

	const missing = run(dir, { reports: REPORTS.filter((report) => report !== 'e2e.xml') });
	assert.equal(missing.status, 1);
	assert.match(missing.output, /missing JUnit report\(s\) in .*: e2e\.xml/);
	assert.deepEqual(missing.calls, [], 'nothing is bound or validated with a report missing');

	const summary = join(dir, 'summary.md');
	const ci = run(dir, { env: { GITHUB_ACTIONS: 'true', GITHUB_STEP_SUMMARY: summary, GITHUB_RUN_ID: '42', GITHUB_SHA: 'c'.repeat(40) } });
	assert.equal(ci.status, 0, ci.output);
	assert.ok(ci.calls.includes('jj git init --colocate'), 'CI imports the Git checkout into jj for --require-jj');
	assert.match(readFileSync(summary, 'utf8'), /Run `42`, commit `c{40}`, validator exit 0/);
});
