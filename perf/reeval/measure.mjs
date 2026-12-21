// The `perf:reeval` arithmetic (Story 4.8), pure: posture predicates of the driver, stage times from the
// control-plane log (D4), the full re-check and its projection (D5), re-join times (D6), gates, verdict and row.

// NOTE: in the driver Pod the ConfigMap holds the scale-anchor module beside this one (SCALE_MEASURE).
const scale = await import(globalThis.process?.env?.SCALE_MEASURE || '../scale-anchor/measure.mjs');
export const { ENDPOINTS, READ_TIMEOUT_MS, noteRead, summarise, seconds, row, fleetText, trackHealth, toolCosts } = scale;

/** Each bound in seconds (NFR5); the full re-check replaces the delta only within the 25 % margin (ARCH6). */
export const GATES = { boundS: 3600, fullChoiceS: 2700 };
export const FULL = { repositories: 300, tags: 10 };
export const FEEDS = ['kev', 'epss', 'cve_list', 'osv', 'end_of_life'];
const FEED_NAMES = { kev: 'KEV', epss: 'EPSS', cve_list: 'CVE List', osv: 'OSV', end_of_life: 'End of life' };
// Pod and driver clocks differ by NTP drift only; an `as_of` this far before the open still counts.
const SKEW_MS = 60_000;

/** The control plane's name of a pinned DB (`feeds.grype_databases.version`). */
export const versionOf = (db) => `${db.schemaVersion}_${db.built}`;

const grypeSources = (posture) => (posture?.provenance?.sources ?? []).filter(({ name }) => name === 'grype_db');

/** The DB that new scans use is `version`. */
export const dbActive = (posture, version) => grypeSources(posture).some((source) => source.version === version && source.current === true);

/** Nothing waits, the fleet is in scope and every checked artifact reads as evaluated against `version`. */
export function evaluatedOn(posture, version, expected) {
	if (!posture || posture.checking?.active !== false || (posture.provenance?.coverage?.in_scope ?? 0) < expected) return false;
	const used = grypeSources(posture).filter(({ count }) => count > 0);
	return used.length > 0 && used.every((source) => source.version === version);
}

/** The feed's freshness has an `as_of` from this open on: its first snapshot after the open is active. */
export function feedSeen(posture, feed, openedAt) {
	const asOf = (posture?.provenance?.freshness ?? []).find((entry) => entry.feed === feed)?.as_of;
	return asOf !== undefined && Date.parse(asOf) >= openedAt - SKEW_MS;
}

/** Story 4.9: end of life is not in the posture (O15), so an artifact detail's `end_of_life` source `at`
 * from this open on shows its snapshot after the open is active. */
export function detailSeen(detail, openedAt) {
	const at = (detail?.provenance?.sources ?? []).find((source) => source.name === 'end_of_life')?.at;
	return at !== undefined && Date.parse(at) >= openedAt - SKEW_MS;
}

/** The control plane's JSON log lines as `{at, message, fields}`, oldest first; a repeated line counts once. */
export function events(lines) {
	const found = [];
	for (const line of new Set(lines)) {
		let entry;
		try {
			entry = JSON.parse(line);
		} catch {
			continue;
		}
		const at = Date.parse(entry?.timestamp ?? '');
		if (!Number.isFinite(at) || !entry.fields?.message) continue;
		found.push({ at, message: entry.fields.message, fields: entry.fields });
	}
	return found.sort((a, b) => a.at - b.at);
}

const first = (all, message, test = () => true, from = -Infinity) => all.find((event) => event.message === message && event.at >= from && test(event.fields));
const span = (from, to) => (from !== undefined && to !== undefined && to >= from ? (to - from) / 1000 : null);
const number = (value) => (value === undefined || value === null ? null : Number(value));

/** A run not done before the next DB or the end of the log: its rescans so far project the re-match (as D5). */
function projection(all, version, start, started, done) {
	if (!started || done) return {};
	const next = all.find((event) => event.at > started.at && event.message === 'Grype DB activated' && event.fields.version !== version);
	const end = next?.at ?? all.at(-1).at;
	const checked = all.filter((event) => event.message === 'SBOM scanned' && event.at > started.at && event.at <= end).length;
	const selected = number(started.fields.selected);
	const rematch = checked > 0 && selected !== null ? ((end - started.at) / 1000) * (selected / checked) : null;
	const before = span(start, started.at);
	return {
		rematch_checked: checked,
		rematch_window_s: span(started.at, end),
		rematch_projected_s: rematch,
		total_projected_s: rematch === null || before === null ? null : before + rematch,
	};
}

