// Stories 4.8 and 4.9: the `perf/reeval/measure.mjs` stage times and gates (end of life read on a detail), and `perf:reeval`'s rows, exits and cleanup
// through `okteto`/`kubectl`/`cosign` shims (SA_FAIL fails a call, SA_INTERRUPT / SA_TERMINATE signal the task).
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import * as measure from '../../perf/reeval/measure.mjs';

const TASK = fileURLToPath(new URL('./reeval', import.meta.url));
const REPO_ROOT = fileURLToPath(new URL('../..', import.meta.url));
const HEADER = '| Date (UTC) | Revision | Path | Fleet | Result | Re-evaluation | Enrichment re-join | Full re-check | Other |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n';
const { databases } = JSON.parse(readFileSync(new URL('../../perf/reeval/databases.json', import.meta.url), 'utf8'));
const V = Object.fromEntries(Object.entries(databases).map(([name, db]) => [name, measure.versionOf(db)]));

const T0 = Date.parse('2026-12-18T10:00:00Z');
const at = (s) => T0 + s * 1000;
const log = (s, message, fields = {}) => JSON.stringify({ timestamp: new Date(at(s)).toISOString().replace('Z', '123Z'), level: 'INFO', fields: { message, ...fields } });
const TOOLS = [
	log(-9000, 'SBOM generation configured', { sbom_workers: 4 }),
	log(-9000, 'scanning configured', { scan_workers: 2 }),
	log(-8000, 'SBOM generated', { artifact_id: 'tiny', packages: 3, spawn_ms: 4, run_ms: 900 }),
	log(-7000, 'SBOM scanned', { artifact_id: 'tiny', findings: 0, spawn_ms: 3, run_ms: 9003 }),
];
// B active at 0, its diff 60 s → 11 min, done at 31 min; C active at 2 h, its full run done 30 min later.
const DELTA = [
	log(0, 'Grype DB activated', { version: V.b }),
	log(60, 'computing the Grype DB delta', { previous: V.a, current: V.b }),
	log(660, 're-evaluation started', { version: V.b, previous: V.a, keys: 8930, ids: 11000, selected: 40 }),
	log(1860, 'fleet evaluated against the Grype DB', { version: V.b, previous: V.a, mode: 'delta', selected: 40, not_reevaluated: 0 }),
];
const FULL_RUN = [
	log(7200, 'Grype DB activated', { version: V.c }),
	log(7260, 're-evaluation started', { version: V.c, selected: 50 }),
	...Array.from({ length: 10 }, (_, i) => log(7300 + i * 60, 'SBOM scanned', { artifact_id: `a${i}`, spawn_ms: 1, run_ms: 9000 })),
];
const FULL_DONE = log(9000, 'fleet evaluated against the Grype DB', { version: V.c, mode: 'full', selected: 50, not_reevaluated: 0 });
const ONLINE_LOG = [...TOOLS, ...DELTA, ...FULL_RUN, FULL_DONE, 'not json'];

const FLEET = { repositories: 300, tags: 10, bases: 30, expected: 3030 };
const reads = Object.fromEntries(['posture', 'findings', 'artifacts'].map((endpoint) => [endpoint, { count: 100, errors: 0, p50: 50, p95: 120, max: 130 }]));
const feeds = (rejoinS) =>
	Object.fromEntries(measure.FEEDS.map((feed) => [feed, { opened_at: at(1900), first_request_at: at(1950), seen_at: at(1950 + rejoinS), refused_before_open: 3 }]));
const ONLINE = {
	source: 'online',
	fleet: FLEET,
	databases: V,
	initial: { done_s: 21000, stop: 'done' },
	checked_before: 3030,
	delta: { listed_at: at(-30), done_at: at(1870) },
	enrichment: feeds(600),
	full: { active_at: at(7210), done_at: at(9010), stopped_at: at(9010) },
	reads,
	verification: { ms: 900, status: 'intact', entries: 9000 },
	storage: { before: 40e6, evaluated: 900e6, reevaluated: 950e6 },
};
const BUNDLE = { ...ONLINE, source: 'bundle', delta: undefined, enrichment: undefined, full: undefined, bundle: { upload_start: at(-300), answered_at: at(-200), done_at: at(1870) } };
const BUNDLE_LOG = [...TOOLS, log(-200, 'feed bundle imported', { manifest_digest: 'sha256:x' }), ...DELTA.slice(1)];
const HEALTH = { restarts: 0, ooms: 0 };

