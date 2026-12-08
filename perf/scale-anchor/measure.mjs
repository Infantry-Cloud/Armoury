// The scale-anchor arithmetic (Story 2.13), pure: percentiles, window rate and projection, estimate
// error, Syft and Grype costs from control-plane log lines, the verdict, the R11 line and the record row.

/** The gates (NFR1, NFR3) and the full fleet (D1); a smaller fleet or shorter timing is a smoke run. */
export const GATES = { projectedHours: 18, p95Ms: 500, estimateTolerance: 0.25 };
export const FULL = { repositories: 300, tags: 10, warmupS: 600, windowS: 3600 };
export const ENDPOINTS = ['posture', 'findings', 'artifacts'];
export const READ_TIMEOUT_MS = 30_000;
// The Grype runs that count toward its DB open: SBOMs this small take almost no matching (D5).
const TINY_SBOM_PACKAGES = 5;

const mean = (values) => (values.length ? values.reduce((sum, value) => sum + value, 0) / values.length : null);

/** Nearest-rank percentile of `values` (0 < p ≤ 100); null when there are none. */
export function percentile(values, p) {
	if (values.length === 0) return null;
	const sorted = [...values].sort((a, b) => a - b);
	return sorted[Math.max(0, Math.ceil((p / 100) * sorted.length) - 1)];
}

/** Adds one read to an endpoint's samples; an errored read counts its time, a timed-out one at least the timeout. */
export function noteRead(sample, outcome) {
	const ms = outcome.timedOut ? Math.max(outcome.ms ?? 0, READ_TIMEOUT_MS) : outcome.ms;
	if (Number.isFinite(ms)) sample.ms.push(ms);
	if (!outcome.error) return;
	sample.errors += 1;
	sample.lastError = outcome.error;
}

export function summarise(samples, errors = 0) {
	return {
		count: samples.length,
		errors,
		p50: percentile(samples, 50),
		p95: percentile(samples, 95),
		max: samples.length ? Math.max(...samples) : null,
	};
}

/** Checked artifacts per hour between two posture readings `{at_s, checked}`. */
export function windowRate(start, end) {
	const hours = (end.at_s - start.at_s) / 3600;
	return hours > 0 ? (end.checked - start.checked) / hours : 0;
}

/** Hours from connect to the projected completion: window end + remaining ÷ window rate. */
export function projectHours({ endS, checked, expected, ratePerHour }) {
	const remaining = Math.max(0, expected - checked);
	if (remaining === 0) return endS / 3600;
	return ratePerHour > 0 ? endS / 3600 + remaining / ratePerHour : Infinity;
}

/** The Checking estimate's error against the actual remaining time, as a signed fraction. */
export function estimateError(estimateS, actualS) {
	return actualS > 0 ? (estimateS - actualS) / actualS : null;
}

