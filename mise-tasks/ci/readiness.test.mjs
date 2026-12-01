// AR L19: `ci:readiness` reports the scorer result, warns below 80 % and never fails the job.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const TASK = fileURLToPath(new URL('./readiness', import.meta.url));
const report = (pass, fail) => ({
	levelResult: { level: 3 },
	results: {
		testing: [
			...Array.from({ length: pass }, (_, i) => ({ criterionId: `ok-${i}`, pass: true })),
			...Array.from({ length: fail }, (_, i) => ({ criterionId: `bad-${i}`, pass: false, message: 'missing' })),
			{ criterionId: 'ai-only', pass: false, skipped: true },
		],
	},
});

function run(dir, body) {
	const shim = join(dir, 'agent-readiness');
	writeFileSync(shim, `#!/bin/sh\necho "$*" > "${join(dir, 'args')}"\n${body}\n`);
	chmodSync(shim, 0o755);
	const summary = join(dir, 'summary.md');
	writeFileSync(summary, '');
	const result = spawnSync(TASK, [], { encoding: 'utf8', env: { ...process.env, PATH: `${dir}${delimiter}${process.env.PATH}`, GITHUB_STEP_SUMMARY: summary } });
	return { status: result.status, output: result.stdout, summary: readFileSync(summary, 'utf8'), args: readFileSync(join(dir, 'args'), 'utf8') };
}

test('AR L19 ci:readiness reports the score, warns below 80 % and never blocks', (t) => {
	const dir = mkdtempSync(join(tmpdir(), 'ci-readiness-'));
	t.after(() => rmSync(dir, { recursive: true, force: true }));

	const high = run(dir, `cat <<'EOF'\n${JSON.stringify(report(9, 1))}\nEOF`);
	assert.equal(high.status, 0);
	assert.match(high.args, /--format json --no-web/, 'the dashboard server is off, so the scorer exits');
	assert.match(high.output, /level 3, 9\/10 criteria \(90 %\)/);
	assert.doesNotMatch(high.output, /::warning/);
	assert.match(high.summary, /- testing\/bad-0: missing/);

	const low = run(dir, `cat <<'EOF'\n${JSON.stringify(report(7, 3))}\nEOF`);
	assert.equal(low.status, 0, 'below the threshold is a warning, not a failure');
	assert.match(low.output, /::warning title=Agent readiness::level 3, 7\/10 criteria \(70 %\) is below 80 %/);

	const broken = run(dir, 'echo not-json; exit 2');
	assert.equal(broken.status, 0);
	assert.match(broken.output, /::warning title=Agent readiness::the scorer gave no report/);
});
