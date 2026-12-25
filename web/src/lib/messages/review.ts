// The message catalogue, review part (UX-DR16, UX-DR33, UX-DR41): the Review tab's facts, the two questions, the reason, the actions and what a failed save says.
import { number, pieces } from './home';
import { dayWords } from './issues';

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
		`${count === 1 ? 'The decision on 1 reviewed finding' : `The decisions on ${number(count)} reviewed findings`}, for scanners and auditors. Findings that are not reviewed yet are not in the file.`,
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