/** Per-run Syft and Grype costs from the control plane's JSON log lines (a repeated line counts once). */
export function toolCosts(lines) {
	const packages = new Map();
	const syft = { spawn: [], run: [] };
	const grype = { spawn: [], run: [] };
	const runs = [];
	let sbomWorkers = null;
	let scanWorkers = null;
	for (const line of new Set(lines)) {
		let entry;
		try {
			entry = JSON.parse(line);
		} catch {
			continue;
		}
		const fields = entry?.fields ?? {};
		if (fields.message === 'SBOM generation configured') sbomWorkers = Number(fields.sbom_workers);
		if (fields.message === 'scanning configured' && fields.scan_workers !== undefined) scanWorkers = Number(fields.scan_workers);
		if (fields.message === 'SBOM generated' && fields.spawn_ms !== undefined) {
			packages.set(fields.artifact_id, Number(fields.packages));
			syft.spawn.push(Number(fields.spawn_ms));
			syft.run.push(Number(fields.run_ms));
		}
		if (fields.message === 'SBOM scanned' && fields.spawn_ms !== undefined) {
			grype.spawn.push(Number(fields.spawn_ms));
			grype.run.push(Number(fields.run_ms));
			runs.push({ artifact: fields.artifact_id, spawn: Number(fields.spawn_ms), run: Number(fields.run_ms) });
		}
	}
	const tiny = runs.filter(({ artifact }) => packages.has(artifact) && packages.get(artifact) <= TINY_SBOM_PACKAGES);
	const tinyRun = percentile(tiny.map(({ run }) => run), 50);
	const tinySpawn = percentile(tiny.map(({ spawn }) => spawn), 50);
	return {
		sbomWorkers,
		scanWorkers,
		syft: { runs: syft.run.length, spawnMs: percentile(syft.spawn, 50), runMs: percentile(syft.run, 50), runP95Ms: percentile(syft.run, 95), meanRunMs: mean(syft.run) },
		grype: { runs: grype.run.length, spawnMs: percentile(grype.spawn, 50), runMs: percentile(grype.run, 50), runP95Ms: percentile(grype.run, 95), meanRunMs: mean(grype.run) },
		dbOpenMs: tinyRun === null ? null : Math.max(0, tinyRun - tinySpawn),
		dbOpenRuns: tiny.length,
	};
}

/** The driver's state before the first posture reading. */
export const START = { enumerated_s: null, window_start: null, window: null, projected_h: null, ten_percent: null, estimate: null, done_s: null, stop: null, coverage: null };

/** One posture reading `{at_s, posture}` (posture null when its read failed) applied to the run's phases and stop rules (D2). */
export function advance(state, { at_s: atS, posture }, fleet, timing) {
	const next = { ...state };
	if (posture) {
		const coverage = posture.provenance.coverage;
		const checked = coverage.scanned;
		next.coverage = coverage;
		if (next.enumerated_s === null && coverage.in_scope >= fleet.expected) next.enumerated_s = atS;
		if (next.window_start === null && atS >= timing.warmup_s) next.window_start = { at_s: atS, checked };
		// The first reading at 10 % counts even without an estimate: a missing one is an `estimate` miss.
		if (next.ten_percent === null && checked >= fleet.expected / 10) next.ten_percent = { at_s: atS, estimate_s: posture.checking.estimate_seconds ?? null };
		const done = posture.checking.active === false && coverage.in_scope >= fleet.expected;
		const windowEnds = next.window_start !== null && atS >= next.window_start.at_s + timing.window_s;
		if (next.window === null && (done || windowEnds)) {
			// A fleet done before the warm-up ends counts from connect.
			const start = next.window_start ?? { at_s: 0, checked: 0 };
			const rate = windowRate(start, { at_s: atS, checked });
			next.window = { start_s: start.at_s, end_s: atS, checked_start: start.checked, checked_end: checked, rate_per_h: rate };
			next.projected_h = done ? atS / 3600 : projectHours({ endS: atS, checked, expected: fleet.expected, ratePerHour: rate });
			if (!done && next.projected_h > GATES.projectedHours) next.stop = 'throughput';
		}
		if (done) {
			next.done_s = atS;
			next.stop = 'done';
			if (next.ten_percent) {
				const actualS = atS - next.ten_percent.at_s;
				const error = next.ten_percent.estimate_s === null ? null : estimateError(next.ten_percent.estimate_s, actualS);
				next.estimate = { ...next.ten_percent, actual_s: actualS, error };
			}
		}
	}
	if (next.stop === null && atS >= timing.deadline_s) next.stop = 'deadline';
	return next;
}

export function isSmoke(fleet, timing) {
	return fleet.repositories < FULL.repositories || fleet.tags < FULL.tags || timing.warmup_s < FULL.warmupS || timing.window_s < FULL.windowS;
}

