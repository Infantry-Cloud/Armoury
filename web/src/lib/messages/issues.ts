// The message catalogue, issues part (UX-DR33): Needs attention, Open findings, the issue Overview, the trend and All clear.
import type { components } from '$lib/api/schema';
import { number, pieces } from './home';

type Schemas = components['schemas'];
type FindingKind = Schemas['FindingKind'];
export type SeverityGroup = Schemas['SeverityGroup'];
type SentenceSource = Schemas['IssueSentence']['source'];
type FindingSource = Schemas['FindingSource'];
type OrderSource = Schemas['OrderInputSource'];

const plural = (count: number, one: string, many: string) =>
	`${number(count)} ${count === 1 ? one : many}`;

/** The group words, in the order Home lists them (EXPERIENCE Severity groups). */
export const GROUP_WORDS: Record<SeverityGroup, string> = {
	licence: 'Licences',
	critical: 'Critical',
	high: 'High',
	medium: 'Medium',
	low: 'Low',
	negligible: 'Negligible',
	unrated: 'Not rated yet'
};

/** Where an issue's sentence came from, in plain words (architecture Q2 precedence). */
export const SOURCE_WORDS: Record<SentenceSource, string> = {
	cve_list: 'CVE record',
	grype_db: 'Vulnerability data',
	osv: 'Open source advisory'
};

/** Where an issue's sentence came from, as its source term. */
export const SOURCE_TERMS: Record<SentenceSource, string> = {
	cve_list: 'CVE List',
	grype_db: 'Grype DB',
	osv: 'OSV'
};

/** What found an issue (Story 4.13): "Open source advisory · OSV". */
export const foundByWords = (source: FindingSource): string =>
	`${SOURCE_WORDS[source]} · ${SOURCE_TERMS[source]}`;

/** Where an input of the order came from, as its source term (Story 5.1). */
const ORDER_TERMS: Record<OrderSource, string> = {
	grype_db: SOURCE_TERMS.grype_db,
	osv: SOURCE_TERMS.osv,
	kev: 'KEV',
	epss: 'EPSS'
};

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** "6 Dec", in UTC so that every reader sees the same day. */
export const dayWords = (at: string): string => {
	const date = new Date(at);
	return `${date.getUTCDate()} ${MONTHS[date.getUTCMonth()]}`;
};

/** "12 Nov 2026", for a date that can be long ago. */
export const dateWords = (at: string): string => `${dayWords(at)} ${new Date(at).getUTCFullYear()}`;

export const issues = {
	needsAttention: 'Needs attention',
	openIssues: 'Open findings',
	exploited: 'Actively exploited',
	exploitedCount: (count: number): string => `${number(count)} actively exploited`,
	places: (count: number): string => plural(count, 'place', 'places'),
	moreNeedAttention: (count: number): string =>
		`${plural(count, 'more needs', 'more need')} attention`,
	notReviewed: (count: number): string => `${number(count)} not reviewed yet`,
	reviewed: (count: number): string => `${number(count)} reviewed`,
	seeAll: 'See all',
	summary: (attention: number, notReviewed: number): string =>
		`${plural(attention, 'needs', 'need')} attention today. ${number(notReviewed)} not reviewed yet.`,
	nothingNeedsYou: 'Nothing needs you today.',
	/** Story 4.7: with any stale feed, the claim is scoped to the data we have. */
	nothingNeedsYouInData: 'Nothing needs you in the data we have.',
	scope: (checked: number, waiting: number): string =>
		waiting === 0
			? `That covers the ${pieces(checked)} we’ve checked.`
			: `That covers the ${pieces(checked)} we’ve checked; ${plural(waiting, 'is still waiting its turn', 'are still waiting their turn')}.`,
	statNeedAttention: 'Need attention',
	statOpen: 'Open',
	statChecked: 'Checked',
	seeOpenIssues: 'See open findings',
	tabs: 'Finding details',
	overview: 'Overview',
	vulnerability: 'Vulnerability',
	foundIn: 'Found in',
	theFix: 'The fix',
	reviewStatus: 'Review status',
	severity: 'Severity',
	retrieved: (at: string): string => `retrieved ${dayWords(at)}`,
	fixed: (versions: string[]): string => `Fixed in ${versions.join(' or ')}`,
	noFixYet: 'No fix yet',
	willNotBeFixed: 'Will not be fixed',
	fixNotKnown: 'Not known',
	trendLabel: (from: number, to: number, days: number): string =>
		`Open findings went from ${number(from)} to ${number(to)} over ${plural(days, 'day', 'days')}`,
	fewer: (count: number): string => `${number(count)} fewer`,
	more: (count: number): string => `${number(count)} more`,
	noChange: 'No change',
	badge: (label: string, count: number): string =>
		`${label}, ${plural(count, 'needs', 'need')} attention`,
	kevTag: 'KEV',
	/** An issue row that OSV found, not Grype (Story 4.13). */
	foundBy: (source: FindingSource): string => `Found by ${foundByWords(source)}`
} as const;

