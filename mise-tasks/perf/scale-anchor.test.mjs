// Story 2.13: the `measure.mjs` gates, and `perf:scale-anchor`'s rows, exits and cleanup through `okteto`/`kubectl`
// shims (SA_FAIL fails a call, SA_INTERRUPT / SA_TERMINATE signal the task, SA_*_LOG feed `kubectl logs`).
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import * as measure from '../../perf/scale-anchor/measure.mjs';

const TASK = fileURLToPath(new URL('./scale-anchor', import.meta.url));
const REPO_ROOT = fileURLToPath(new URL('../..', import.meta.url));
const HEADER = '| Date (UTC) | Revision | Fleet | Result | Throughput | Read p95 | Estimate at 10 % | Tool costs | Other |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n';

const FULL_FLEET = { repositories: 300, tags: 10, bases: 30, expected: 3030 };
const FULL_TIMING = { warmup_s: 600, window_s: 3600, deadline_s: 86400, round_s: 10 };
const reads = (p95) => Object.fromEntries(measure.ENDPOINTS.map((endpoint) => [endpoint, { count: 100, errors: 0, p50: 50, p95, max: p95 + 10 }]));
const PASS_RESULT = {
	fleet: FULL_FLEET,
	timing: FULL_TIMING,
	enumerated_s: 250,
	window: { start_s: 605, end_s: 4210, checked_start: 100, checked_end: 600, rate_per_h: 499.3 },
	projected_h: 6.7,
	stop: 'done',
	stopped_s: 23000,
	done_s: 23000,
	estimate: { at_s: 2400, estimate_s: 19000, actual_s: 20600, error: (19000 - 20600) / 20600 },
	reads: reads(120),
	coverage: { in_scope: 3030, sbomd: 3030, scanned: 3030, failed: 0, unsupported: 0, no_database: 0, waiting: 0 },
	verification: { ms: 1200, status: 'intact', entries: 6100 },
};
const log = (message, fields) => JSON.stringify({ timestamp: '2026-12-08T00:00:00Z', level: 'INFO', fields: { message, ...fields } });
const CP_LINES = [
	log('SBOM generation configured', { sbom_workers: 2 }),
	log('scanning configured', { scan_workers: 2 }),
	log('SBOM generated', { artifact_id: 'tiny', packages: 3, spawn_ms: 4, run_ms: 900 }),
	log('SBOM generated', { artifact_id: 'big', packages: 400, spawn_ms: 6, run_ms: 9000 }),
	log('SBOM scanned', { artifact_id: 'tiny', findings: 0, spawn_ms: 3, run_ms: 2003 }),
	log('SBOM scanned', { artifact_id: 'big', findings: 40, spawn_ms: 5, run_ms: 4000 }),
	'not json',
];