/** The missed gates of a driver result and its tool costs; an unmeasured gate is a miss. */
export function misses(result, costs) {
	const missed = [];
	const lateH = (result.done_s ?? 0) / 3600;
	if (result.projected_h === null || result.projected_h > GATES.projectedHours || lateH > GATES.projectedHours) missed.push('throughput');
	if (result.stop === 'deadline') missed.push('completion');
	for (const endpoint of ENDPOINTS) {
		const p95 = result.reads?.[endpoint]?.p95;
		if (p95 === null || p95 === undefined || p95 > GATES.p95Ms) missed.push(`${endpoint} p95`);
		if ((result.reads?.[endpoint]?.errors ?? 0) > 0) missed.push(`${endpoint} errors`);
	}
	const error = result.estimate?.error;
	if (error === null || error === undefined || Math.abs(error) > GATES.estimateTolerance) missed.push('estimate');
	if (!costs || costs.syft.runs === 0 || costs.grype.runs === 0 || costs.dbOpenMs === null) missed.push('tool costs');
	return missed;
}

/** `pass`, `miss: <gates>`, `smoke` or `smoke miss: <gates>`; a smoke run is never a pass. */
export function verdict(result, costs) {
	const missed = misses(result, costs);
	const prefix = isSmoke(result.fleet, result.timing) ? 'smoke' : '';
	if (missed.length === 0) return { status: prefix || 'pass', missed };
	return { status: `${prefix ? `${prefix} ` : ''}miss: ${missed.join(', ')}`, missed };
}

const perHour = (workers, ms) => (workers && ms ? (workers * 3600_000) / ms : null);
const fixed = (value, digits = 1) => (value === null || value === undefined || !Number.isFinite(value) ? '-' : value.toFixed(digits));

/** R11: would a long-lived Go matcher sidecar (no per-scan spawn and DB open) lift throughput? Rate = workers ÷ mean run. */
export function r11Line(costs) {
	const sbom = perHour(costs.sbomWorkers, costs.syft.meanRunMs);
	const scan = perHour(costs.scanWorkers, costs.grype.meanRunMs);
	if (sbom === null || scan === null) return 'R11: not evaluated (no worker counts or no Syft or Grype runs were logged)';
	const saved = (costs.grype.spawnMs ?? 0) + (costs.dbOpenMs ?? 0);
	const sidecar = perHour(costs.scanWorkers, Math.max(1, costs.grype.meanRunMs - saved));
	const bottleneck = sbom < scan ? 'SBOM' : 'scan';
	const lifts = bottleneck === 'scan' && sidecar > scan;
	const ceiling = Math.min(sbom, sidecar);
	return (
		`R11: SBOM stage ${fixed(sbom, 0)}/h (${costs.sbomWorkers} workers), scan stage ${fixed(scan, 0)}/h (${costs.scanWorkers} workers); ` +
		`a Go matcher sidecar saves ${fixed(saved, 0)} ms per scan (spawn + DB open), scan stage ${fixed(sidecar, 0)}/h; ` +
		`the ${bottleneck} stage bounds throughput, so the sidecar ${lifts ? `would lift it to about ${fixed(ceiling, 0)}/h` : 'would not lift it'}`
	);
}

/** `<m>m <ss>s` under an hour, else hours; rounded to whole seconds first, so never `1m 60s`. */
export function seconds(s) {
	if (s === null || s === undefined) return '-';
	const whole = Math.round(s);
	return whole < 3600 ? `${Math.floor(whole / 60)}m ${String(whole % 60).padStart(2, '0')}s` : `${fixed(s / 3600)} h`;
}
const signedPercent = (error) => (error === null || error === undefined ? 'not measured' : `${error >= 0 ? '+' : ''}${fixed(error * 100, 0)} %`);
const ms = (value) => (value === null || value === undefined ? '-' : value >= 1000 ? `${fixed(value / 1000)} s` : `${Math.round(value)} ms`);
const count = (value) => Number(value ?? 0).toLocaleString('en-GB');

