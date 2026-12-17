// The message catalogue, Settings → Sources part (UX-DR33): the offline feed bundle import (Story 4.6).

/** The words of each bundle component name in an import answer. */
export const BUNDLE_COMPONENTS: Record<string, string> = {
	grype_db: 'Vulnerability data (Grype DB)',
	kev: 'Exploited list (KEV)',
	epss: 'Exploit prediction (EPSS)',
	cve_list: 'CVE records (CVE List)',
	osv: 'Open source advisories (OSV)'
};

/** Settings → Sources. */
export const sources = {
	bundleTitle: 'Offline feed bundle',
	bundleSummary:
		'Import a signed bundle that armoury bundle create made. Armoury checks its signature and every file, then activates the newer feeds together.',
	readOnly: 'An admin imports offline feed bundles.',
	file: 'Bundle file',
	import: 'Import',
	importing: 'Importing…',
	imported: 'The bundle is imported.',
	activated: 'activated',
	unchanged: 'unchanged'
} as const;

/** One component line of an import answer: its words, version and outcome. */
export const componentLine = (name: string, version: string, outcome: string): string =>
	`${BUNDLE_COMPONENTS[name] ?? name}: ${version}, ${outcome}`;
