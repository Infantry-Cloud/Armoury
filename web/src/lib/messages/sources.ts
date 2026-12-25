// The message catalogue, Settings → Sources part (UX-DR33): the feed status (Story 4.7), the OSV mode note (Story 4.13), the offline feed bundle import (Story 4.6) and the vendor statements (Story 5.7).

import type { components } from '$lib/api/schema';
import { number, pieces } from './home';
import { dateWords } from './issues';
import { MATCH_RULE_WORDS, vendorClaims, vexExport } from './review';

type Schemas = components['schemas'];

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
export const OSV_MODE_NOTES: Record<Schemas['OsvMode'], string> = {
	ids: 'Asks OSV only about vulnerabilities that Grype found, so OSV adds no findings of its own.',
	fleet: OSV_FINDS,
	full: OSV_FINDS
};

/** One component line of an import answer: its words, version and outcome. */
export const componentLine = (name: string, version: string, outcome: string): string =>
	`${BUNDLE_COMPONENTS[name] ?? name}: ${version}, ${outcome}`;

const statements = (count: number): string =>
	count === 1 ? '1 statement' : `${number(count)} statements`;

/** Sources → Vendor statements (VEX) (Story 5.7). */
export const vendorVex = {
	title: 'Vendor statements (VEX)',
	summary:
		'What vendors say about a vulnerability in their product. It shows beside the finding and never changes its review status.',
	readOnly: 'An analyst or admin imports vendor statements.',
	file: 'VEX document',
	hint: 'OpenVEX 0.2.0 or CycloneDX 1.4 to 1.6, as JSON, at most 10 MiB. Armoury does not check who signed it.',
	import: 'Import',
	importing: 'Importing…',
	/** "Imported from Acme Security: 12 statements. 3 match your software, 9 have no fleet match." */
	imported: (vendor: string, all: number, matched: number): string => {
		const none = all - matched;
		const parts = [
			matched > 0 && `${number(matched)} ${matched === 1 ? 'matches' : 'match'} your software`,
			none > 0 && `${number(none)} ${none === 1 ? 'has' : 'have'} no fleet match`
		];
		return `Imported from ${vendor}: ${statements(all)}. ${parts.filter(Boolean).join(', ')}.`;
	},
	notImported: (reason: string): string => `Nothing was imported. ${reason}`,
	tooLarge: 'This document is larger than 10 MiB, the most an import takes.',
	lostAnswer:
		'The upload stopped before Armoury answered. Look for the document in the list before you try again.',
	none: 'No vendor statements yet.',
	documents: 'Imported documents',
	/** "12 statements · OpenVEX · 12 Nov 2026"; without the date when the document has none. */
	document: (count: number, format: Schemas['VexFormat'], issuedAt: string | undefined): string =>
		[statements(count), vexExport.formats[format], issuedAt && dateWords(issuedAt)]
			.filter(Boolean)
			.join(' · '),
	importedBy: vendorClaims.importedBy,
	replaced: 'Replaced by a newer version',
	statementsOf: (vendor: string): string => `Statements of ${vendor}`,
	/** "lib 1.0.0 in app 2.3" */
	product: (name: string, component: string | undefined): string =>
		component ? `${component} in ${name}` : name,
	moreProducts: (count: number): string =>
		count === 1 ? 'and 1 more product' : `and ${number(count)} more products`,
	noProduct: 'The statement names no product.',
	/** "3 pieces of software, matched by image digest" */
	match: (rule: Schemas['VexMatchRule'], software: number): string =>
		`${pieces(software)}, matched by ${MATCH_RULE_WORDS[rule]}`,
	noMatch: 'No fleet match'
} as const;
