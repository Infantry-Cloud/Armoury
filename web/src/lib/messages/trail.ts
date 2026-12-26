// The message catalogue, audit trail part (UX-DR33, Story 5.5): what each recorded entry says in plain words, Reports → Audit trail and the trail of one item.
import type { components } from '$lib/api/schema';
import { home, number } from './home';

type Schemas = components['schemas'];
export type SubjectKind = Schemas['AuditSubjectKind'];

const plural = (count: number, one: string, many: string) =>
	`${number(count)} ${count === 1 ? one : many}`;

/** Every recorded entry type in plain words, in the order of the Type menu; another type shows as it is recorded. */
export const ENTRY_WORDS: Record<string, string> = {
	'artifact.discovered': 'Software found',
	'artifact.removed': 'Software no longer in its source',
	'artifact.check_requested': 'Check again requested',
	'artifact.signature_checked': 'Signature checked',
	'sbom.generated': 'Packages read',
	'scan.completed': 'Checked for findings',
	'scan.reevaluated': 'Findings changed with new vulnerability data',
	/** Story 4.13: OSV advisories added or removed findings that Grype does not find. */
	'scan.osv_evaluated': 'Findings changed with open source advisories',
	'reeval.fleet_evaluated': 'All software checked against new vulnerability data',
	'scan.osv_fleet_evaluated': 'All software checked against open source advisories',
	'triage.decision_recorded': 'Review decision recorded',
	'triage.vendor_vex_imported': 'Vendor statements imported',
	'feed.grype_db.activated': 'Vulnerability data updated',
	'enrichment.kev.activated': 'Exploited list updated',
	'enrichment.epss.activated': 'Exploit prediction updated',
	'enrichment.cve_list.activated': 'CVE records updated',
	'enrichment.osv.activated': 'Open source advisories updated',
	'enrichment.end_of_life.activated': 'End-of-life data updated',
	'feed.bundle.imported': 'Offline update imported',
	'connection.created': 'Connection added',
	'connection.updated': 'Connection changed',
	'connection.deleted': 'Connection removed',
	'cluster.enrollment_created': 'Cluster token created',
	'cluster.enrolled': 'Cluster agent enrolled',
	'cluster.certificate_renewed': 'Cluster agent certificate renewed',
	'cluster.revoked': 'Cluster revoked',
	'signature.policy.changed': 'Signature policy changed',
	'ledger.checkpoint_signed': 'Checkpoint signed',
	'ledger.restore_recorded': 'Database restore recorded',
	'signing.public_key_added': 'Signing key added'
};

/** What an entry is about, in the order of the Subject menu. */
export const KIND_WORDS: Record<SubjectKind, string> = {
	software: 'Software',
	finding: 'Findings',
	connection: 'Connections',
	cluster: 'Clusters',
	vulnerability_data: 'Vulnerability data',
	vendor_vex: 'Vendor statements',
	signature_policy: 'Signature policy',
	audit_trail: 'Audit trail and keys',
	other: 'Other'
};

/** The tools and feeds of an entry as their technical terms, in the order they show. */
export const VERSION_TERMS: Record<string, string> = {
	syft: 'Syft',
	grype: 'Grype',
	grype_db: home.vulnerabilityTerm,
	kev: home.exploitedTerm,
	epss: home.exploitPredictionTerm,
	cve_list: home.cveRecordsTerm,
	osv: home.openSourceAdvisoriesTerm,
	end_of_life: home.endOfLifeTerm,
	cosign: 'cosign'
};

/** Reports, and the trail of one item (Software → Audit trail, Findings → History). */
export const trail = {
	reportsSummary: 'The record of every check, data update and decision.',
	title: 'Audit trail',
	neverEdited: 'Entries are never edited or removed.',
	type: 'Type',
	allTypes: 'All types',
	subject: 'Subject',
	allSubjects: 'All subjects',
	from: 'From',
	to: 'To',
	noMatch: 'No entries match these filters.',
	showAll: 'Show all entries',
	noEntries: 'No entries yet.',
	seeInReports: 'See these entries in Reports',
	replaced: 'Replaced by a newer entry',
	replaces: 'Replaces an earlier entry',
	/** A decision for one piece of software: "Only payments-api 3.4.1" */
	only: (software: string): string => `Only ${software}`,
	/** "armoury · 5 min ago" */
	actorAt: (actor: string, at: string): string => `${actor} · ${at}`,

	who: 'Who',
	when: 'When',
	versions: 'Versions',
	decision: 'Decision',
	number: 'Number',
	entryId: 'Entry ID',
	recordedAs: 'Recorded as',
	replacedBy: 'Replaced by',
	replacesTerm: 'Replaces',
	/** The links between an entry and its corrections; `at` counts from 1 when more than one replaces it. */
	openNewer: (at: number, count: number): string =>
		count === 1 ? 'Open the newer entry' : `Open newer entry ${number(at)} of ${number(count)}`,
	openEarlier: 'Open the earlier entry',
	onlySubject: 'Show only this subject',
	recorded: 'What was recorded',
	copyRecorded: 'Copy what was recorded',
	keptOutside: 'The full content is kept outside the audit trail, under this fingerprint:',
	gone: 'This entry is not in the audit trail.',

	verification: 'Verification',
	verifying: 'Verifying the audit trail…',
	intact: (entries: number, age: string): string =>
		`Chain intact — ${plural(entries, 'entry', 'entries')}, verified ${age}`,
	broken: 'The audit trail does not verify',
	entry: (seq: number): string => `Entry ${number(seq)}`,
	entryIs: (seq: number, what: string): string => `Entry ${number(seq)}: ${what}`,
	missing: (seq: number): string => `Entry ${number(seq)} is not in the audit trail.`,
	openEntry: (seq: number): string => `Open entry ${number(seq)}`,
	brokenMeans: [
		'The entries before it verify. Do not rely on it, or on newer ones, until someone has explained the difference.',
		'Nothing is hidden: every entry stays readable.',
		'A database restore or a changed signing key can also cause this. The operator guide says how to record both.'
	],

	checkpoint: 'Latest signed checkpoint',
	noCheckpoint: 'No checkpoint yet.',
	noneVerifies: 'No checkpoint verifies.',
	made: 'Made',
	covers: 'Covers',
	coversUpTo: (seq: number): string => `Every entry up to entry ${number(seq)}`,
	uncovered: (count: number): string =>
		count === 0
			? 'No newer entry waits for a checkpoint.'
			: `${plural(count, 'newer entry is', 'newer entries are')} not covered by a checkpoint yet.`,
	offline: 'Auditors can check it themselves, without Armoury.',
	copyFrom: (folder: string): string =>
		`Copy the two files of this checkpoint from ${folder} in the object store, and the public signing key as signing.pub. Then run the command.`,
	signingKeys: 'See the recorded signing keys',
	command: 'Offline verification command',
	copyCommand: 'Copy the verification command'
} as const;

/** Findings → History. */
export const history = {
	tab: 'History',
	none: 'No decisions yet.'
} as const;
