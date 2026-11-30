// AR L-push: `push` runs the fast product checks before `jj git push`, stops at the first failure and pushes nothing.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const PUSH = fileURLToPath(new URL('./push', import.meta.url));
const FAST = fileURLToPath(new URL('./check/fast', import.meta.url));
const stepsOf = (file) => readFileSync(file, 'utf8').match(/^for step in ([^;]+); do$/m)[1].split(' ');
const STEPS = stepsOf(PUSH);

// A copy of the task beside shim steps and a shim jj, each recording its call.
function tree() {
	const dir = mkdtempSync(join(tmpdir(), 'push-'));
	mkdirSync(join(dir, 'mise-tasks', 'check'), { recursive: true });
	mkdirSync(join(dir, 'bin'));
	copyFileSync(PUSH, join(dir, 'mise-tasks', 'push'));
	chmodSync(join(dir, 'mise-tasks', 'push'), 0o755);
	for (const step of STEPS) {
		writeFileSync(join(dir, 'mise-tasks', 'check', step), `#!/bin/sh\necho ${step} >> "$PUSH_CALLS"\n[ "$PUSH_FAIL" = ${step} ] && exit 1\nexit 0\n`);
		chmodSync(join(dir, 'mise-tasks', 'check', step), 0o755);
	}
	writeFileSync(join(dir, 'bin', 'jj'), '#!/bin/sh\necho "jj $*" >> "$PUSH_CALLS"\n');
	chmodSync(join(dir, 'bin', 'jj'), 0o755);
	return dir;
}

function run(dir, args, failing = '') {
	const calls = join(dir, `calls-${failing || 'none'}-${args.length}.log`);
	const result = spawnSync(join(dir, 'mise-tasks', 'push'), args, {
		encoding: 'utf8',
		env: { ...process.env, PATH: `${join(dir, 'bin')}${delimiter}${process.env.PATH}`, PUSH_CALLS: calls, PUSH_FAIL: failing },
	});
	return { status: result.status, calls: existsSync(calls) ? readFileSync(calls, 'utf8').split('\n').filter(Boolean) : [], output: `${result.stdout}${result.stderr}` };
}

test('AR push gate runs the fast checks, then pushes only the named bookmarks', (t) => {
	const dir = tree();
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	assert.deepEqual(STEPS, stepsOf(FAST).filter((step) => step !== 'contracts'), 'the same steps as check:fast, without contracts');

	const pushed = run(dir, ['--bookmark', 'develop']);
	assert.deepEqual({ status: pushed.status, calls: pushed.calls }, { status: 0, calls: [...STEPS, 'jj git push --bookmark develop'] });
	const failed = run(dir, ['-b', 'develop'], 'lob');
	assert.equal(failed.status, 1);
	assert.deepEqual(failed.calls, STEPS.slice(0, STEPS.indexOf('lob') + 1), 'no push after a failed step');
	assert.match(failed.output, /FAILED at step 'lob'; nothing was pushed/);

	for (const args of [[], ['--all'], ['--bookmark', 'develop', '--tracked'], ['--deleted']]) {
		const refused = run(dir, args);
		assert.deepEqual({ args, status: refused.status, calls: refused.calls }, { args, status: 2, calls: [] });
	}
});