test('scale-anchor measure computes percentiles, projection, estimate error, tool costs, verdicts and the row', () => {
	assert.equal(measure.percentile([], 95), null);
	assert.equal(measure.percentile([5, 1, 4, 2, 3], 50), 3);
	assert.equal(measure.percentile(Array.from({ length: 100 }, (_, i) => i + 1), 95), 95);

	// 500 checked in one hour after the warm-up; 2,430 remain, so 1.17 h + 4.86 h.
	const rate = measure.windowRate({ at_s: 600, checked: 100 }, { at_s: 4200, checked: 600 });
	assert.equal(rate, 500);
	assert.equal(measure.projectHours({ endS: 4200, checked: 600, expected: 3030, ratePerHour: rate }).toFixed(2), '6.03');
	assert.equal(measure.projectHours({ endS: 4200, checked: 600, expected: 3030, ratePerHour: 0 }), Infinity);
	assert.equal(measure.estimateError(7500, 10000), -0.25);

	// DB open: the median Grype run on SBOMs of ≤ 5 packages minus its spawn; a repeated line counts once.
	const costs = measure.toolCosts([...CP_LINES, CP_LINES[4]]);
	const { sbomWorkers, scanWorkers, dbOpenMs, dbOpenRuns } = costs;
	assert.deepEqual({ sbomWorkers, scanWorkers, dbOpenMs, dbOpenRuns, runs: [costs.syft.runs, costs.grype.runs] }, { sbomWorkers: 2, scanWorkers: 2, dbOpenMs: 2000, dbOpenRuns: 1, runs: [2, 2] });
	assert.deepEqual(measure.verdict(PASS_RESULT, costs), { status: 'pass', missed: [] });
	assert.equal(measure.verdict({ ...PASS_RESULT, reads: { ...reads(120), findings: { count: 9, errors: 0, p95: 501 } } }, costs).status, 'miss: findings p95');
	assert.equal(measure.verdict({ ...PASS_RESULT, estimate: { ...PASS_RESULT.estimate, error: 0.26 } }, costs).status, 'miss: estimate');
	const throughput = { ...PASS_RESULT, projected_h: 18.5, stop: 'throughput', done_s: null, estimate: null };
	assert.equal(measure.verdict(throughput, costs).status, 'miss: throughput, estimate');
	assert.equal(measure.verdict({ ...PASS_RESULT, stop: 'deadline', done_s: null, estimate: null }, costs).status, 'miss: completion, estimate');
	// Done after 18 h misses even when the window projected less.
	assert.equal(measure.verdict({ ...PASS_RESULT, done_s: 18 * 3600 + 1, stopped_s: 18 * 3600 + 1 }, costs).status, 'miss: throughput');
	// An errored read is a miss even when its p95 is in bounds.
	assert.equal(measure.verdict({ ...PASS_RESULT, reads: { ...reads(120), posture: { count: 100, errors: 1, p95: 120 } } }, costs).status, 'miss: posture errors');
	// No Syft or Grype run, or no DB-open sample, is a tool-costs miss.
	assert.equal(measure.verdict(PASS_RESULT, measure.toolCosts(CP_LINES.slice(0, 2))).status, 'miss: tool costs');
	assert.equal(measure.verdict(PASS_RESULT, measure.toolCosts([CP_LINES[3], CP_LINES[5]])).status, 'miss: tool costs');
	assert.equal(measure.verdict(PASS_RESULT).status, 'miss: tool costs');
	const smoke = { ...PASS_RESULT, fleet: { repositories: 20, tags: 3, bases: 30, expected: 90 } };
	assert.equal(measure.verdict(smoke, costs).status, 'smoke');
	assert.equal(measure.verdict({ ...PASS_RESULT, timing: { ...FULL_TIMING, window_s: 300 } }, costs).status, 'smoke');
	assert.equal(measure.verdict({ ...smoke, estimate: null }, costs).status, 'smoke miss: estimate');
	// An errored read counts its time; a timed-out one at least the 30 s timeout.
	const sample = { ms: [], errors: 0, lastError: '' };
	measure.noteRead(sample, { ms: 40, body: {} });
	measure.noteRead(sample, { ms: 12, error: 'answered 500' });
	measure.noteRead(sample, { ms: 29_990, error: 'timed out', timedOut: true });
	assert.deepEqual(sample, { ms: [40, 12, 30_000], errors: 2, lastError: 'timed out' });
	assert.deepEqual([119.7, 59.6, 0, 3599.6, 7200, null].map(measure.seconds), ['2m 00s', '1m 00s', '0m 00s', '1.0 h', '2.0 h', '-']);

	// SBOM stage 2 × 3600/4.95 s = 1,455/h, scan stage 2 × 3600/3.0015 s = 2,399/h: the SBOM stage bounds it.
	assert.match(measure.r11Line(costs), /^R11: SBOM stage 1455\/h \(2 workers\), scan stage 2399\/h .*saves 2003 ms per scan.*the SBOM stage bounds throughput, so the sidecar would not lift it$/);
	const slowScan = measure.toolCosts([CP_LINES[0], CP_LINES[1], CP_LINES[2], log('SBOM scanned', { artifact_id: 'tiny', spawn_ms: 3, run_ms: 30003 })]);
	assert.match(measure.r11Line(slowScan), /the scan stage bounds throughput, so the sidecar would lift it to about 8000\/h$/);
	assert.match(measure.r11Line(measure.toolCosts([])), /^R11: not evaluated/);

	const cells = measure.rowCells(throughput, costs, { restarts: 1, ooms: 1 }, 'miss: throughput, estimate');
	assert.equal(cells.length, 7);
	assert.equal(cells[0], '300 × 10 + 30 bases (3,030)');
	assert.match(cells[2], /projected 18\.5 h · stopped \(throughput\) at 6\.4 h/);
	assert.equal(cells[4], 'not measured');
	assert.match(cells[6], /restarts 1, OOM 1 .* R11: /);
	assert.doesNotMatch(measure.rowCells(PASS_RESULT, costs, { restarts: 0, ooms: 0 }, 'pass')[6], /R11/);
	const noEstimate = { ...PASS_RESULT, estimate: { at_s: 2400, estimate_s: null, actual_s: 20600, error: null } };
	assert.equal(measure.rowCells(noEstimate, costs, { restarts: 0, ooms: 0 }, 'miss: estimate')[4], 'at 40m 00s: - vs actual 5.7 h (not measured)');
	assert.equal(measure.row(['a|b', 'c']), '| a/b | c |');

	// Health: the first reading is the baseline; a restart, an OOM kill and a replaced Pod each count.
	let health = measure.trackHealth(null, ['cp-a 2 Error']);
	health = measure.trackHealth(health, ['cp-a 3 OOMKilled']);
	health = measure.trackHealth(health, ['cp-a 3 OOMKilled', 'cp-b 0 ']);
	assert.deepEqual({ restarts: health.restarts, ooms: health.ooms }, { restarts: 2, ooms: 1 });
});

