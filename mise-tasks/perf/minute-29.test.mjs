// Story 2.12 (NFR1): `perf:minute-29` appends a pass, miss, `fail at <step>` or `miss at <step>` row, exits 1 on a miss
// or a failure, adds no row on an interrupt (SIGINT 130, SIGTERM 143), always deletes the namespace it created, and
// closes stdin for every command. Runs in the fast-tier `test-tasks` gate step with shims first on PATH: `okteto`,
// `kubectl` and `npm` record their arguments and stdin; `npx … playwright test` writes the spec's timings as M29_SPEC
// says (pass, miss, fail-connect, none). M29_FAIL names the call that exits 1, M29_SLEEP the call that takes 2 s, and
// M29_INTERRUPT / M29_TERMINATE the call that sends SIGINT / SIGTERM to the task and exits 130 / 143.
// One flat test, no subtests, so the JUnit testcase keeps the planned check name.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const TASK = fileURLToPath(new URL('./minute-29', import.meta.url));
const REPO_ROOT = fileURLToPath(new URL('../..', import.meta.url));
const HEADER = '| Date (UTC) | Revision | Result | Total | Steps |\n| --- | --- | --- | --- | --- |\n';
const SPEC_STEPS = ['ready', 'sign-in', 'connect', 'home', 'software', 'agent', 'runtime'];

const SH_SHIM = (tool) =>
	[
		'#!/bin/sh',
		'stdin=$(head -c 16)',
		`printf '%s\\t%s\\t%s\\n' "${tool}" "$stdin" "$*" >> "$M29_CALLS"`,
		`call="${tool} $1"`,
		'if [ "$call" = "$M29_INTERRUPT" ]; then kill -INT "$PPID"; exit 130; fi',
		'if [ "$call" = "$M29_TERMINATE" ]; then kill -TERM "$PPID"; exit 143; fi',
		'if [ "$call" = "$M29_FAIL" ]; then exit 1; fi',
		'if [ "$call" = "$M29_SLEEP" ]; then sleep 2; fi',
		`if [ "${tool}" = kubectl ] && [ "$1" = port-forward ]; then echo 'Forwarding from 127.0.0.1:43210 -> 8080'; fi`,
		'exit 0',
		'',
	].join('\n');

// The spec stand-in: the steps it finished, as the real spec writes them.
const NPX_SHIM = `#!/usr/bin/env node
const { appendFileSync, readFileSync, writeFileSync } = require('node:fs');
const args = process.argv.slice(2);
appendFileSync(process.env.M29_CALLS, \`npx\\t\${readFileSync(0, 'utf8').slice(0, 16)}\\t\${args.join(' ')}\\n\`);
if (!args.includes('test') || process.env.M29_SPEC === 'none') process.exit(0);
const steps = ${JSON.stringify(SPEC_STEPS)};
const mode = process.env.M29_SPEC;
const run = { steps: [] };
const done = mode === 'fail-connect' ? steps.indexOf('connect') : steps.length;
for (const name of steps.slice(0, done)) run.steps.push({ name, end: Date.now() + run.steps.length });
if (mode === 'miss') run.steps.at(-1).end = Number(process.env.ARMOURY_MINUTE29_DEADLINE) + 1000;
if (mode === 'fail-connect') run.failed = 'connect';
else run.done = true;
writeFileSync(process.env.ARMOURY_MINUTE29_TIMINGS, JSON.stringify(run));
process.exit(run.failed ? 1 : 0);
`;

function shimBin(dir) {
	const bin = join(dir, 'bin');
	mkdirSync(bin);
	for (const tool of ['okteto', 'kubectl', 'npm']) writeFileSync(join(bin, tool), SH_SHIM(tool));
	writeFileSync(join(bin, 'npx'), NPX_SHIM);
	for (const tool of ['okteto', 'kubectl', 'npm', 'npx']) chmodSync(join(bin, tool), 0o755);
	return bin;
}

// Runs the task with stdin offered ("yes") and returns its exit, output, new record rows and calls.
function runTask(dir, bin, extra) {
	const workdir = mkdtempSync(join(dir, 'run-'));
	const calls = join(workdir, 'calls.log');
	const record = join(workdir, 'record.md');
	writeFileSync(record, HEADER);
	// NOTE: a file, not `input`: a task that exits before it reads a pipe fails the write with EPIPE (CI run 50644643467).
	const offered = join(workdir, 'stdin.txt');
	writeFileSync(offered, 'yes\n');
	const stdin = openSync(offered, 'r');
	const result = spawnSync(TASK, [], {
		cwd: workdir,
		encoding: 'utf8',
		stdio: [stdin, 'pipe', 'pipe'],
		timeout: 60_000,
		env: {
			PATH: `${bin}${delimiter}${process.env.PATH}`,
			HOME: workdir,
			TMPDIR: workdir,
			MISE_PROJECT_ROOT: REPO_ROOT,
			ARMOURY_OKTETO_CONTEXT: 'm29-okteto-context',
			ARMOURY_KUBE_CONTEXT: 'm29-kube-context',
			ARMOURY_MINUTE29_RECORD: record,
			M29_CALLS: calls,
			M29_SPEC: 'pass',
			...extra,
		},
	});
	closeSync(stdin);
	const parsed = (existsSync(calls) ? readFileSync(calls, 'utf8').split('\n').filter(Boolean) : []).map((line) => {
		const [tool, stdin, args] = line.split('\t');
		return { tool, stdin, args };
	});
	const created = parsed.find(({ args }) => args.startsWith('namespace create '))?.args.split(' ')[2];
	return {
		error: result.error?.code,
		status: result.status,
		output: `${result.stdout}${result.stderr}`,
		rows: readFileSync(record, 'utf8').slice(HEADER.length).split('\n').filter(Boolean),
		readStdin: parsed.filter(({ stdin }) => stdin !== '').map(({ tool, args }) => `${tool} ${args}`),
		createdOwn: /^armoury-perf-/.test(created ?? ''),
		deletedOwn: parsed.some(({ tool, args }) => tool === 'okteto' && args === `namespace delete ${created}`),
		deletes: parsed.filter(({ args }) => /\bdelete\b/.test(args)).length,
		specRan: parsed.some(({ tool, args }) => tool === 'npx' && args.includes('playwright test')),
	};
}

