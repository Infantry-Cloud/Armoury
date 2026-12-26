// The message catalogue, review part (UX-DR16, UX-DR33, UX-DR41): the Review tab's facts, what vendors say, the two questions, the reason, the actions and what a failed save says.
import type { components } from '$lib/api/schema';
import { number, pieces } from './home';
import { dateWords, dayWords } from './issues';

type Schemas = components['schemas'];

const placesKeep = (count: number): string =>
	count === 1 ? '1 place keeps its own status.' : `${number(count)} places keep their own status.`;

/** Where a decision applies (EXPERIENCE Findings → Review scope, Story 5.8). */
export const reviewScope = {
	legend: 'Where does this decision apply?',
	all: 'All places',
	/** "All 14 places" */
	allPlaces: (places: number): string =>
		places === 1 ? reviewScope.all : `All ${number(places)} places`,
	one: 'Only this software',
	software: 'Software',
	choose: 'Choose the software',
	loading: 'Loading…',
	missing: 'Choose the software.',
	/** "payments-api 3.4.1 · 1a2b3c4d5e6f", where two places have one name. */
	withFingerprint: (name: string, fingerprint: string): string => `${name} · ${fingerprint}`,
	/** "Changes 12 places now, and covers software found later. 2 places keep their own status." */
	changesAll: (places: number, own: number): string => {
		const now = places - own;
		const changes = now === 0 ? 'no place' : now === 1 ? '1 place' : `${number(now)} places`;
		const found = `Changes ${changes} now, and covers software found later.`;
		return own === 0 ? found : `${found} ${placesKeep(own)}`;
	},
	/** "Changes 1 place now, this version only. The other 13 places keep their status." */
	changesOne: (places: number): string => {
		const change = 'Changes 1 place now, this version only.';
		if (places < 2) return change;
		return places === 2
			? `${change} The other place keeps its status.`
			: `${change} The other ${number(places - 1)} places keep their status.`;
	},
	/** "All places — Priya, 3 Nov 2026" */
	allNow: (author: string, at: string): string =>
		`${reviewScope.all} — ${author}, ${dateWords(at)}`,
	/** "Only this software — Priya, 3 Nov 2026. It differs from the status for all places." */
	oneNow: (author: string, at: string, differs: boolean): string =>
		`${reviewScope.one} — ${author}, ${dateWords(at)}. ${differs ? 'It differs from the status for all places.' : 'It is the same as for all places.'}`,
	noneNow: 'No decision yet.',
	/** After the first five places with their own decision: "7 more places have their own status." */
	more: (count: number): string =>
		count === 1
			? '1 more place has its own status.'
			: `${number(count)} more places have their own status.`
} as const;

/** The two questions, copy as approved (EXPERIENCE Review flow). */
export const review = {
	impact: 'Does this vulnerability impact us?',
	no: 'No, not impacted',
	noHint: 'Our software doesn’t use the vulnerable code.',
	yes: 'Yes',
	plan: 'What will we do?',
	fix: 'Fix it',
	/** In place of "Update log4j-core to 2.17.2." where no update is known. */
	fixLater: 'There is no update yet. Plan it for when there is one.',
	fixNever: 'This package will not get an update. Replace or remove it.',
	fixUnknown: 'We don’t know of an update. Look for one, or replace the package.',
	reduce: 'Reduce the risk',
	reduceHint:
		'Lower the risk without updating the package, for example with a config change or a firewall rule.',
	accept: 'Accept the risk',
	acceptHint: 'Leave it as it is, for a reason we record.',
	why: 'Why?',
	whyNote: '(shown in the audit report)',
	whyMissing: 'Say why: this answer needs a reason.',
	saving: 'Saving…',
	decideLater: 'Decide later',
	saved: 'Saved with your name in the audit trail.',
	open: 'Review',
	/** Home's lime action (UX-DR22): "Review all 3". */
	all: (count: number): string => `Review all ${number(count)}`
} as const;

/** The facts of the Review tab (EXPERIENCE Findings → Review tab facts). */
export const reviewFacts = {
	exposure: 'Exposure',
	places: pieces,
	seeMap: 'See the map',
	whatToDo: 'What to do',
	/** "Update log4j-core to 2.17.2" */
	update: (name: string, versions: string[]): string =>
		`Update ${name} to ${versions.join(' or ')}`,
	/** "Priya · 24 Dec" */
	decided: (author: string, at: string): string => `${author} · ${dayWords(at)}`,
	/** "Checked 38 min ago" */
	checked: (age: string): string => `Checked ${age}`
} as const;

/** What a vendor says about a finding (Story 5.7); never the words of a review status chip. */
export const VENDOR_STATUS_WORDS: Record<Schemas['VendorStatus'], string> = {
	not_affected: 'Not impacted',
	affected: 'Impacted',
	fixed: 'Fixed',
	under_investigation: 'Under investigation'
};

