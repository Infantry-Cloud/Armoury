// Stories 2.11, 3.5 and 3.6: a row's line 2 and right column, where it runs, the step words, the Findings cell's gap, the source and DB words, the tab and the selection.
import { expect, test } from 'vitest';
import { ApiError } from '$lib/envelope';
import {
	builtWords,
	dbWords,
	isNotFound,
	issuesGap,
	pendingFor,
	rightColumn,
	secondLine,
	selectedId,
	sourceWords,
	stepping,
	tabOf,
	type Artifact,
	type ArtifactDetail,
	type Connection
} from './software';
import { deploymentWords, groupStart, runningPaths, runsInWords } from './deployment';

const row: Artifact = {
	id: 'a',
	name: 'payments-api',
	version: '3.4.1',
	type: 'image',
	source: { kind: 'registry', connection_id: 'c', host: 'ghcr.io' },
	state: 'checked',
	issues: 2
};
const down = {
	id: 'c',
	status: 'failing',
	last_success_at: '2026-12-07T14:02:00Z'
} as Connection;

test('line 2: the step, else the amber "As of" of a failing connection, else the host', () => {
	expect(secondLine({ ...row, step: 'checking_issues' }, [down])).toEqual({
		text: 'Checking for findings · step 2 of 2',
		asOf: false
	});
	expect(secondLine({ ...row, step: 'waiting' }, []).text).toBe('Waiting its turn');
	expect(secondLine(row, [down], 'UTC')).toEqual({ text: 'As of 14:02 · ghcr.io', asOf: true });
	expect(secondLine(row, [{ ...down, last_success_at: undefined }], 'UTC').text).toBe(
		'As of Not yet · ghcr.io'
	);
	expect(secondLine(row, [])).toEqual({ text: 'ghcr.io', asOf: false });
});

test('the right column: findings of checked software, else its state, and no packages first', () => {
	expect(rightColumn(row)).toBe('2 findings');
	expect(rightColumn({ ...row, issues: 1 })).toBe('1 finding');
	expect(rightColumn({ ...row, issues: 0 })).toBe('No findings');
	expect(rightColumn({ ...row, package_count: 0, issues: 0 })).toBe('No packages found');
	expect(rightColumn({ state: 'failed', package_count: 0 })).toBe('Couldn’t check');
	expect(rightColumn({ state: 'waiting' })).toBe('Not checked yet');
	expect(rightColumn({ state: 'failed' })).toBe('Couldn’t check');
	expect(rightColumn({ state: 'unsupported' })).toBe('Can’t check this type');
	expect(rightColumn({ state: 'no_database' })).toBe('Waiting for vulnerability data');
});

test('the source, DB and built words', () => {
	expect(sourceWords(row.source)).toBe('Registry · ghcr.io');
	expect(sourceWords({ kind: 'npm', connection_id: 'c', host: 'registry.npmjs.org' })).toBe(
		'Package feed · npm'
	);
	expect(dbWords('v6.1.10_2026-12-05T06:20:24Z')).toBe('v6.1.10 (5 Dec)');
	expect(dbWords('odd')).toBe('odd');
	const now = Date.parse('2026-12-07T12:00:00Z');
	expect(builtWords('2026-11-29T12:00:00Z', now)).toBe('8 days ago');
	expect(builtWords(undefined, now)).toBe('Unknown');
});

test('the Findings cell names a failure with its retry, a gap, or nothing for checked software', () => {
	const now = Date.parse('2026-12-07T12:00:00Z');
	const detail = { ...row, packages: { count: 3 }, package_count: 3 } as ArtifactDetail;
	expect(issuesGap(detail, now)).toBeUndefined();
	const failure = {
		stage: 'sbom' as const,
		reason: 'the registry refused',
		at: '2026-12-07T11:00:00Z'
	};
	expect(issuesGap({ ...detail, state: 'failed', failure }, now)).toBe(
		'We couldn’t read its packages. the registry refused. Trying again soon.'
	);
	const retrying = { ...failure, attempt: 2, next_attempt_at: '2026-12-07T12:30:00Z' };
	expect(issuesGap({ ...detail, state: 'failed', failure: retrying }, now)).toMatch(
		/Tried 2 times; trying again in 30 min\.$/
	);
	expect(issuesGap({ ...detail, package_count: 0 }, now)).toMatch(/^We found no packages/);
	expect(issuesGap({ ...detail, state: 'waiting', package_count: undefined }, now)).toMatch(
		/waiting its turn/
	);
});

test('the tab, the selection and the poll', () => {
	expect(tabOf('packages')).toBe('packages');
	expect(tabOf('nonsense')).toBe('overview');
	expect(tabOf(null)).toBe('overview');
	const other = { ...row, id: 'b' };
	expect(selectedId([row, other], 'b', null)).toBe('b');
	expect(selectedId([row, other], 'off-page', null)).toBe('off-page');
	expect(selectedId([row, other], 'gone', 'gone')).toBe(row.id);
	expect(selectedId([row, other], null, null)).toBe(row.id);
	expect(selectedId([], null, null)).toBeUndefined();
	expect(isNotFound(new ApiError(404, 'gone', 'GET /api/v1/artifacts/{id}'))).toBe(true);
	expect(isNotFound(new ApiError(500, 'down', 'GET /api/v1/artifacts/{id}'))).toBe(false);
	expect(pendingFor({ isPending: true, variables: 'a' }, 'a')).toBe(true);
	expect(pendingFor({ isPending: true, variables: 'a' }, 'b')).toBe(false);
	expect(pendingFor({ isPending: false, variables: 'a' }, 'a')).toBe(false);
	expect(stepping([row])).toBe(false);
	expect(stepping([row, { step: 'waiting' }])).toBe(true);
});