/** The stages of the run against `version` (D4): from `startAt` (else its activation) to `fleet evaluated`. */
export function reevaluation(all, version, startAt = null) {
	const activated = first(all, 'Grype DB activated', (fields) => fields.version === version)?.at;
	const start = startAt ?? activated;
	const computing = first(all, 'computing the Grype DB delta', (fields) => fields.current === version);
	const started = first(all, 're-evaluation started', (fields) => fields.version === version);
	const done = first(all, 'fleet evaluated against the Grype DB', (fields) => fields.version === version);
	const imported = startAt === null ? undefined : all.find((event) => event.message === 'feed bundle imported' && event.at >= startAt)?.at;
	return {
		...projection(all, version, start, started, done),
		total_s: span(start, done?.at),
		import_s: span(start ?? undefined, imported),
		// Only a delta run has a diff: after a restart the run is `full`, and an earlier diff did not finish.
		diff_s: started?.fields.previous === undefined ? null : span(computing?.at, started?.at),
		rematch_s: span(started?.at, done?.at),
		selected: number(done?.fields.selected ?? started?.fields.selected),
		keys: number(started?.fields.keys),
		ids: number(started?.fields.ids),
		mode: done?.fields.mode ?? null,
		not_reevaluated: number(done?.fields.not_reevaluated),
	};
}

/** The full re-check of `version` (D5): done within the cap, else `SBOM scanned` lines give a projection. */
export function fullRecheck(all, version, stoppedAt) {
	// The last activation: the restarted Pod's, should the old Pod have begun C before it went.
	const activated = all.findLast((event) => event.message === 'Grype DB activated' && event.fields.version === version)?.at;
	if (activated === undefined) return null;
	// Only the run that started after that activation counts, so an earlier run's finish never does.
	const started = first(all, 're-evaluation started', (fields) => fields.version === version, activated);
	const done = started && first(all, 'fleet evaluated against the Grype DB', (fields) => fields.version === version, started.at);
	const of = number(started?.fields.selected);
	if (done) {
		// A run whose rescans failed finished without re-checking them, so it is not a full re-check.
		const missed = number(done.fields.not_reevaluated) ?? 0;
		const checked = number(done.fields.selected) - missed;
		return {
			done_s: missed > 0 ? null : span(activated, done.at),
			finished_s: span(activated, done.at),
			checked,
			of,
			projected_s: null,
			mode: done.fields.mode,
			not_reevaluated: missed,
		};
	}
	const checked = all.filter((event) => event.message === 'SBOM scanned' && event.at >= activated && event.at <= stoppedAt).length;
	const elapsed = Math.max(0, (stoppedAt - activated) / 1000);
	const projected = checked > 0 && of !== null ? (elapsed * of) / checked : null;
	return { done_s: null, checked, of, projected_s: projected, mode: started?.fields.mode ?? null };
}

/** ARCH6: the full re-check only when a `full` run was done in 45 minutes or less. */
export const choice = (full) => (full?.mode === 'full' && full.done_s !== null && full.done_s !== undefined && full.done_s <= GATES.fullChoiceS ? 'full' : 'delta');

/** Each feed's re-join (D6): its first proxied request after the open to the first posture read with its `as_of`. */
export function rejoins(enrichment) {
	return Object.fromEntries(
		FEEDS.map((feed) => {
			const { first_request_at: request, seen_at: seen } = enrichment?.[feed] ?? {};
			return [feed, request && seen ? Math.max(0, (seen - request) / 1000) : null];
		}),
	);
}

const over = (value) => value === null || value === undefined || value > GATES.boundS;