/** The record row's cells after Date and Revision (Fleet, Result, Throughput, Read p95, Estimate, Tool costs, Other). */
export function rowCells(result, costs, health, status) {
	const window = result.window
		? `window ${seconds(result.window.start_s)}–${seconds(result.window.end_s)}: ${fixed(result.window.rate_per_h, 0)}/h · `
		: '';
	const throughput = `${window}projected ${fixed(result.projected_h)} h · ${result.done_s === null ? `stopped (${result.stop}) at ${seconds(result.stopped_s)}` : `done ${seconds(result.done_s)}`}`;
	const reads = ENDPOINTS.map((endpoint) => `${endpoint} ${ms(result.reads[endpoint].p95)}`).join(' · ');
	const samples = ENDPOINTS.reduce((sum, endpoint) => sum + result.reads[endpoint].count, 0);
	const errors = ENDPOINTS.reduce((sum, endpoint) => sum + result.reads[endpoint].errors, 0);
	const estimate = result.estimate
		? `at ${seconds(result.estimate.at_s)}: ${seconds(result.estimate.estimate_s)} vs actual ${seconds(result.estimate.actual_s)} (${signedPercent(result.estimate.error)})`
		: 'not measured';
	const tools =
		`Syft spawn ${ms(costs.syft.spawnMs)}, run ${ms(costs.syft.runMs)} p50 / ${ms(costs.syft.runP95Ms)} p95 (${count(costs.syft.runs)}) · ` +
		`Grype spawn ${ms(costs.grype.spawnMs)}, DB open ${ms(costs.dbOpenMs)}, run ${ms(costs.grype.runMs)} p50 / ${ms(costs.grype.runP95Ms)} p95 (${count(costs.grype.runs)}) · ` +
		`workers SBOM ${costs.sbomWorkers ?? '-'}, scan ${costs.scanWorkers ?? '-'}`;
	const coverage = result.coverage ?? {};
	const verification = result.verification
		? `verification ${ms(result.verification.ms)} (${result.verification.status}, ${count(result.verification.entries)} entries)`
		: 'verification -';
	const other = [
		`enumerated ${seconds(result.enumerated_s)}`,
		verification,
		`restarts ${health.restarts}, OOM ${health.ooms}`,
		`checked ${count(coverage.scanned)}, failed ${count(coverage.failed)}, unsupported ${count(coverage.unsupported)}`,
		`reads ${count(samples)} (errors ${errors})`,
	];
	if (status !== 'pass' && status !== 'smoke') other.push(r11Line(costs));
	return [fleetText(result.fleet), status, throughput, reads, estimate, tools, other.join(' · ')];
}

/** One markdown table row; a `|` inside a cell would split it. */
export function row(cells) {
	return `| ${cells.map((cell) => String(cell).replaceAll('|', '/')).join(' | ')} |`;
}

/** The fleet cell, also of a `fail at <step>` row. */
export function fleetText(fleet) {
	return `${fleet.repositories} × ${fleet.tags} + ${fleet.bases} bases (${count(fleet.expected)})`;
}

/** Restarts and OOM kills from `<pod> <restartCount> <reason>` lines; first reading = baseline, a new Pod = 1 restart. */
export function trackHealth(state, lines) {
	const next = state ? { ...state, pods: { ...state.pods } } : { pods: {}, restarts: 0, ooms: 0, baseline: true };
	for (const line of lines) {
		const [name, restartCount, reason] = line.trim().split(/\s+/);
		if (!name) continue;
		const restarts = Number(restartCount) || 0;
		if (!(name in next.pods)) {
			if (!next.baseline && Object.keys(next.pods).length > 0) next.restarts += 1;
			next.pods[name] = next.baseline ? restarts : 0;
		}
		const delta = restarts - next.pods[name];
		if (delta > 0) {
			next.restarts += delta;
			if (reason === 'OOMKilled') next.ooms += delta;
			next.pods[name] = restarts;
		}
	}
	next.baseline = false;
	return next;
}