test('reeval measure times the stages, the full re-check, each re-join, the gates and the row', () => {
	const all = measure.events([...ONLINE_LOG, ONLINE_LOG[5]]);
	const stages = measure.reevaluation(all, V.b);
	assert.deepEqual(stages, { total_s: 1860, import_s: null, diff_s: 600, rematch_s: 1200, selected: 40, keys: 8930, ids: 11000, mode: 'delta', not_reevaluated: 0 });
	// A run started `full` (the Pod lost its previous DB) has no diff, even after a logged delta computation.
	const restarted = measure.reevaluation(measure.events([...DELTA.slice(0, 2), log(900, 're-evaluation started', { version: V.b, selected: 50 }), log(1000, 'fleet evaluated against the Grype DB', { version: V.b, mode: 'full', selected: 50 })]), V.b);
	assert.deepEqual([restarted.diff_s, restarted.mode, restarted.total_s], [null, 'full', 1000]);
	assert.ok(measure.misses(ONLINE, restarted, measure.rejoins(feeds(1))).includes('delta diff'));
	// Not done before C: the rescans so far project the re-match and the total (10 of 40 in 600 s → 2,400 s).
	const unfinished = measure.reevaluation(
		measure.events([...DELTA.slice(0, 3), ...Array.from({ length: 10 }, (_, i) => log(700 + i * 50, 'SBOM scanned', { artifact_id: `b${i}` })), log(1260, 'Grype DB activated', { version: V.c }), log(1300, 'SBOM scanned', { artifact_id: 'c0' })]),
		V.b,
	);
	assert.deepEqual([unfinished.total_s, unfinished.rematch_checked, unfinished.rematch_window_s, unfinished.rematch_projected_s, unfinished.total_projected_s], [null, 10, 600, 2400, 3060]);
	assert.match(measure.report({ ...ONLINE }, [...TOOLS, ...DELTA.slice(0, 3), log(700, 'SBOM scanned', { artifact_id: 'b0', spawn_ms: 1, run_ms: 9000 })], HEALTH, 'D', 'R').row, /online not done \(activation → done, projected .*\) · .* · re-match - \(1 rescanned in 0m 40s, projected /);
	// Bundle: from the upload start (the import counts), not from an activation.
	const bundle = measure.reevaluation(measure.events(BUNDLE_LOG), V.b, at(-300));
	assert.deepEqual([bundle.total_s, bundle.import_s, bundle.diff_s], [2160, 100, 600]);

	// Full: done in 30 min chooses full; at 45 min still full; not done gives the projection and delta.
	const full = measure.fullRecheck(all, V.c, at(9010));
	assert.deepEqual(full, { done_s: 1800, finished_s: 1800, checked: 50, of: 50, projected_s: null, mode: 'full', not_reevaluated: 0 });
	// A run that finished with failed rescans is not done, so it cannot choose full.
	const failedFull = measure.fullRecheck(measure.events([...FULL_RUN, log(7290, 'fleet evaluated against the Grype DB', { version: V.c, mode: 'full', selected: 50, not_reevaluated: 46 })]), V.c, at(9010));
	assert.deepEqual([failedFull.done_s, failedFull.finished_s, failedFull.checked, measure.choice(failedFull)], [null, 90, 4, 'delta']);
	assert.equal(measure.choice({ done_s: 2700, mode: 'full' }), 'full');
	assert.equal(measure.choice({ done_s: 2701, mode: 'full' }), 'delta');
	// Only a `full` run can choose full: a quick delta run on C says nothing about a full re-check.
	assert.equal(measure.choice({ done_s: 600, mode: 'delta' }), 'delta');
	const slow = measure.fullRecheck(measure.events([...DELTA, ...FULL_RUN]), V.c, at(10800));
	assert.deepEqual(slow, { done_s: null, checked: 10, of: 50, projected_s: 18000, mode: null });
	assert.equal(measure.choice(slow), 'delta');
	assert.equal(measure.fullRecheck(measure.events(DELTA), V.c, at(10800)), null);
	// The restarted Pod's activation counts when the old Pod also logged one.
	assert.equal(measure.fullRecheck(measure.events([log(7000, 'Grype DB activated', { version: V.c }), ...FULL_RUN, FULL_DONE]), V.c, at(9010)).done_s, 1800);
	// A second activation after the run began: that run's finish is not timed from it.
	const twice = measure.fullRecheck(
		measure.events([
			log(0, 'Grype DB activated', { version: V.c }),
			log(30, 're-evaluation started', { version: V.c, selected: 50 }),
			log(3000, 'Grype DB activated', { version: V.c }),
			log(5400, 'fleet evaluated against the Grype DB', { version: V.c, mode: 'full', selected: 50, not_reevaluated: 0 }),
		]),
		V.c,
		at(5400),
	);
	assert.equal(twice.done_s, null);
	assert.equal(measure.choice(twice), 'delta');

	assert.deepEqual(measure.rejoins(feeds(600)), { kev: 600, epss: 600, cve_list: 600, osv: 600, end_of_life: 600 });
	assert.equal(measure.rejoins({ kev: { first_request_at: at(1) } }).kev, null);
	assert.deepEqual(measure.misses(ONLINE, stages, measure.rejoins(feeds(600)), full), []);
	assert.deepEqual(measure.misses(ONLINE, { ...stages, total_s: 3601 }, measure.rejoins(feeds(3601)), full), ['delta', 'kev re-join', 'epss re-join', 'cve_list re-join', 'osv re-join', 'end_of_life re-join']);
	// Story 4.9: an end-of-life re-join over the 1 h bound misses alone.
	const slowEndOfLife = { ...feeds(600), end_of_life: { ...feeds(600).end_of_life, seen_at: at(1950 + 3601) } };
	assert.deepEqual(measure.misses(ONLINE, stages, measure.rejoins(slowEndOfLife), full), ['end_of_life re-join']);
	// A stage not measured is a miss.
	assert.deepEqual(measure.misses(ONLINE, measure.reevaluation([], V.b), measure.rejoins(feeds(1)), full), ['delta', 'delta diff', 'delta subset', 'delta re-match']);
	// The full re-check: not measured, or finished with rescans not re-evaluated, is a miss; not done in its cap is not.
	assert.deepEqual(measure.misses(ONLINE, stages, measure.rejoins(feeds(600)), null), ['full re-check not measured']);
	assert.deepEqual(measure.misses(ONLINE, stages, measure.rejoins(feeds(600)), failedFull), ['full re-check not re-evaluated']);
	assert.deepEqual(measure.misses(ONLINE, stages, measure.rejoins(feeds(600)), slow), []);
	// The driver never read the fleet on B, or the fleet was not fully evaluated on A.
	assert.deepEqual(measure.misses({ ...ONLINE, delta: { listed_at: at(-30), done_at: null } }, stages, measure.rejoins(feeds(600)), full), ['delta posture']);
	assert.deepEqual(measure.misses({ ...ONLINE, checked_before: 3000 }, stages, measure.rejoins(feeds(600)), full), ['initial evaluation']);
	// D6: a feed the gate never refused before its open was not closed, so its re-join is no first load.
	const openFeeds = { ...feeds(600), kev: { ...feeds(600).kev, refused_before_open: 0 } };
	assert.deepEqual(measure.misses({ ...ONLINE, enrichment: openFeeds }, stages, measure.rejoins(openFeeds), full), ['kev not closed']);
	assert.deepEqual(measure.misses(BUNDLE, { ...bundle, total_s: 3700 }, {}), ['bundle']);
	assert.deepEqual(measure.misses(BUNDLE, { ...bundle, not_reevaluated: 46 }, {}), ['bundle not re-evaluated']);
	assert.deepEqual(measure.misses({ ...BUNDLE, bundle: { ...BUNDLE.bundle, done_at: null } }, bundle, {}), ['bundle posture']);

	// R11 of a re-evaluation: the diff plus the selected rescans, with and without a matcher sidecar.
	const costs = { scanWorkers: 2, grype: { meanRunMs: 9000, spawnMs: 1 }, dbOpenMs: 8000 };
	assert.equal(
		measure.r11Line({ diff_s: 3000, selected: 200 }, costs),
		'R11: diff 50m 00s + 200 selected × 9.0 s mean Grype run ÷ 2 scan workers = 1.1 h against 1 h; ' +
			'a long-lived matcher sidecar saves 8.0 s per scan (spawn + DB open): 51m 40s, so it would bring it under 1 h; it does not shorten the diff',
	);
	assert.match(measure.r11Line({ diff_s: 3550, selected: 200 }, costs), /: 1\.0 h, so it would not bring it under 1 h;/);
	assert.match(measure.r11Line(stages, costs), /= 13m 00s against 1 h; .*: 10m 20s, but it is under 1 h without one;/);
	assert.match(measure.r11Line({ diff_s: null, selected: 40 }, costs), /^R11: not evaluated/);
	assert.equal(measure.verdict(ONLINE, []), 'pass');
	assert.equal(measure.verdict({ ...ONLINE, fleet: { ...FLEET, tags: 2 } }, []), 'smoke');
	assert.equal(measure.verdict({ ...ONLINE, fleet: { ...FLEET, repositories: 10 } }, ['delta']), 'smoke miss: delta');

	// Posture predicates of the driver.
	const posture = (active, sources, freshness = []) => ({ checking: { active }, provenance: { coverage: { in_scope: 3030 }, sources, freshness } });
	const db = (version, count, current) => ({ name: 'grype_db', version, count, current });
	assert.equal(measure.evaluatedOn(posture(false, [db(V.b, 3000, true), db(V.a, 0, false)]), V.b, 3030), true);
	assert.equal(measure.evaluatedOn(posture(false, [db(V.b, 2000, true), db(V.a, 1000, false)]), V.b, 3030), false);
	assert.equal(measure.evaluatedOn(posture(true, [db(V.b, 3000, true)]), V.b, 3030), false);
	assert.equal(measure.dbActive(posture(false, [db(V.a, 3000, false), db(V.b, 0, true)]), V.b), true);
	assert.equal(measure.feedSeen(posture(false, [], [{ feed: 'kev', as_of: new Date(at(100)).toISOString() }]), 'kev', at(130)), true);
	assert.equal(measure.feedSeen(posture(false, [], [{ feed: 'kev', as_of: new Date(at(0)).toISOString() }]), 'kev', at(3600)), false);
	assert.equal(measure.feedSeen(posture(false, [], [{ feed: 'kev' }]), 'kev', at(0)), false);
	// Story 4.9: end of life is read on an artifact's detail, by its `end_of_life` source `at`.
	const detail = (sources) => ({ provenance: { sources } });
	const eol = (s) => ({ name: 'end_of_life', version: 'v', count: 1, at: new Date(at(s)).toISOString() });
	assert.equal(measure.detailSeen(detail([eol(100)]), at(130)), true);
	assert.equal(measure.detailSeen(detail([eol(0)]), at(3600)), false);
	assert.equal(measure.detailSeen(detail([{ name: 'grype_db', version: 'v', count: 1, at: new Date(at(100)).toISOString() }]), at(0)), false);
	assert.equal(measure.detailSeen(undefined, at(0)), false);

	const pass = measure.report(ONLINE, ONLINE_LOG, HEALTH, 'D', 'R');
	assert.equal(pass.status, 'pass');
	assert.match(pass.row, /^\| D \| R \| online \| 300 × 10 \+ 30 bases \(3,030\) \| pass \| online 31m 00s \(activation → done\) · diff 10m 00s · subset 40 of 3,030 \(keys 8,930, IDs 11,000\) · re-match 20m 00s \| KEV 10m 00s · EPSS 10m 00s · CVE List 10m 00s · OSV 10m 00s · End of life 10m 00s \| done 30m 00s \(50 of 50, full\) · choice full \| initial evaluation on A 5\.8 h · read p95 posture 120 ms .*verification 900 ms \(intact, 9,000 entries\) · restarts 0, OOM 0 · database 40 MB → 900 MB → 950 MB \|$/);
	assert.doesNotMatch(pass.row, /R11/);
	const rerouted = { ...feeds(600), cve_list: { ...feeds(600).cve_list, baseline_rerouted: 1 } };
	assert.match(measure.report({ ...ONLINE, enrichment: rerouted }, ONLINE_LOG, HEALTH, 'D', 'R').row, /· CVE List 10m 00s \(baseline rerouted, DW-178\) · OSV/);
	assert.equal(measure.versionOf(databases.b), 'v6.1.10_2026-12-16T06:19:50Z');
	const miss = measure.report({ ...ONLINE, enrichment: feeds(4000) }, ONLINE_LOG, HEALTH, 'D', 'R');
	assert.match(miss.row, /\| miss: kev re-join, epss re-join, cve_list re-join, osv re-join, end_of_life re-join \|.* · R11: /);
	assert.match(measure.report(BUNDLE, BUNDLE_LOG, HEALTH, 'D', 'R').row, /\| bundle \| .* \| pass \| bundle 36m 00s \(upload start → done\) · import 1m 40s · diff 10m 00s .* \| - \| - \|/);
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
		`if [ "${tool}" = cosign ]; then`,
		'  while [ $# -gt 0 ]; do [ "$1" = --output-key-prefix ] && { echo key > "$2.key"; echo PUBLIC > "$2.pub"; }; shift; done',
		'fi',
		`if [ "${tool}" = kubectl ]; then`,
		'  case "$*" in',
		'    logs*scale-driver*) cat "$SA_DRIVER_LOG" ;;',
		'    logs*armoury-control-plane*) cat "$SA_CP_LOG" ;;',
		// The first phase read finds the driver running, so its requests are acted on.
		'    "get pod/scale-driver"*) if [ -f "$SA_CALLS.ran" ]; then echo "$SA_PHASE"; else touch "$SA_CALLS.ran"; echo Running; fi ;;',
		'    "get pods"*) echo "armoury-control-plane-0 0 "; case "$(cat "$SA_CALLS")" in *"delete pod"*) echo "armoury-control-plane-1 0 " ;; esac ;;',
		'    "get deployment/armoury-control-plane"*) echo "registry.invalid/armoury@sha256:abc" ;;',
		'    "get pod/bundle-"*) echo "${SA_BUNDLE:-Running true}" ;;',
		'    exec*"bundle scope"*) echo "{}" ;;',
		'  esac',
		'fi',
		'exit 0',
		'',
	].join('\n');

function shimBin(dir) {
	const bin = join(dir, 'bin');
	mkdirSync(bin);
	for (const tool of ['okteto', 'kubectl', 'cosign']) {
		writeFileSync(join(bin, tool), SHIM(tool));
		chmodSync(join(bin, tool), 0o755);
	}
	return bin;
}

function runTask(dir, bin, { result = ONLINE, driver, controlPlane = ONLINE_LOG.join('\n'), ...extra } = {}) {
	const workdir = mkdtempSync(join(dir, 'run-'));
	const calls = join(workdir, 'calls.log');
	const record = join(workdir, 'record.md');
	writeFileSync(record, HEADER);
	const need = result.source === 'bundle' ? 'NEED bundle-b' : 'NEED restart';
	writeFileSync(join(workdir, 'driver.log'), driver ?? `2026-12-18T00:00:00Z connected\n${need}\nRESULT ${JSON.stringify(result)}\n`);
	writeFileSync(join(workdir, 'control-plane.log'), controlPlane ? `${controlPlane}\n` : '');
	const run = spawnSync(TASK, [], {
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
			ARMOURY_REEVAL_RECORD: record,
			ARMOURY_REEVAL_SOURCE: result.source,
			SA_CALLS: calls,
			SA_DRIVER_LOG: join(workdir, 'driver.log'),
			SA_CP_LOG: join(workdir, 'control-plane.log'),
			SA_PHASE: 'Succeeded',
			ARMOURY_REEVAL_POLL_S: '1',
			...extra,
		},
	});
	const parsed = (existsSync(calls) ? readFileSync(calls, 'utf8').split('\n').filter(Boolean) : []).map((line) => {
		const [tool, , args] = line.split('\t');
		return `${tool} ${args}`;
	});
	const created = parsed.find((call) => call.startsWith('okteto namespace create '))?.split(' ')[3];
	return {
		status: run.status,
		output: `${run.stdout}${run.stderr}`,
		rows: readFileSync(record, 'utf8').slice(HEADER.length).split('\n').filter(Boolean),
		calls: parsed,
		created,
		ownNamespace: /^armoury-perf-/.test(created ?? '') && parsed.includes(`okteto namespace delete ${created}`),
	};
}

const row = (path, result, rest = '.+') =>
	new RegExp(`^\\| \\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}Z \\| ([0-9a-f]{12}|unknown) \\| ${path} \\| [^|]+ \\| ${result} \\| ${rest} \\|$`);
const failed = (path, step) => row(path, `fail at ${step}`, '- \\| - \\| - \\| -');

test('perf:reeval records pass, miss, smoke and fail rows, adds none on interrupt and always deletes its namespace', (t) => {
	const dir = mkdtempSync(join(tmpdir(), 'reeval-'));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const bin = shimBin(dir);
	const smoke = { ...ONLINE, fleet: { repositories: 10, tags: 2, bases: 30, expected: 50 } };
	const runs = {
		pass: [runTask(dir, bin), 0, row('online', 'pass')],
		memory: [runTask(dir, bin, { ARMOURY_REEVAL_MEMORY: '12Gi' }), 0, row('online', 'pass')],
		miss: [runTask(dir, bin, { result: { ...ONLINE, enrichment: feeds(3700) } }), 1, row('online', 'miss: kev re-join, epss re-join, cve_list re-join, osv re-join, end_of_life re-join')],
		fullSlower: [runTask(dir, bin, { controlPlane: [...TOOLS, ...DELTA, ...FULL_RUN].join('\n') }), 0, row('online', 'pass')],
		bundle: [runTask(dir, bin, { result: BUNDLE, controlPlane: BUNDLE_LOG.join('\n') }), 0, row('bundle', 'pass')],
		smoke: [runTask(dir, bin, { result: smoke, ARMOURY_SCALE_REPOSITORIES: '10', ARMOURY_SCALE_TAGS: '2' }), 0, row('online', 'smoke')],
		smokeMiss: [runTask(dir, bin, { result: { ...smoke, full: undefined, enrichment: undefined }, controlPlane: TOOLS.join('\n') }), 1, row('online', 'smoke miss: delta, delta diff, .*')],
		seedFails: [runTask(dir, bin, { SA_FAIL: 'kubectl wait' }), 1, failed('online', 'seed')],
		buildFails: [runTask(dir, bin, { SA_FAIL: 'okteto build' }), 1, failed('online', 'build')],
		deployFails: [runTask(dir, bin, { SA_FAIL: 'okteto deploy' }), 1, failed('online', 'deploy')],
		envFails: [runTask(dir, bin, { SA_FAIL: 'kubectl set' }), 1, failed('online', 'env')],
		bundleFails: [runTask(dir, bin, { result: BUNDLE, SA_FAIL: 'kubectl exec' }), 1, failed('bundle', 'bundle')],
		bundleCreateFails: [runTask(dir, bin, { result: BUNDLE, SA_BUNDLE: 'Failed ' }), 1, failed('bundle', 'bundle')],
		driverFails: [runTask(dir, bin, { SA_PHASE: 'Failed', driver: 'FAIL DB A never became active\n' }), 1, failed('online', 'driver')],
		logsFail: [runTask(dir, bin, { controlPlane: DELTA.join('\n') }), 1, failed('online', 'logs')],
		interrupt: [runTask(dir, bin, { SA_INTERRUPT: 'okteto deploy' }), 130, null],
		terminate: [runTask(dir, bin, { SA_TERMINATE: 'okteto deploy' }), 143, null],
	};
	for (const [name, [run, status, want]] of Object.entries(runs)) {
		const rowMatches = want === null ? run.rows.length === 0 : run.rows.length === 1 && want.test(run.rows[0]);
		assert.deepEqual({ status: run.status, rowMatches, ownNamespace: run.ownNamespace }, { status, rowMatches: true, ownNamespace: true }, `${name}: ${run.rows.join('\n')}\n${run.output}`);
		// No secret reaches the record or an argument: the password and the key go to the cluster as files.
		assert.doesNotMatch(`${run.rows.join('\n')}\n${run.calls.join('\n')}`, /password=[^/ ]|BEGIN .*PRIVATE/i, name);
	}
	assert.match(runs.fullSlower[0].rows[0], /not done \(10 of 50, projected .*\) · choice delta/);
	assert.match(runs.miss[0].output, /blocking finding/);
	assert.doesNotMatch(runs.smokeMiss[0].output, /blocking finding/);
	assert.match(runs.driverFails[0].output, /the driver failed: DB A never became active/);
	// Online: deployed air-gapped, then connected to the gate; C is listed just before the deliberate delete.
	const online = runs.pass[0].calls;
	assert.ok(online.some((call) => /^okteto deploy .*--var ARMOURY_AIR_GAPPED=true --var ARMOURY_EXTRA_EGRESS=.*feed-gate/.test(call)));
	assert.ok(online.some((call) => /^kubectl set env .*ARMOURY_AIR_GAPPED=false .*ARMOURY_TEST_END_OF_LIFE_URL=\S*\/end-of-life .*ARMOURY_FEEDS_UPDATE_INTERVAL=1m ARMOURY_ENRICHMENT_UPDATE_INTERVAL=2m/.test(call)));
	const listC = online.findIndex((call) => /^kubectl exec .*pod\/feed-gate .*listing\/c/.test(call));
	const restart = online.findIndex((call) => /^kubectl delete pod .*app\.kubernetes\.io\/name=armoury-control-plane/.test(call));
	assert.ok(listC >= 0 && restart === listC + 1, online.join('\n'));
	// The new Pod after the deliberate delete is not counted as a restart.
	assert.match(runs.pass[0].rows[0], /· restarts 0, OOM 0 ·/);
	// DW-181: a memory limit for the run is set before the rollout and named in the row; none by default.
	assert.ok(!online.some((call) => call.startsWith('kubectl set resources ')));
	const memory = runs.memory[0].calls;
	const limit = memory.findIndex((call) => /^kubectl set resources deployment\/armoury-control-plane .*-c control-plane --limits=memory=12Gi/.test(call));
	assert.ok(limit >= 0 && limit < memory.findIndex((call) => call.startsWith('kubectl rollout status ')), memory.join('\n'));
	assert.match(runs.memory[0].rows[0], /· restarts 0, OOM 0 \(memory limit 12Gi\) ·/);
	assert.ok(online.some((call) => call.startsWith('kubectl create configmap feed-gate-settings ') && call.includes('--from-literal=GATE_FEEDS=closed')));
	assert.ok(runs.bundle[0].calls.some((call) => call.startsWith('kubectl create configmap feed-gate-settings ') && call.includes('--from-literal=GATE_FEEDS=open')));
	// Every kubectl call names the kube context and this run's own namespace.
	for (const name of ['pass', 'bundle']) {
		const { calls, created } = runs[name][0];
		const scoped = `--context sa-kube-context --namespace ${created}`;
		const unscoped = calls.filter((call) => call.startsWith('kubectl ') && !call.includes(scoped));
		assert.deepEqual(unscoped, [], name);
	}
	// Bundle: both bundles from the built image, the public key trusted; no gate egress.
	const bundle = runs.bundle[0].calls;
	assert.ok(['bundle-a', 'bundle-b'].every((name) => bundle.some((call) => call.startsWith('kubectl create') && call.includes(`${name}.yaml`))));
	assert.ok(bundle.some((call) => /^kubectl set env .*ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS=PUBLIC/.test(call)));
	assert.ok(!bundle.some((call) => /^okteto deploy .*feed-gate/.test(call)));
	assert.ok(bundle.some((call) => /^kubectl create secret generic bundle-key .*--from-file=password=/.test(call)));
});
