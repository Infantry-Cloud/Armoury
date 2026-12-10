// Where software runs (Story 3.5): the Deployed / Not deployed groups, line 2 of a row, Runs in and the Where it runs lines;
// a quiet cluster's copies read "as of" its last heartbeat (Story 3.6).
import type { components } from '$lib/api/schema';
import { ageWords } from '$lib/messages/home';
import { software } from '$lib/messages/software';

type Schemas = components['schemas'];
export type ArtifactDeployment = Schemas['ArtifactDeployment'];
export type DeploymentCounts = Schemas['DeploymentCounts'];
export type RunningLocation = Schemas['RunningLocation'];

/** Seconds from `at` to `now`, never below 0. */
const since = (at: string, now: number) => Math.max(0, (now - Date.parse(at)) / 1_000);

/** Deployed: copies run in a connected cluster; packages and OCI content never run. */
export const isDeployed = (row: { deployment?: ArtifactDeployment }): boolean =>
	(row.deployment?.copies ?? 0) > 0;

/** The group heading above row `at` once an agent has reported: at the first row of each group on the page. */
export function groupStart(
	rows: { deployment?: ArtifactDeployment }[],
	at: number,
	counts: DeploymentCounts | undefined
): 'deployed' | 'not_deployed' | undefined {
	if (!counts) return undefined;
	const deployed = isDeployed(rows[at]);
	if (at > 0 && isDeployed(rows[at - 1]) === deployed) return undefined;
	return deployed ? 'deployed' : 'not_deployed';
}

/** Runs in: the one cluster, "3 clusters" or "Not deployed". */
export const runsInWords = (deployment: ArtifactDeployment): string =>
	deployment.copies === 0
		? software.notDeployed
		: deployment.clusters === 1 && deployment.cluster
			? deployment.cluster
			: software.clusters(deployment.clusters);

/** "Last deployed 12 days ago", or "Never deployed". */
export const lastDeployedWords = (deployment: ArtifactDeployment, now: number): string =>
	deployment.last_deployed_at
		? software.lastDeployed(ageWords(since(deployment.last_deployed_at, now)))
		: software.neverDeployed;

/** "prod-eu-west · 4 copies", "3 clusters · 9 copies", else the last-deployed words. */
export const deploymentWords = (deployment: ArtifactDeployment, now: number): string =>
	deployment.copies > 0
		? software.runsWhere(runsInWords(deployment), deployment.copies)
		: lastDeployedWords(deployment, now);

/** "14:02", in the reader's time zone. */
export const clock = (at: string, timeZone?: string): string =>
	new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit', timeZone }).format(
		new Date(at)
	);

/** A line that may read "as of" a time: amber, with the clock, never by colour alone. */
export type Line = { text: string; asOf: boolean };

/** Where it runs: one line per running location, "prod-eu-west/payments/payments-api · 4 copies · as of 14:02". */
export const runningPaths = (locations: RunningLocation[] | undefined, timeZone?: string): Line[] =>
	(locations ?? [])
		.filter((location) => location.copies > 0)
		.map((location) => {
			const parts = [
				software.locationPath(location.cluster, location.namespace, location.workload_name)
			];
			if (location.copies > 1) parts.push(software.locationCopies(location.copies));
			if (location.as_of) parts.push(software.locationAsOf(clock(location.as_of, timeZone)));
			return { text: parts.join(' '), asOf: location.as_of !== undefined };
		});