test('scale-anchor advance follows the warm-up, a full window, the stop rules and the first 10 % reading', () => {
	const fleet = { expected: 1000 };
	const timing = { warmup_s: 600, window_s: 3600, deadline_s: 86400 };
	const checking = (active, estimate) => ({ active, ...(estimate === undefined ? {} : { estimate_seconds: estimate }) });
	const reading = (at_s, scanned, { active = true, estimate } = {}) => ({ at_s, posture: { checking: checking(active, estimate), provenance: { coverage: { in_scope: 1000, scanned } } } });
	const steps = (readings) => readings.reduce((state, next) => measure.advance(state, next, fleet, timing), measure.START);

	// Warm-up: no window start before 600 s; the first reading after it starts the window.
	assert.equal(steps([reading(590, 50)]).window_start, null);
	const started = steps([reading(590, 50), reading(605, 99)]);
	assert.deepEqual([started.window_start, started.enumerated_s], [{ at_s: 605, checked: 99 }, 590]);

	// The window lasts at least window_s from its own start, not from warmup_s + window_s.
	const open = steps([reading(605, 99), reading(4200, 600)]);
	assert.deepEqual([open.window, open.stop], [null, null]);
	const closed = measure.advance(open, reading(4210, 600), fleet, timing);
	assert.ok(closed.window.end_s - closed.window.start_s >= timing.window_s);
	assert.equal(closed.stop, null);

	// Throughput: a projection above 18 h at the window end stops the run.
	const slow = steps([reading(605, 99), reading(4210, 110)]);
	assert.deepEqual([slow.projected_h > 18, slow.stop], [true, 'throughput']);

	// Deadline: 24 h after connect; a failed posture read still applies it.
	assert.equal(steps([reading(605, 99), { at_s: 86_400, posture: null }]).stop, 'deadline');

	// Done before the window ends: the window closes at done, projected = done.
	const done = steps([reading(605, 120, { estimate: 300 }), reading(1000, 1000, { active: false })]);
	assert.deepEqual([done.window.start_s, done.window.end_s, done.projected_h, done.done_s, done.stop], [605, 1000, 1000 / 3600, 1000, 'done']);
	assert.deepEqual(done.estimate, { at_s: 605, estimate_s: 300, actual_s: 395, error: (300 - 395) / 395 });

	// 10 %: the first reading at 10 % checked is taken even without an estimate, which is then a miss.
	const late = steps([reading(300, 100), reading(310, 150, { estimate: 900 }), reading(1000, 1000, { active: false })]);
	assert.deepEqual(late.estimate, { at_s: 300, estimate_s: null, actual_s: 700, error: null });
	assert.ok(measure.misses({ ...PASS_RESULT, estimate: late.estimate }, measure.toolCosts(CP_LINES)).includes('estimate'));
});

