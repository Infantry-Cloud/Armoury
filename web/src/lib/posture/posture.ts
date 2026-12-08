// The posture call (`GET /api/v1/posture`) and its words: summary, ages from the answer's server time, estimate, percent, claim and gap rows.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import { surfaces } from '$lib/messages/catalogue';
import { ageWords, estimateWords, home, whereWords } from '$lib/messages/home';

type Schemas = components['schemas'];
export type Posture = Schemas['Posture'];
export type PostureGap = Schemas['PostureGap'];
export type FreshnessFeed = Schemas['FreshnessFeed'];

const POSTURE = '/api/v1/posture';
/** How often Home asks again while software waits its turn (EXPERIENCE Checking band). */
export const POLL_MS = 10_000;

export const postureKey = ['posture'] as const;

export async function loadPosture(fetch: typeof globalThis.fetch): Promise<Posture> {
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await api.GET(POSTURE);
	if (!data) throw apiError('GET', POSTURE, error, response);
	return data;
}

/** Home polls while the Checking band shows, and during a first enumeration (AC 2 backlog). */
export function pollInterval(posture: Posture | undefined): number | false {
	if (!posture) return false;
	const enumerating = posture.connections > 0 && posture.provenance.coverage.in_scope === 0;
	return posture.checking.active || enumerating ? POLL_MS : false;
}

/** Seconds from `at` to the answer's own server time (never the browser clock). */
export const secondsBefore = (at: string, asOf: string): number =>
	Math.max(0, (Date.parse(asOf) - Date.parse(at)) / 1_000);

/** "41 min ago", measured from the answer's `as_of`. */
export const age = (at: string, asOf: string): string => ageWords(secondsBefore(at, asOf));

/** The estimate in words; none when the server has none. */
export const estimate = (seconds: number | undefined): string | undefined =>
	seconds === undefined ? undefined : estimateWords(seconds);

/** The whole percent checked, rounded down, so 99.9 % never reads as 100 %. */
export const percent = (checked: number, total: number): number =>
	total === 0 ? 0 : Math.floor((checked * 100) / total);

/** The one summary line under the title (before Story 2.10's issue counts). */
export function summaryLine(posture: Posture): string {
	const { in_scope: total, scanned } = posture.provenance.coverage;
	if (posture.connections === 0) return surfaces.homeNoSources;
	if (total === 0) return home.noSoftware;
	return scanned === total ? home.allChecked(total) : home.someChecked(scanned, total);
}

const version = (value: string) => (value.startsWith('v') ? value : `v${value}`);

/** The uniformity claim (O18): "All N … the same way" only with one Syft and one Grype version. */
export function claim(posture: Posture): string | undefined {
	const checked = posture.provenance.coverage.scanned;
	const versions = (name: string) =>
		posture.provenance.sources
			.filter((source) => source.name === name && source.count > 0)
			.map((source) => version(source.version));
	const [syft, grype] = [versions('syft'), versions('grype')];
	if (checked === 0 || syft.length === 0 || grype.length === 0) return undefined;
	if (syft.length === 1 && grype.length === 1) return home.claimSame(checked, syft[0], grype[0]);
	return home.claimMixed(checked, syft, grype);
}

/** The host a person knows a connection by. */
export function host(url: string): string {
	try {
		return new URL(url).host;
	} catch {
		return url;
	}
}

/** Where a gap row links: its cause. */
export type GapLink = 'connections' | 'sources' | 'software';

export const gapLink = (gap: PostureGap): GapLink =>
	gap.kind === 'unreachable' ? 'connections' : gap.kind === 'no_database' ? 'sources' : 'software';

export const GAP_LINK_LABELS: Record<GapLink, string> = {
	connections: home.openConnections,
	sources: home.openSources,
	software: home.seeInSoftware
};

/** The sentence of a gap row, ending "Their issues are unknown, not absent.", or for an unreachable one what it shows. */
export function gapSentence(gap: PostureGap, asOf: string): string {
	const source = gap.source;
	const where = source ? whereWords(source.count, gap.count, host(source.url)) : '';
	const body = {
		waiting: () => home.gapWaiting(gap.count, where),
		failed: () => home.gapFailed(gap.count, where),
		unsupported: () => home.gapUnsupported(gap.count, where),
		no_database: () => home.gapNoDatabase(gap.count, where),
		unreachable: () =>
			home.gapUnreachable(
				host(source?.url ?? ''),
				gap.since ? age(gap.since, asOf) : undefined,
				gap.count
			)
	}[gap.kind]();
	const known = gap.kind === 'unreachable' && gap.count > 0;
	const ending = known ? home.knewWhenReached(host(source?.url ?? '')) : home.unknownNotAbsent;
	return `${body} ${ending}`;
}

/** A gap row's heading: an unreachable connection's software is as of its last check (DW-108). */
export const gapHeading = (gap: PostureGap): string =>
	gap.kind === 'unreachable' ? home.cantBeUpdated : home.notCheckedYet;

/** One freshness entry as the strip shows it: the label, its term, its age or none, and stale. */
export type FreshnessItem = { label: string; term: string; age: string; stale: boolean };

export function freshnessItems(posture: Posture): FreshnessItem[] {
	return posture.provenance.freshness.map((feed) => {
		const vulnerability = feed.feed === 'vulnerability_db';
		const missing = vulnerability ? home.notHereYet : home.notReadYet;
		return {
			label: vulnerability ? home.vulnerabilityData : home.packages,
			term: vulnerability ? home.vulnerabilityTerm : home.packagesTerm,
			age: feed.as_of ? age(feed.as_of, posture.as_of) : missing,
			stale: feed.stale
		};
	});
}
