// The posture call (`GET /api/v1/posture`) and its words: summary and stale caveats, ages from the answer's server time, estimate, percent, claim and gap rows.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import { surfaces } from '$lib/messages/catalogue';
import { ageWords, estimateWords, home, shortDuration, whereWords } from '$lib/messages/home';

type Schemas = components['schemas'];
export type Posture = Schemas['Posture'];
export type PostureGap = Schemas['PostureGap'];
export type FreshnessFeed = Schemas['FreshnessFeed'];
/** Whether each enrichment source is loaded; before one, an issue's details claim no check. */
export type EnrichmentLoaded = { kev: boolean; epss: boolean; cveList: boolean; osv: boolean };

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

/** Each stale feed's one caveat, as the control plane wrote it (Story 4.7). */
export const staleCaveats = (posture: Posture): string[] =>
	posture.provenance.freshness.flatMap((feed) => (feed.caveat ? [feed.caveat] : []));

/** The summary line with every stale feed's caveat after it, unchanged. */
export const withCaveats = (line: string, posture: Posture): string =>
	[line, ...staleCaveats(posture)].join(' ');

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

/** Settings → Connections holds the failing connections and each cluster's last heartbeat. */
const GAP_LINKS: Record<PostureGap['kind'], GapLink> = {
	waiting: 'software',
	failed: 'software',
	unsupported: 'software',
	no_database: 'sources',
	feed_missing: 'sources',
	unreachable: 'connections',
	not_reporting: 'connections',
	unmatched: 'connections'
};

export const gapLink = (gap: PostureGap): GapLink => GAP_LINKS[gap.kind];

/** A cluster that is not reporting: for how long, and what its copies show; else that it never reported. */
function notReporting(gap: PostureGap, asOf: string): string {
	const name = gap.cluster?.name ?? '';
	if (!gap.since) return home.gapNotReportedYet(name);
	return home.gapNotReporting(name, shortDuration(secondsBefore(gap.since, asOf)), gap.count);
}

export const GAP_LINK_LABELS: Record<GapLink, string> = {
	connections: home.openConnections,
	sources: home.openSources,
	software: home.seeInSoftware
};

/** The sentence of a gap row, ending "Their findings are unknown, not absent.", or for an unreachable one what it shows. */
export function gapSentence(gap: PostureGap, asOf: string): string {
	if (gap.kind === 'not_reporting') return notReporting(gap, asOf);
	// A feed name newer than this catalogue, or none, gets the generic sentence.
	if (gap.kind === 'feed_missing') {
		const feed = gap.feed;
		if (feed && Object.hasOwn(home.gapFeedMissing, feed)) return home.gapFeedMissing[feed];
		return home.gapFeedMissingAny;
	}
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
			),
		unmatched: () => home.gapUnmatched(gap.count)
	}[gap.kind]();
	const known = gap.kind === 'unreachable' && gap.count > 0;
	const ending = known ? home.knewWhenReached(host(source?.url ?? '')) : home.unknownNotAbsent;
	return `${body} ${ending}`;
}

/** A gap row's heading: an unreachable connection's software and a quiet cluster's copies are as of their last check (DW-108). */
const GAP_HEADINGS: Partial<Record<PostureGap['kind'], string>> = {
	unreachable: home.cantBeUpdated,
	not_reporting: home.cantBeUpdated,
	unmatched: home.runningNotMatched,
	feed_missing: home.notHereYetHeading
};

export const gapHeading = (gap: PostureGap): string => GAP_HEADINGS[gap.kind] ?? home.notCheckedYet;

/** One freshness entry as the strip shows it: the label, its term, its age (none for the clusters), and stale. */
export type FreshnessItem = { label: string; term: string; age?: string; stale: boolean };

/** "N clusters reporting", once any agent has reported; each heartbeat is in Settings → Connections. */
function clustersItem(posture: Posture): FreshnessItem[] {
	const runtime = posture.provenance.coverage.runtime;
	if (!runtime) return [];
	const total = runtime.reporting + runtime.stale + runtime.disconnected;
	return [
		{
			label: home.clustersReporting(runtime.reporting, total),
			term: home.agentsTerm,
			stale: runtime.reporting < total
		}
	];
}

type FeedName = Posture['provenance']['freshness'][number]['feed'];

/** The strip words of each feed: plain words, the technical term small (UX-DR15). */
const FEED_WORDS: Record<FeedName, { label: string; term: string; missing: string }> = {
	vulnerability_db: {
		label: home.vulnerabilityData,
		term: home.vulnerabilityTerm,
		missing: home.notHereYet
	},
	sbom_index: { label: home.packages, term: home.packagesTerm, missing: home.notReadYet },
	kev: { label: home.exploitedList, term: home.exploitedTerm, missing: home.notHereYet },
	epss: {
		label: home.exploitPrediction,
		term: home.exploitPredictionTerm,
		missing: home.notHereYet
	},
	cve_list: { label: home.cveRecords, term: home.cveRecordsTerm, missing: home.notHereYet },
	osv: {
		label: home.openSourceAdvisories,
		term: home.openSourceAdvisoriesTerm,
		missing: home.notHereYet
	},
	// NOTE: the posture never lists it (Story 4.9, O15); Software detail shows its own line.
	end_of_life: { label: home.endOfLifeData, term: home.endOfLifeTerm, missing: home.notHereYet },
	bundle: { label: home.offlineUpdate, term: home.offlineUpdateTerm, missing: home.notImportedYet }
};

/** A source is loaded when its freshness entry has an `as_of` (air-gapped or before a first fetch, none). */
export function enrichmentLoaded(posture: Posture): EnrichmentLoaded {
	const loaded = (name: FeedName) =>
		posture.provenance.freshness.some((feed) => feed.feed === name && Boolean(feed.as_of));
	return {
		kev: loaded('kev'),
		epss: loaded('epss'),
		cveList: loaded('cve_list'),
		osv: loaded('osv')
	};
}

/** Air-gapped only, the posture names the offline bundle (Story 4.6). */
export const hasBundle = (posture: Posture): boolean =>
	posture.provenance.freshness.some((feed) => feed.feed === 'bundle');

export function freshnessItems(posture: Posture): FreshnessItem[] {
	const feeds = posture.provenance.freshness.flatMap((feed) => {
		// A feed name newer than this build has no words: skip it rather than fail the strip.
		const words: (typeof FEED_WORDS)[FeedName] | undefined = FEED_WORDS[feed.feed];
		if (!words) return [];
		return [
			{
				label: words.label,
				term: words.term,
				age: feed.as_of ? age(feed.as_of, posture.as_of) : words.missing,
				stale: feed.stale
			}
		];
	});
	return [...feeds, ...clustersItem(posture)];
}