/** How a vendor's product was matched, after "matched by". */
export const MATCH_RULE_WORDS: Record<Schemas['VexMatchRule'], string> = {
	image_digest: 'image digest',
	purl_with_version: 'package and version (purl)',
	purl_without_version: 'package, any version (purl)'
};

/** The coded reasons of OpenVEX, then of CycloneDX, in plain words. */
export const JUSTIFICATION_WORDS: Record<string, string> = {
	component_not_present: 'The product does not have the component.',
	vulnerable_code_not_present: 'The product does not have the vulnerable code.',
	vulnerable_code_not_in_execute_path: 'The product never runs the vulnerable code.',
	vulnerable_code_cannot_be_controlled_by_adversary:
		'An attacker cannot control the vulnerable code.',
	inline_mitigations_already_exist: 'The product has a protection that nobody can turn off.',
	code_not_present: 'The product does not have the vulnerable code.',
	code_not_reachable: 'The product never runs the vulnerable code.',
	requires_configuration: 'An attack needs a setting that has to be changed first.',
	requires_dependency: 'An attack needs a dependency that is not there.',
	requires_environment: 'An attack needs an environment that is not there.',
	protected_by_compiler: 'A compiler setting protects against it.',
	protected_at_runtime: 'Attacks are stopped while the software runs.',
	protected_at_perimeter: 'Attacks are stopped before they reach the software.',
	protected_by_mitigating_control: 'Other measures make an attack less likely or less harmful.'
};

/** EXPERIENCE Findings → What vendors say (VEX). */
export const vendorClaims = {
	title: 'What vendors say (VEX)',
	/** "Not impacted — per Acme Security VEX, 12 Nov 2026"; "imported 25 Dec 2026" where the vendor gives no time. */
	claim: (
		status: Schemas['VendorStatus'],
		vendor: string,
		{ at, dated }: { at: string; dated: boolean }
	): string =>
		`${VENDOR_STATUS_WORDS[status]} — per ${vendor} VEX, ${dated ? '' : 'imported '}${dateWords(at)}`,
	/** "For 3 of 14 places", "For all 14 places" */
	places: (covered: number, all: number): string => {
		if (covered < all) return `For ${number(covered)} of ${number(all)} places`;
		return all === 1 ? 'For the only place' : `For all ${number(all)} places`;
	},
	/** "https://acme.example/vex/7, version 2" */
	document: (id: string | undefined, version: number): string =>
		id ? `${id}, version ${version}` : `A document without an ID, version ${version}`,
	matched: (rule: Schemas['VexMatchRule']): string => `Matched by ${MATCH_RULE_WORDS[rule]}`,
	named: (id: string): string => `The vendor names it ${id}`,
	/** "Imported by priya, 25 Dec 2026" */
	importedBy: (name: string, at: string): string => `Imported by ${name}, ${dateWords(at)}`,
	displayOnly: 'A vendor’s statement never sets the review status. Only a person’s decision does.'
} as const;

/** A save that did not happen (UX-DR41). */
export const notSaved = {
	because: (reason: string): string => `Your decision wasn’t saved: ${reason}`,
	database: 'Armoury can’t reach its database.',
	noAnswer: 'the server did not answer.',
	serverFailed: 'something went wrong on the server.',
	sessionEnded: 'your session has ended. Sign in again.',
	gone: 'this finding is no longer open.',
	/** Someone decided first (DW-208): "Changed by Marta 5 min ago. Review again." */
	changed: (author: string, age: string): string => `Changed by ${author} ${age}. Review again.`,
	/** The decision that the reader saw no longer applies, and no other one does. */
	noLongerDecided: 'The last decision no longer applies to this finding. Review again.'
} as const;

/** The review decisions as a file (EXPERIENCE Findings → Review decisions (VEX), Story 5.6). */
export const vexExport = {
	title: 'Review decisions (VEX)',
	summary: (count: number): string =>
		`${count === 1 ? 'The decision on 1 finding' : `The decisions on ${number(count)} findings`}, for scanners and auditors. A finding is in the file only for the software where it is reviewed.`,
	none: 'No finding is reviewed yet, so there is no file to download.',
	format: 'Format',
	formats: { openvex: 'OpenVEX', cyclonedx: 'CycloneDX' },
	download: 'Download',
	downloading: 'Downloading…',
	/** The palette action: "Download review decisions (VEX) as OpenVEX", with ": payments-api 3.4.1" for one piece of software. */
	action: (format: string, software: string | undefined): string =>
		`Download review decisions (VEX) as ${format}${software ? `: ${software}` : ''}`,
	failed: (reason: string): string => `The file wasn’t downloaded: ${reason}`,
	softwareGone: 'this software is no longer present.'
} as const;