/** The Findings list (EXPERIENCE Findings): its filters, scope line, group rows, empty sentences and keys. */
export const issueList = {
	type: 'Type',
	types: { all: 'All', vulnerability: 'Vulnerabilities', licence: 'Licences' },
	allStatuses: 'All statuses',
	option: (label: string, count: number | undefined): string =>
		count === undefined ? label : `${label} ${number(count)}`,
	find: 'Find a package or vulnerability',
	order: 'Actively exploited sorts first in each group',
	count: (count: number): string => plural(count, 'finding', 'findings'),
	quoted: (text: string): string => `“${text}”`,
	moreIn: (count: number, group: SeverityGroup): string =>
		`${number(count)} more ${GROUP_WORDS[group]}`,
	showAllIn: (count: number, group: SeverityGroup): string =>
		`Show all ${number(count)} ${GROUP_WORDS[group]}`,
	showAllGroups: 'Show all groups',
	showAllStatuses: 'Show all statuses',
	showAllTypes: 'Show all types',
	clearSearch: 'Clear search',
	/** What an empty list looked for: "findings", "vulnerabilities in High". */
	what: (kind: FindingKind | undefined, group: SeverityGroup | undefined): string => {
		const noun = kind === 'vulnerability' ? 'vulnerabilities' : 'findings';
		return group ? `${noun} in ${GROUP_WORDS[group]}` : noun;
	},
	noneWaiting: (what: string): string => `No ${what} are waiting for review.`,
	noneNeedAttention: (what: string): string => `No ${what} need attention.`,
	noneWithStatus: (what: string, status: string): string => `No ${what} have the status ${status}.`,
	none: (what: string): string => `No ${what}.`,
	noMatch: (text: string): string => `No findings match “${text}” with these filters.`,
	licencesNotChecked: 'Armoury does not check licences yet.',
	review: 'Review',
	/** The place in the list as filtered: "26 of 312". */
	position: (at: number, total: number): string => `${number(at)} of ${number(total)}`,
	nextIssue: 'Next finding',
	previousIssue: 'Previous finding',
	search: 'Search the findings'
} as const;

/** The technical-details block (UX-DR9, FR12): terms stay technical; EPSS is a raw value only. */
export const technical = {
	heading: 'Technical details',
	vulnerability: 'Vulnerability',
	aliases: 'Aliases',
	foundBy: 'Found by',
	severity: 'Severity',
	order: 'Order',
	orderNotRead: 'could not be read',
	kev: 'KEV',
	cvss: 'CVSS',
	epss: 'EPSS',
	cveRecord: 'CVE record',
	osv: 'OSV',
	kevListed: (added: string): string => `listed, added ${added}`,
	notListed: 'not listed',
	noKevYet: 'no KEV data yet',
	noEpssYet: 'no EPSS data yet',
	notRecordedYet: 'not recorded yet',
	noneInRecord: 'none in the record',
	noScore: 'no score',
	noCveRecord: 'no CVE record',
	noCveListYet: 'no CVE List data yet',
	/** The term of an OSV severity entry; a `database_specific` one is the record's own word (Story 4.14). */
	osvSeverity: (type: string): string => `OSV ${type === 'database_specific' ? 'severity' : type}`,
	noOsvRecord: 'no OSV advisory',
	noOsvYet: 'no OSV data yet',
	noCnaScore: 'no CVSS from the CNA',
	assignedBy: (assigner: string): string => `assigned by ${assigner}`,
	/** "KEV 2026.12.10 · retrieved 11 Dec" */
	source: (term: string, version: string, retrievedAt: string): string =>
		`${term} ${version} · retrieved ${dayWords(retrievedAt)}`,
	/** "Grype DB · retrieved 6 Dec" */
	grypeSource: (retrievedAt: string): string => `Grype DB · retrieved ${dayWords(retrievedAt)}`,
	/** "CVE List · retrieved 12 Dec" */
	cveListSource: (retrievedAt: string): string => `CVE List · retrieved ${dayWords(retrievedAt)}`,
	/** "OSV · retrieved 12 Dec" */
	osvSource: (retrievedAt: string): string => `OSV · retrieved ${dayWords(retrievedAt)}`,
	/** "Grype DB · retrieved 6 Dec"; the source alone when it has no data. */
	orderSource: (source: OrderSource, retrievedAt: string | undefined): string =>
		retrievedAt
			? `${ORDER_TERMS[source]} · retrieved ${dayWords(retrievedAt)}`
			: ORDER_TERMS[source],
	scoredBy: (source: string): string => `scored by ${source}`
} as const;
