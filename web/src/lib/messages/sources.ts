// The message catalogue, Settings → Sources part (UX-DR33): the feed status (Story 4.7), the OSV mode note (Story 4.13) and the offline feed bundle import (Story 4.6).

import type { components } from '$lib/api/schema';

/** The words of each bundle component name in an import answer. */
export const BUNDLE_COMPONENTS: Record<string, string> = {
	grype_db: 'Vulnerability data (Grype DB)',
	kev: 'Exploited list (KEV)',
	epss: 'Exploit prediction (EPSS)',
	cve_list: 'CVE records (CVE List)',
	osv: 'Open source advisories (OSV)',
	end_of_life: 'End-of-life data (endoflife.date)'
};

/** The words of each feed in the feed status, in the strip's order (Story 4.7). */
export const FEED_NAMES: Record<string, string> = {
	vulnerability_db: BUNDLE_COMPONENTS.grype_db,
	kev: BUNDLE_COMPONENTS.kev,
	epss: BUNDLE_COMPONENTS.epss,
	cve_list: BUNDLE_COMPONENTS.cve_list,
	osv: BUNDLE_COMPONENTS.osv,
	end_of_life: BUNDLE_COMPONENTS.end_of_life,
	bundle: 'Offline update (feed bundle)'
};

/** Settings → Sources. */
export const sources = {
	statusTitle: 'Feed status',
	statusSummary:
		'Each feed’s newest versions, and how its updates went since the control plane last started.',
	lastSuccess: (age: string): string => `Last success ${age}`,
	noSuccess: 'Last success: not since the start',
	lastFailure: (age: string, reason: string): string => `Last failure ${age}: ${reason}`,
	noFailure: 'Last failure: not since the start',
	versionsLabel: (feed: string): string => `${feed} versions`,
	noVersions: 'No version yet',
	/** "v6.1.10_2026-12-16T06:20:24Z · 16 Dec" */
	versionLine: (version: string, day: string): string => `${version} · ${day}`,
	/** DW-175: refused before the upload, so the browser never loses the answer. */
	tooLarge: 'This bundle is larger than 8 GiB, the most an import takes.',
	lostAnswer:
		'The upload stopped before Armoury answered. Another import may be running, or the answer was lost on the way; an import that started still finishes. Check the feed status in a few minutes.',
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

const OSV_FINDS =
	'Also finds vulnerabilities that Grype misses in npm, PyPI, Go, crates.io, Maven, NuGet, RubyGems and Packagist packages.';

/** What OSV adds in each OSV mode (Stories 4.13 and 4.14), shown under the OSV feed. */
export const OSV_MODE_NOTES: Record<components['schemas']['OsvMode'], string> = {
	ids: 'Asks OSV only about vulnerabilities that Grype found, so OSV adds no findings of its own.',
	fleet: OSV_FINDS,
	full: OSV_FINDS
};

/** One component line of an import answer: its words, version and outcome. */
export const componentLine = (name: string, version: string, outcome: string): string =>
	`${BUNDLE_COMPONENTS[name] ?? name}: ${version}, ${outcome}`;
