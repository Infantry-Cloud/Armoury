// The message catalogue, Home part (UX-DR33): the summary line, Checking band, coverage-gap rows, freshness strip and the uniformity claim.

/** A count as read: "3,176". */
export const number = (count: number): string => count.toLocaleString('en-GB');

/** "1 piece of software", "3,176 pieces of software". */
export const pieces = (count: number): string =>
	count === 1 ? '1 piece of software' : `${number(count)} pieces of software`;

/** A short duration in words: "41 min", "2 h", "3 days". */
export function shortDuration(seconds: number): string {
	if (seconds < 3_600) return `${Math.max(1, Math.floor(seconds / 60))} min`;
	if (seconds < 48 * 3_600) return `${Math.floor(seconds / 3_600)} h`;
	return `${Math.floor(seconds / 86_400)} days`;
}

/** An age in words: "just now", "41 min ago". */
export const ageWords = (seconds: number): string =>
	seconds < 60 ? 'just now' : `${shortDuration(seconds)} ago`;

/** The pipeline estimate in words: "about 2 h left"; rounded before the unit is picked. */
export function estimateWords(seconds: number): string {
	if (seconds < 60) return 'less than a minute left';
	const minutes = Math.round(seconds / 60);
	if (minutes < 60) return `about ${minutes} min left`;
	const hours = Math.round(seconds / 3_600);
	if (hours < 48) return `about ${hours} h left`;
	return `about ${Math.round(seconds / 86_400)} days left`;
}

/** Where most of a gap is: all of it in one place, or the biggest share. */
export const whereWords = (inSource: number, total: number, host: string): string =>
	inSource === total ? `all in ${host}` : `including ${number(inSource)} in ${host}`;

const plural = (count: number, one: string, many: string) =>
	`${number(count)} ${count === 1 ? one : many}`;

