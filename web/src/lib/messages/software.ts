// The message catalogue, Software part (UX-DR33): the list and its rows, the detail tabs and Overview, Check again, the registry error band and the pager.
import type { components } from '$lib/api/schema';
import { number, pieces } from './home';

type Schemas = components['schemas'];
type ArtifactState = Schemas['ArtifactState'];
type ArtifactStep = Schemas['ArtifactStep'];
type ArtifactType = Schemas['ArtifactType'];
type SignatureState = Schemas['ArtifactSignature']['state'];

const plural = (count: number, one: string, many: string) =>
	`${number(count)} ${count === 1 ? one : many}`;

/** The step text of a row while its pipeline runs: the two jobs, SBOM then scan (spec Decisions). */
export const STEP_WORDS: Record<ArtifactStep, string> = {
	reading_packages: 'Reading packages · step 1 of 2',
	checking_issues: 'Checking for findings · step 2 of 2',
	waiting: 'Waiting its turn'
};

/** The right column of a row that has no issue count. */
export const STATE_WORDS: Record<Exclude<ArtifactState, 'checked'>, string> = {
	waiting: 'Not checked yet',
	failed: 'Couldn’t check',
	unsupported: 'Can’t check this type',
	no_database: 'Waiting for vulnerability data'
};

export const TYPE_WORDS: Record<ArtifactType, string> = {
	image: 'Image',
	package: 'Package',
	oci_artifact: 'OCI content',
	filesystem: 'Filesystem'
};

/** The Signed row (O7): only a verified signature reads "Yes"; plain words, never a severity. */
export const SIGNATURE_WORDS: Record<SignatureState, string> = {
	verified: 'Yes',
	not_signed: 'No signature found',
	untrusted: 'Signed, but not by a trusted signer',
	failed: 'Could not check the signature',
	not_checked: 'Not checked for this type of software',
	no_policy: 'Not checked: no trusted signers are set',
	pending: 'Not checked yet'
};

/** The technical details under the Signed row. */
export const signatureDetails = {
	summary: 'Technical details',
	signer: (signer: string): string => `Signer: ${signer}`,
	checked: (age: string): string => `Checked ${age}`,
	policy: (version: number): string => `Signature policy version ${number(version)}`,
	cosign: (version: string): string => `cosign ${version}`,
	reason: (reason: string): string => `Reason: ${reason}`
} as const;

/** The audit trail's entry types in plain words (`lib/software` maps the recorded types). */
export const entries = {
	sbomGenerated: 'Packages read',
	scanCompleted: 'Checked for findings',
	scanReevaluated: 'Findings changed with new vulnerability data',
	/** Story 4.13: OSV advisories added or removed issues that Grype does not find. */
	osvEvaluated: 'Findings changed with open source advisories',
	checkRequested: 'Check again requested',
	signatureChecked: 'Signature checked'
} as const;