const DURATION = '\\d+m \\d{2}s';
// The steps text: prepare (its duration given or any), the finished steps, then the step in progress.
const stepsText = (finished, unfinished, prepare = DURATION) =>
	[
		`prepare ${prepare} \\(not counted\\)`,
		...finished.map((step) => `${step} ${DURATION}`),
		...(unfinished ? [`${unfinished} ${DURATION} \\(unfinished\\)`] : []),
	].join(' · ');
const row = (result, steps, total = DURATION) =>
	new RegExp(
		`^\\| \\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}Z \\| ([0-9a-f]{12}|unknown) \\| ${result} \\| ${total} \\| ${steps} \\|$`,
	);

test('perf:minute-29 records pass, miss and fail rows, adds none on interrupt and always deletes its namespace', (t) => {
	const dir = mkdtempSync(join(tmpdir(), 'minute-29-'));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const bin = shimBin(dir);
	const ALL = ['install', ...SPEC_STEPS];

	const runs = {
		// A 2 s prepare: the Total still counts only from `okteto deploy`.
		pass: runTask(dir, bin, { M29_SLEEP: 'okteto build' }),
		miss: runTask(dir, bin, { M29_SPEC: 'miss' }),
		missAtStep: runTask(dir, bin, { M29_SPEC: 'fail-connect', ARMOURY_MINUTE29_BUDGET_MS: '1' }),
		seedFails: runTask(dir, bin, { M29_FAIL: 'kubectl wait' }),
		deployFails: runTask(dir, bin, { M29_FAIL: 'okteto deploy' }),
		forwardFails: runTask(dir, bin, { M29_FAIL: 'kubectl port-forward' }),
		specFails: runTask(dir, bin, { M29_SPEC: 'fail-connect' }),
		specSilent: runTask(dir, bin, { M29_SPEC: 'none' }),
		interrupt: runTask(dir, bin, { M29_INTERRUPT: 'okteto deploy' }),
		terminate: runTask(dir, bin, { M29_TERMINATE: 'okteto deploy' }),
	};
	const UP_TO_CONNECT = ['install', 'ready', 'sign-in'];
	const expected = {
		pass: { status: 0, row: row('pass', stepsText(ALL, null, '0m 0[2-9]s'), '0m 0[01]s'), specRan: true },
		miss: { status: 1, row: row('miss', stepsText(ALL)), specRan: true },
		missAtStep: { status: 1, row: row('miss at connect', stepsText(UP_TO_CONNECT, 'connect')), specRan: true },
		seedFails: { status: 1, row: row('fail at prepare', '-', '-'), specRan: false },
		deployFails: { status: 1, row: row('fail at install', stepsText([], 'install')), specRan: false },
		forwardFails: { status: 1, row: row('fail at ready', stepsText(['install'], 'ready')), specRan: false },
		specFails: { status: 1, row: row('fail at connect', stepsText(UP_TO_CONNECT, 'connect')), specRan: true },
		specSilent: { status: 1, row: row('fail at spec', stepsText(['install'], 'spec')), specRan: true },
		interrupt: { status: 130, row: null, specRan: false },
		terminate: { status: 143, row: null, specRan: false },
	};
	for (const [name, run] of Object.entries(runs)) {
		const want = expected[name];
		assert.deepEqual(
			{
				error: run.error,
				status: run.status,
				rowMatches: want.row === null ? run.rows.length === 0 : run.rows.length === 1 && want.row.test(run.rows[0]),
				specRan: run.specRan,
				readStdin: run.readStdin,
				createdOwn: run.createdOwn,
				deletedOwn: run.deletedOwn,
				deletes: run.deletes,
			},
			{ error: undefined, status: want.status, rowMatches: true, specRan: want.specRan, readStdin: [], createdOwn: true, deletedOwn: true, deletes: 1 },
			`${name}: ${run.rows.join('\n')}\n${run.output}`,
		);
	}
	assert.match(runs.miss.output, /blocking finding/);
	assert.match(runs.missAtStep.output, /blocking finding/);
});