/** Home copy (EXPERIENCE Home; the gap and summary wording awaits UX confirmation, spec Decisions). */
export const home = {
	noSoftware: 'No software found yet.',
	allChecked: (count: number): string =>
		count === 1 ? '1 piece of software checked.' : `All ${pieces(count)} checked.`,
	someChecked: (checked: number, total: number): string =>
		`${number(checked)} of ${pieces(total)} checked.`,
	lastChecked: (age: string): string => `Last checked ${age}`,
	checking: (waiting: number): string =>
		waiting === 1
			? 'Checking 1 more piece of software…'
			: `Checking ${number(waiting)} more pieces of software…`,
	/** Story 4.2: everything is checked, and new vulnerability data is being applied. */
	rechecking: (count: number): string =>
		count === 0
			? 'Finishing the check against new vulnerability data…'
			: `Checking ${pieces(count)} again against new vulnerability data…`,
	progress: (checked: number, total: number, percent: number): string =>
		`${number(checked)} of ${number(total)} checked (${percent}%)`,
	keepWorking: 'You can keep working: numbers update as each one finishes.',
	checkingProgress: 'Checking progress',
	acrossAll: 'Across all software',
	checked: 'Checked',
	checkedPercent: (percent: number): string => `${percent}% checked`,
	waitingTurn: (count: number): string =>
		count === 1 ? '1 is waiting its turn' : `${number(count)} are waiting their turn`,
	notCheckedYet: 'Not checked yet',
	unknownNotAbsent: 'Their findings are unknown, not absent.',
	gapWaiting: (count: number, where: string): string =>
		`${plural(count, 'is waiting its turn', 'are waiting their turn')}, ${where}.`,
	gapFailed: (count: number, where: string): string =>
		`${plural(count, 'could not be read', 'could not be read')}, ${where}.`,
	gapUnsupported: (count: number, where: string): string =>
		`${plural(count, 'is of a type we can’t check yet', 'are of a type we can’t check yet')}, ${where}.`,
	gapNoDatabase: (count: number, where: string): string =>
		`${plural(count, 'waits', 'wait')} for vulnerability data, which is not here yet, ${where}.`,
	gapUnreachable: (host: string, lastTried: string | undefined, count: number): string =>
		count === 0
			? `Armoury cannot read from ${host} yet, so what it holds is not known.`
			: `Armoury cannot read from ${host}${lastTried ? ` (last tried ${lastTried})` : ''}.`,
	/** DW-108: the unreachable gap row's heading and ending (Story 2.11 Decisions). */
	cantBeUpdated: 'Can’t be updated right now',
	knewWhenReached: (host: string): string =>
		`They show what we knew when we last reached ${host}. Anything added since then is unknown, not absent.`,
	/** Story 3.6: a cluster that is not reporting, and running fingerprints that match no source. */
	gapNotReporting: (cluster: string, quiet: string, copies: number): string =>
		`${cluster} has not reported for ${quiet}. Its ${plural(copies, 'running copy shows', 'running copies show')} what we knew then. Anything started or stopped since then is unknown, not absent.`,
	gapNotReportedYet: (cluster: string): string => `${cluster}’s agent has not reported yet.`,
	runningNotMatched: 'Running, not matched',
	/** Story 4.7: a feed that was never loaded is a gap row, not an empty column. */
	notHereYetHeading: 'Not here yet',
	gapFeedMissing: {
		vulnerability_db:
			'Vulnerability data (Grype DB) is not here yet, so no software can be checked against it.',
		kev: 'The exploited list (KEV) is not here yet, so no finding can be marked Actively exploited.',
		epss: 'The exploit prediction (EPSS) is not here yet, so no finding shows an EPSS score.',
		cve_list:
			'The CVE records (CVE List) are not here yet, so no finding shows its CNA description or CVSS score.',
		osv: 'The open source advisories (OSV) are not here yet, so no finding shows its OSV advisory.',
		end_of_life:
			'End-of-life data (endoflife.date) is not here yet, so no package shows its end of life.',
		bundle:
			'No offline update (feed bundle) has been imported yet, so there is no vulnerability data to check software against.'
	},
	gapFeedMissingAny: 'A feed is not here yet, so some finding details are missing.',
	gapUnmatched: (count: number): string =>
		`${plural(count, 'running fingerprint', 'running fingerprints')} we can’t match to any connected source.`,
	seeInSoftware: 'See them in Software',
	openConnections: 'Open connection settings',
	openSources: 'Open Sources',
	sources: 'Sources',
	vulnerabilityData: 'Vulnerability data',
	vulnerabilityTerm: 'Grype DB',
	packages: 'Packages',
	packagesTerm: 'SBOM index',
	exploitedList: 'Exploited list',
	exploitedTerm: 'KEV',
	exploitPrediction: 'Exploit prediction',
	exploitPredictionTerm: 'EPSS',
	cveRecords: 'CVE records',
	cveRecordsTerm: 'CVE List',
	openSourceAdvisories: 'Open source advisories',
	openSourceAdvisoriesTerm: 'OSV',
	endOfLifeData: 'End-of-life data',
	endOfLifeTerm: 'endoflife.date',
	notHereYet: 'not here yet',
	notReadYet: 'not read yet',
	offlineUpdate: 'Offline update',
	offlineUpdateTerm: 'feed bundle',
	notImportedYet: 'not imported yet',
	importBundle: 'Import bundle',
	/** "2 clusters reporting", or "1 of 2 clusters reporting" while any is not. */
	clustersReporting: (reporting: number, total: number): string =>
		reporting === total
			? `${plural(total, 'cluster', 'clusters')} reporting`
			: `${number(reporting)} of ${plural(total, 'cluster', 'clusters')} reporting`,
	agentsTerm: 'agents',
	stale: 'out of date',
	claimSame: (count: number, syft: string, grype: string): string =>
		`All ${pieces(count)} checked the same way — Syft ${syft} · Grype ${grype}`,
	claimMixed: (count: number, syft: string[], grype: string[]): string =>
		`${pieces(count)} checked with Syft ${syft.join(', ')} · Grype ${grype.join(', ')}`
} as const;