const SHIM = (tool) =>
	[
		'#!/bin/sh',
		'stdin=$(head -c 16)',
		`printf '%s\\t%s\\t%s\\n' "${tool}" "$stdin" "$*" >> "$SA_CALLS"`,
		`call="${tool} $1"`,
		'if [ "$call" = "$SA_INTERRUPT" ]; then kill -INT "$PPID"; exit 130; fi',
		'if [ "$call" = "$SA_TERMINATE" ]; then kill -TERM "$PPID"; exit 143; fi',
		'if [ "$call" = "$SA_FAIL" ]; then exit 1; fi',
		`if [ "${tool}" = kubectl ]; then`,
		'  case "$*" in',
		'    logs*scale-driver*) cat "$SA_DRIVER_LOG" ;;',
		'    logs*armoury-control-plane*) cat "$SA_CP_LOG" ;;',
		'    "get pod/scale-driver"*) echo "$SA_PHASE" ;;',
		'    "get pods"*) echo "armoury-control-plane-0 0 " ;;',
		'  esac',
		'fi',
		'exit 0',
		'',
	].join('\n');

function shimBin(dir) {
	const bin = join(dir, 'bin');
	mkdirSync(bin);
	for (const tool of ['okteto', 'kubectl']) {
		writeFileSync(join(bin, tool), SHIM(tool));
		chmodSync(join(bin, tool), 0o755);
	}
	return bin;
}

// Runs the task with stdin offered ("yes") and returns its exit, output, new record rows and calls.
function runTask(dir, bin, { driver = `RESULT ${JSON.stringify(PASS_RESULT)}`, controlPlane = CP_LINES.join('\n'), ...extra } = {}) {
	const workdir = mkdtempSync(join(dir, 'run-'));
	const calls = join(workdir, 'calls.log');
	const record = join(workdir, 'record.md');
	writeFileSync(record, HEADER);
	writeFileSync(join(workdir, 'driver.log'), `2026-12-08T00:00:00Z connected\n${driver}\n`);
	writeFileSync(join(workdir, 'control-plane.log'), controlPlane ? `${controlPlane}\n` : '');
	const result = spawnSync(TASK, [], {
		cwd: workdir,
		encoding: 'utf8',
		input: 'yes\n',
		timeout: 60_000,
		env: {
			PATH: `${bin}${delimiter}${process.env.PATH}`,
			HOME: workdir,
			TMPDIR: workdir,
			MISE_PROJECT_ROOT: REPO_ROOT,
			ARMOURY_OKTETO_CONTEXT: 'sa-okteto-context',
			ARMOURY_KUBE_CONTEXT: 'sa-kube-context',
			ARMOURY_SCALE_RECORD: record,
			SA_CALLS: calls,
			SA_DRIVER_LOG: join(workdir, 'driver.log'),
			SA_CP_LOG: join(workdir, 'control-plane.log'),
			SA_PHASE: 'Succeeded',
			...extra,
		},
	});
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
	};
}

// A row of nine cells with the given Result cell; `rest` matches the cells after it.
const row = (result, rest = '.+') =>
	new RegExp(`^\\| \\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}Z \\| ([0-9a-f]{12}|unknown) \\| [^|]+ \\| ${result} \\| ${rest} \\|$`);
const FAIL_REST = '- \\| - \\| - \\| - \\| -';