test('deployment words: line 2, the groups, Runs in and Where it runs', () => {
	const now = Date.parse('2026-12-07T12:00:00Z');
	const one = { copies: 4, clusters: 1, cluster: 'prod-eu-west' };
	expect(secondLine({ ...row, deployment: one }, [], undefined, now).text).toBe(
		'prod-eu-west · 4 copies'
	);
	expect(deploymentWords({ ...one, copies: 1 }, now)).toBe('prod-eu-west · 1 copy');
	expect(deploymentWords({ copies: 9, clusters: 3, cluster: 'a' }, now)).toBe(
		'3 clusters · 9 copies'
	);
	const stopped = { copies: 0, clusters: 0, last_deployed_at: '2026-11-25T12:00:00Z' };
	expect(deploymentWords(stopped, now)).toBe('Last deployed 12 days ago');
	expect(deploymentWords({ copies: 0, clusters: 0 }, now)).toBe('Never deployed');
	// The step and the amber "As of" come first; a package keeps its host.
	expect(secondLine({ ...row, deployment: one, step: 'waiting' }, [], undefined, now).text).toBe(
		'Waiting its turn'
	);
	expect(secondLine({ ...row, deployment: one }, [down], 'UTC', now).asOf).toBe(true);
	expect(secondLine({ ...row, type: 'package' }, [], undefined, now).text).toBe('ghcr.io');
	expect([runsInWords(one), runsInWords(stopped), runsInWords({ copies: 2, clusters: 2 })]).toEqual(
		['prod-eu-west', 'Not deployed', '2 clusters']
	);

	const counts = { deployed: 2, not_deployed: 5 };
	const rows = [{ deployment: one }, { deployment: one }, { deployment: stopped }, {}];
	expect(rows.map((_, at) => groupStart(rows, at, counts))).toEqual([
		'deployed',
		undefined,
		'not_deployed',
		undefined
	]);
	expect(groupStart([{}], 0, counts)).toBe('not_deployed');
	expect(groupStart(rows, 0, undefined)).toBeUndefined();

	const at = (copies: number, cluster: string, ended?: string) => ({
		cluster_id: 'c',
		cluster,
		namespace: 'payments',
		workload_kind: 'Deployment',
		workload_name: 'payments-api',
		copies,
		first_seen_at: '2026-11-01T00:00:00Z',
		last_seen_at: ended ?? '2026-12-07T12:00:00Z',
		ended_at: ended
	});
	const texts = (lines: { text: string }[]) => lines.map((line) => line.text);
	expect(
		texts(runningPaths([at(4, 'prod-eu-west'), at(1, 'dev'), at(0, 'old', '2026-11-25T12:00:00Z')]))
	).toEqual(['prod-eu-west/payments/payments-api · 4 copies', 'dev/payments/payments-api']);
	expect(runningPaths(undefined)).toEqual([]);
	// Story 3.6: a quiet cluster's location reads as of its last heartbeat.
	const quiet = { ...at(4, 'prod-eu-west'), as_of: '2026-12-07T14:02:00Z' };
	expect(runningPaths([quiet, at(1, 'dev')], 'UTC')).toEqual([
		{ text: 'prod-eu-west/payments/payments-api · 4 copies · as of 14:02', asOf: true },
		{ text: 'dev/payments/payments-api', asOf: false }
	]);
	expect(runningPaths([{ ...at(1, 'dev'), as_of: '2026-12-07T14:02:00Z' }], 'UTC')[0].text).toBe(
		'dev/payments/payments-api · as of 14:02'
	);
});

test('line 2 of software in a quiet cluster reads As of', () => {
	const now = Date.parse('2026-12-07T15:00:00Z');
	const quiet = { copies: 4, clusters: 1, cluster: 'prod-eu-west', as_of: '2026-12-07T14:02:00Z' };
	expect(secondLine({ ...row, deployment: quiet }, [], 'UTC', now)).toEqual({
		text: 'As of 14:02 · prod-eu-west · 4 copies',
		asOf: true
	});
	// The step still comes first; without copies there is nothing to read as of.
	const waiting = { ...row, deployment: quiet, step: 'waiting' as const };
	expect(secondLine(waiting, [], 'UTC', now)).toEqual({ text: 'Waiting its turn', asOf: false });
	const stopped = { copies: 0, clusters: 0, as_of: '2026-12-07T14:02:00Z' };
	expect(secondLine({ ...row, deployment: stopped }, [], 'UTC', now)).toEqual({
		text: 'Never deployed',
		asOf: false
	});
});