/** The missed gates; a stage not measured is a miss. A full re-check not done within its cap is a projection. */
export function misses(result, stages, joined, full = null) {
	const gate = result.source === 'bundle' ? 'bundle' : 'delta';
	const missed = [];
	if (!(result.checked_before >= result.fleet.expected)) missed.push('initial evaluation');
	if (over(stages?.total_s)) missed.push(gate);
	if (stages?.diff_s === null || stages?.diff_s === undefined) missed.push(`${gate} diff`);
	if (stages?.selected === null || stages?.selected === undefined) missed.push(`${gate} subset`);
	if (stages?.rematch_s === null || stages?.rematch_s === undefined) missed.push(`${gate} re-match`);
	// A run whose rescans failed finished without re-evaluating them.
	if (stages?.not_reevaluated > 0) missed.push(`${gate} not re-evaluated`);
	// The driver never read the fleet as evaluated on B.
	if ((result.source === 'bundle' ? result.bundle : result.delta)?.done_at == null) missed.push(`${gate} posture`);
	if (result.source === 'bundle') return missed;
	for (const feed of FEEDS) {
		if (over(joined?.[feed])) missed.push(`${feed} re-join`);
		// D6: a first load only when the gate refused the feed before its open.
		const entry = result.enrichment?.[feed];
		if (entry && !(entry.refused_before_open > 0)) missed.push(`${feed} not closed`);
	}
	if (!full) missed.push('full re-check not measured');
	else if (full.not_reevaluated > 0) missed.push('full re-check not re-evaluated');
	return missed;
}

export const isSmoke = (fleet) => fleet.repositories < FULL.repositories || fleet.tags < FULL.tags;

/** `pass`, `miss: <gates>`, `smoke` or `smoke miss: <gates>`; a smoke run is never a pass. */
export function verdict(result, missed) {
	const prefix = isSmoke(result.fleet) ? 'smoke' : '';
	if (missed.length === 0) return prefix || 'pass';
	return `${prefix ? `${prefix} ` : ''}miss: ${missed.join(', ')}`;
}

/** R11 for a re-evaluation: diff + selected × mean Grype run ÷ scan workers, with and without a matcher sidecar. */
export function r11Line(stages, costs) {
	const workers = costs.scanWorkers;
	const runMs = costs.grype.meanRunMs;
	if (stages?.diff_s == null || stages?.selected == null || !workers || !runMs) {
		return 'R11: not evaluated (no diff, subset, scan worker count or Grype runs were logged)';
	}
	const total = (perScanMs) => stages.diff_s + (stages.selected * perScanMs) / 1000 / workers;
	const saved = (costs.grype.spawnMs ?? 0) + (costs.dbOpenMs ?? 0);
	const now = total(runMs);
	const sidecar = total(Math.max(1, runMs - saved));
	const under = now <= GATES.boundS ? 'but it is under 1 h without one' : `so it would ${sidecar <= GATES.boundS ? '' : 'not '}bring it under 1 h`;
	return (
		`R11: diff ${seconds(stages.diff_s)} + ${count(stages.selected)} selected × ${ms(runMs)} mean Grype run ÷ ${workers} scan workers = ${seconds(now)} against 1 h; ` +
		`a long-lived matcher sidecar saves ${ms(saved)} per scan (spawn + DB open): ${seconds(sidecar)}, ${under}; it does not shorten the diff`
	);
}

const count = (value) => (value === null || value === undefined ? '-' : Number(value).toLocaleString('en-GB'));
const ms = (value) => (value === null || value === undefined ? '-' : value >= 1000 ? `${(value / 1000).toFixed(1)} s` : `${Math.round(value)} ms`);
const megabytes = (bytes) => (bytes === null || bytes === undefined ? '-' : `${Math.round(bytes / 1_000_000).toLocaleString('en-GB')} MB`);