test('perf:scale-anchor records pass, miss, smoke and fail rows, adds none on interrupt and always deletes its namespace', (t) => {
	const dir = mkdtempSync(join(tmpdir(), 'scale-anchor-'));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const bin = shimBin(dir);
	const smokeResult = { ...PASS_RESULT, fleet: { repositories: 20, tags: 3, bases: 30, expected: 90 }, timing: { ...FULL_TIMING, warmup_s: 60, window_s: 300 } };
	const smoke = { ARMOURY_SCALE_REPOSITORIES: '20', ARMOURY_SCALE_TAGS: '3', ARMOURY_SCALE_WARMUP_S: '60', ARMOURY_SCALE_WINDOW_S: '300' };

	const runs = {
		pass: runTask(dir, bin),
		miss: runTask(dir, bin, { driver: `RESULT ${JSON.stringify({ ...PASS_RESULT, reads: reads(640) })}` }),
		throughputMiss: runTask(dir, bin, {
			driver: `RESULT ${JSON.stringify({ ...PASS_RESULT, projected_h: 31.2, stop: 'throughput', stopped_s: 4210, done_s: null, estimate: null })}`,
		}),
		smoke: runTask(dir, bin, { ...smoke, driver: `RESULT ${JSON.stringify(smokeResult)}` }),
		smokeMiss: runTask(dir, bin, { ...smoke, driver: `RESULT ${JSON.stringify({ ...smokeResult, estimate: null })}` }),
		toolCostsMiss: runTask(dir, bin, { controlPlane: CP_LINES.slice(0, 2).join('\n') }),
		seedFails: runTask(dir, bin, { SA_FAIL: 'kubectl wait' }),
		buildFails: runTask(dir, bin, { SA_FAIL: 'okteto build' }),
		deployFails: runTask(dir, bin, { SA_FAIL: 'okteto deploy' }),
		driverFails: runTask(dir, bin, { SA_PHASE: 'Failed', driver: 'FAIL connecting http://fleet-registry:5000 answered 422' }),
		driverGone: runTask(dir, bin, { SA_PHASE: '' }),
		logsFail: runTask(dir, bin, { controlPlane: '' }),
		interrupt: runTask(dir, bin, { SA_INTERRUPT: 'okteto deploy' }),
		terminate: runTask(dir, bin, { SA_TERMINATE: 'okteto deploy' }),
	};
	const expected = {
		pass: { status: 0, row: row('pass', '.*projected 6\\.7 h · done 6\\.4 h \\| posture 120 ms · findings 120 ms · artifacts 120 ms \\| .*') },
		miss: { status: 1, row: row('miss: posture p95, findings p95, artifacts p95', '.*R11: .*') },
		throughputMiss: { status: 1, row: row('miss: throughput, estimate', '.*stopped \\(throughput\\).* \\| not measured \\| .*R11: .*') },
		smoke: { status: 0, row: row('smoke') },
		smokeMiss: { status: 1, row: row('smoke miss: estimate') },
		toolCostsMiss: { status: 1, row: row('miss: tool costs') },
		seedFails: { status: 1, row: row('fail at seed', FAIL_REST) },
		buildFails: { status: 1, row: row('fail at build', FAIL_REST) },
		deployFails: { status: 1, row: row('fail at deploy', FAIL_REST) },
		driverFails: { status: 1, row: row('fail at driver', FAIL_REST) },
		driverGone: { status: 1, row: row('fail at driver', FAIL_REST) },
		logsFail: { status: 1, row: row('fail at logs', FAIL_REST) },
		interrupt: { status: 130, row: null },
		terminate: { status: 143, row: null },
	};
	for (const [name, run] of Object.entries(runs)) {
		const want = expected[name];
		assert.deepEqual(
			{
				error: run.error,
				status: run.status,
				rowMatches: want.row === null ? run.rows.length === 0 : run.rows.length === 1 && want.row.test(run.rows[0]),
				readStdin: run.readStdin,
				createdOwn: run.createdOwn,
				deletedOwn: run.deletedOwn,
				deletes: run.deletes,
			},
			{ error: undefined, status: want.status, rowMatches: true, readStdin: [], createdOwn: true, deletedOwn: true, deletes: 1 },
			`${name}: ${run.rows.join('\n')}\n${run.output}`,
		);
	}
	assert.match(runs.pass.rows[0], /\| 300 × 10 \+ 30 bases \(3,030\) \|/);
	// The pass row carries the shim log's tool costs and the health poll's counts.
	assert.match(runs.pass.rows[0], /\| Syft spawn 4 ms, run 900 ms p50 \/ 9\.0 s p95 \(2\) · Grype spawn 3 ms, DB open 2\.0 s, run 2\.0 s p50 \/ 4\.0 s p95 \(2\) · workers SBOM 2, scan 2 \|/);
	assert.match(runs.pass.rows[0], /restarts 0, OOM 0/);
	assert.match(runs.miss.rows[0], /R11: SBOM stage \d+\/h \(2 workers\), scan stage \d+\/h \(2 workers\)/);
	assert.match(runs.smoke.rows[0], /\| 20 × 3 \+ 30 bases \(90\) \|/);
	assert.match(runs.miss.output, /blocking finding/);
	assert.match(runs.throughputMiss.output, /blocking finding/);
	assert.doesNotMatch(runs.smokeMiss.output, /blocking finding/);
	assert.match(runs.driverFails.output, /the driver failed: connecting/);
	// No secret reaches the record: the password stays in the chart Secret.
	for (const run of Object.values(runs)) assert.doesNotMatch(run.rows.join('\n'), /password/i);
});