/** Software copy (EXPERIENCE Software; Story 2.11 and 3.5 Decisions). */
export const software = {
	summary: (count: number): string =>
		count === 0 ? 'No software found yet.' : `${pieces(count)}.`,
	summaryDeployed: (count: number, deployed: number, notDeployed: number): string =>
		`${pieces(count)}. ${number(deployed)} deployed, ${number(notDeployed)} not deployed.`,
	deployedGroup: 'Deployed',
	notDeployedGroup: 'Not deployed',
	notSeenRunning: 'Not seen running in any connected cluster.',
	notDeployed: 'Not deployed',
	neverDeployed: 'Never deployed',
	lastDeployed: (age: string): string => `Last deployed ${age}`,
	clusters: (count: number): string => plural(count, 'cluster', 'clusters'),
	runsWhere: (where: string, copies: number): string =>
		`${where} · ${plural(copies, 'copy', 'copies')}`,
	locationPath: (cluster: string, namespace: string, workload: string): string =>
		`${cluster}/${namespace}/${workload}`,
	locationCopies: (copies: number): string => `· ${plural(copies, 'copy', 'copies')}`,
	locationAsOf: (time: string): string => `· as of ${time}`,
	addSoftware: 'Add software',
	issues: (count: number): string =>
		count === 0 ? 'No findings' : plural(count, 'finding', 'findings'),
	noPackages: 'No packages found',
	asOf: (time: string, host: string): string => `As of ${time} · ${host}`,
	tabs: 'Software details',
	overview: 'Overview',
	issuesTab: 'Findings',
	packagesTab: 'Packages',
	auditTrail: 'Audit trail',
	info: 'Info',
	name: 'Name',
	fingerprint: 'Fingerprint',
	runsIn: 'Runs in',
	copies: 'Copies',
	built: 'Built',
	lastChecked: 'Last checked',
	dataQuality: 'Data quality',
	signed: 'Signed',
	type: 'Type',
	source: 'Source',
	unknown: 'Unknown',
	notMeasuredYet: 'Not measured yet',
	notCheckedYet: 'Not checked yet',
	never: 'Not yet',
	registry: 'Registry',
	packageFeed: 'Package feed',
	howWeKnow: (syft: string, db: string, checked?: string): string =>
		`How we know: Syft ${syft} · Grype DB ${db}${checked ? ` · checked ${checked}` : ''}`,
	checkAgain: 'Check again',
	copy: 'Copy',
	copied: 'Copied',
	copyFingerprint: 'Copy the fingerprint',
	packagesCount: (count: number): string => `${plural(count, 'package', 'packages')} · SBOM`,
	direct: 'Direct',
	indirect: 'Indirect',
	whereItRuns: 'Where it runs',
	noAgent: 'No cluster agent connected — where it runs is unknown',
	issuesCell: 'Findings',
	open: (count: number): string => `${number(count)} open`,
	failedSbom: 'We couldn’t read its packages.',
	failedScan: 'We couldn’t check its packages for findings.',
	retrying: (attempt: number, when: string): string =>
		`Tried ${plural(attempt, 'time', 'times')}; trying again ${when}.`,
	retryingSoon: 'Trying again soon.',
	retryNow: 'now',
	retryIn: (span: string): string => `in ${span}`,
	zeroPackages:
		'We found no packages in it, so we can’t match any findings. Its findings are unknown, not absent.',
	waitingSentence: 'It is waiting its turn. Its findings are unknown, not absent.',
	unsupportedSentence:
		'Armoury can’t check this type of software yet. Its findings are unknown, not absent.',
	noDatabaseSentence:
		'It waits for vulnerability data, which is not here yet. Its findings are unknown, not absent.',
	trendTitle: 'Findings trend',
	trend: (name: string, from: number, to: number): string =>
		`Findings in ${name} · Last 30 days · from ${number(from)} to ${number(to)}`,
	latestTrail: 'Latest in the audit trail',
	neverEdited: 'Entries are never edited or removed',
	noEntries: 'No entries yet.',
	noIssuesListed: 'No findings found in it.',
	noPackagesListed: 'No packages in its SBOM.',
	trailLine: (actor: string, at: string): string => `${actor} · ${at}`,
	cantReach: (host: string): string => `We can’t reach ${host}`,
	lastReached: (at: string): string => `Last reached ${at}.`,
	neverReached: (added: string): string => `Not reached since it was added ${added}.`,
	affects: (count: number): string =>
		`The ${count === 1 ? '1 piece of software' : `${number(count)} pieces of software`} from it show what we knew then and won’t update until it’s back. Nothing has been removed.`,
	likelyCause: 'Likely cause:',
	openSettings: 'Open connection settings',
	checkAgainFor: (name: string): string => `Check again: ${name}`
} as const;

/** End-of-life words (Story 4.9, O14): plain words, no severity; the source small after a row. */
export const endOfLife = {
	none: 'No package is past its end of life.',
	past: (count: number): string =>
		count === 1
			? '1 package is past its end of life.'
			: `${number(count)} packages are past their end of life.`,
	noneWithData: 'No package with end-of-life data is past its end of life.',
	noData: (count: number): string =>
		`${number(count)} ${count === 1 ? 'has' : 'have'} no end-of-life data.`,
	notLoaded: 'End-of-life data has not loaded yet.',
	pastSince: (day: string): string => `Past its end of life since ${day}`,
	pastUndated: 'Past its end of life',
	until: (day: string): string => `End of life ${day}`,
	noDate: 'No end-of-life date announced',
	noDataRow: 'No end-of-life data',
	source: 'endoflife.date'
} as const;

/** The shared list pager (DESIGN.md pager). */
export const pager = {
	label: 'Pages',
	position: (from: number, to: number, total: number, page: number, pages: number): string =>
		`${number(from)}–${number(to)} of ${number(total)} · page ${number(page)} of ${number(pages)}`,
	previous: 'Previous',
	next: 'Next'
} as const;