function reevaluationCell(result, stages) {
	const from = result.source === 'bundle' ? 'upload start' : 'activation';
	const projected = stages.total_projected_s == null ? '' : `, projected ${seconds(stages.total_projected_s)}`;
	const total = stages.total_s === null ? `not done (${from} → done${projected})` : `${seconds(stages.total_s)} (${from} → done)`;
	const parts = [`${result.source} ${total}${stages.mode && stages.mode !== 'delta' ? ` (mode ${stages.mode})` : ''}`];
	if (result.source === 'bundle') parts.push(`import ${seconds(stages.import_s)}`);
	parts.push(`diff ${seconds(stages.diff_s)}`);
	const keys = stages.keys === null ? '' : ` (keys ${count(stages.keys)}, IDs ${count(stages.ids)})`;
	parts.push(`subset ${count(stages.selected)} of ${count(result.checked_before)}${keys}`);
	const sofar = stages.rematch_checked === undefined ? '' : ` (${count(stages.rematch_checked)} rescanned in ${seconds(stages.rematch_window_s)}, projected ${seconds(stages.rematch_projected_s)})`;
	parts.push(`re-match ${seconds(stages.rematch_s)}${sofar}`);
	if (stages.not_reevaluated) parts.push(`not re-evaluated ${count(stages.not_reevaluated)}`);
	return parts.join(' · ');
}

function fullCell(full) {
	if (!full) return 'not measured · choice delta';
	let state = `not done (${count(full.checked)} of ${count(full.of)}, projected ${seconds(full.projected_s)})`;
	if (full.done_s !== null) state = `done ${seconds(full.done_s)} (${count(full.checked)} of ${count(full.of)}, ${full.mode ?? '-'})`;
	else if (full.finished_s !== undefined) state = `finished ${seconds(full.finished_s)} with ${count(full.checked)} of ${count(full.of)} re-checked`;
	return `${state} · choice ${choice(full)}`;
}

/** The record row's cells after Date and Revision (Path, Fleet, Result, Re-evaluation, Enrichment re-join, Full re-check, Other). */
export function rowCells(result, { stages, joined, full, health, status, r11 }) {
	const rerouted = (feed) => (result.enrichment?.[feed]?.baseline_rerouted > 0 ? ' (baseline rerouted, DW-178)' : '');
	const enrichment = result.source === 'bundle' ? '-' : FEEDS.map((feed) => `${FEED_NAMES[feed]} ${seconds(joined[feed])}${rerouted(feed)}`).join(' · ');
	const reads = ENDPOINTS.map((endpoint) => `${endpoint} ${ms(result.reads?.[endpoint]?.p95)}`).join(' · ');
	const samples = ENDPOINTS.reduce((sum, endpoint) => sum + (result.reads?.[endpoint]?.count ?? 0), 0);
	const errors = ENDPOINTS.reduce((sum, endpoint) => sum + (result.reads?.[endpoint]?.errors ?? 0), 0);
	const storage = result.storage ?? {};
	const verification = result.verification
		? `verification ${ms(result.verification.ms)} (${result.verification.status}, ${count(result.verification.entries)} entries)`
		: 'verification -';
	const other = [
		`initial evaluation on A ${result.initial?.done_s === null || result.initial?.done_s === undefined ? `not done (${result.initial?.stop ?? '-'})` : seconds(result.initial.done_s)}`,
		`read p95 ${reads} (${count(samples)} reads, errors ${errors})`,
		verification,
		`restarts ${health.restarts}, OOM ${health.ooms}${health.memory ? ` (memory limit ${health.memory})` : ''}`,
		`database ${megabytes(storage.before)} → ${megabytes(storage.evaluated)} → ${megabytes(storage.reevaluated)}`,
	];
	if (status !== 'pass' && status !== 'smoke') other.push(r11);
	return [result.source, fleetText(result.fleet), status, reevaluationCell(result, stages), enrichment, result.source === 'bundle' ? '-' : fullCell(full), other.join(' · ')];
}

/** Everything the task needs from the driver result and the log: `{status, row, r11}`. */
export function report(result, lines, health, date, revision) {
	const all = events(lines);
	const b = result.databases.b;
	const stages = reevaluation(all, b, result.source === 'bundle' ? (result.bundle?.upload_start ?? null) : null);
	if (result.source === 'bundle' && result.bundle?.upload_start === undefined) stages.total_s = null;
	const joined = rejoins(result.enrichment);
	const full = result.source === 'bundle' ? null : fullRecheck(all, result.databases.c, result.full?.stopped_at ?? Date.now());
	const status = verdict(result, misses(result, stages, joined, full));
	const r11 = r11Line(stages, toolCosts(lines));
	const cells = rowCells(result, { stages, joined, full, health, status, r11 });
	return { status, row: row([date, revision, ...cells]), r11 };
}
