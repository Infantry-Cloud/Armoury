// The message catalogue (UX-DR33): every user-facing string in British English; a message with values is a function that returns whole sentences.
import type { components } from '$lib/api/schema';
import { number } from './home';

type Role = components['schemas']['Role'];

// Settings → Connections lives in its own file (split by surface at 300 lines).
export {
	AUTH_TYPES,
	agentInstall,
	CLUSTER_STATES,
	CONNECTION_FAILURES,
	CONNECTION_KINDS,
	CONNECTION_STATUSES,
	DISCOVERY_MODES,
	FEED_PACKAGE_HINTS,
	FEED_URL_HINTS,
	clusters,
	connections,
	disconnectedSince,
	noHeartbeatYet,
	reporting,
	revokedAt,
	ruleLine,
	softwareFound,
	staleSince,
	tokenFor,
	tokenValidUntil,
	TRANSPORTS,
	useModeInstead,
	versionsFound
} from './connections';

/** The locked review-status enum (ARCH15), in enum order. */
export type ReviewStatus = 'untriaged' | 'not_affected' | 'fix_planned' | 'mitigated' | 'accepted';

/** The plain review-status labels, keyed by the locked enum values. */
export const REVIEW_STATUSES: Record<ReviewStatus, string> = {
	untriaged: 'Not reviewed yet',
	not_affected: 'Not impacted',
	fix_planned: 'Fix planned',
	mitigated: 'Mitigated',
	accepted: 'Risk accepted'
};

/** The chip of a finding whose places differ (UX-DR38): `differ` places have their own status, of `places`. */
export const mixedStatus = {
	/** "Mixed · 3 of 14"; "Mixed" when every place has its own. */
	label: (differ: number, places: number): string =>
		differ === places ? 'Mixed' : `Mixed · ${number(differ)} of ${number(places)}`,
	/** "Mixed: 3 of 14 places have a different status", "All 14 places have their own status" */
	name: (differ: number, places: number): string => {
		if (differ < places)
			return `Mixed: ${number(differ)} of ${number(places)} places ${differ === 1 ? 'has' : 'have'} a different status`;
		return places === 1
			? 'The only place has its own status'
			: `All ${number(places)} places have their own status`;
	}
} as const;

/** The roles as plain labels. */
export const ROLE_LABELS: Record<Role, string> = {
	admin: 'Admin',
	analyst: 'Analyst',
	auditor: 'Auditor'
};

export const brand = {
	name: 'Armoury',
	wordmark: 'armoury'
} as const;

/** The sidebar and the icon rail. */
export const shell = {
	home: 'Home',
	software: 'Software',
	issues: 'Findings',
	exposure: 'Exposure',
	reports: 'Reports',
	settings: 'Settings',
	help: 'Help',
	mainNav: 'Main',
	search: 'Search or jump to…',
	searchKey: '⌘K',
	personalSettings: 'Personal settings',
	signOut: 'Sign out',
	signOutFailed: 'Sign-out did not work. Try again.',
	back: 'Back'
} as const;

/** The EXPERIENCE Glossary: the plain UI label first, the technical term small and grey beside it. */
export const GLOSSARY: readonly { label: string; term: string }[] = [
	{ label: shell.home, term: 'Posture' },
	{
		label: 'Findings / finding',
		term: 'Finding group in the API: one vulnerability or licence in one package version, across all its places. There, a finding is one match in one place'
	},
	{ label: 'Vulnerability', term: 'CVE ID, or the original ID (GHSA, OSV or distro ID)' },
	{ label: 'Actively exploited', term: 'KEV (CISA Known Exploited Vulnerabilities)' },
	{ label: 'Licence', term: 'Licence-policy violation (SPDX ID as the name)' },
	{ label: shell.exposure, term: 'Blast radius' },
	{ label: shell.reports, term: 'Evidence packs, exports and the evidence trail' },
	{ label: 'Audit report', term: 'Evidence pack (CRA pack)' },
	{ label: 'Audit trail / History', term: 'Evidence trail (append-only)' },
	{ label: 'Software / piece of software', term: 'Artifact' },
	{ label: 'Places', term: 'Affected software' },
	{ label: 'Packages', term: 'SBOM components' },
	{ label: 'Direct / Indirect', term: 'Direct / transitive dependency' },
	{ label: 'Deployed / Not deployed', term: 'Running / shipped, not running' },
	{ label: 'Copies', term: 'Running replicas' },
	{ label: 'Where it runs', term: 'Cluster / namespace / workload' },
	{ label: 'Fingerprint', term: 'Image digest' },
	{ label: 'Checked / Not checked yet', term: 'Scanned / unscanned (coverage gap)' },
	{ label: 'Data quality', term: 'Data-quality score' },
	{ label: 'Package lists', term: 'SBOM depth' },
	{ label: 'Coverage', term: 'Scan coverage' },
	{ label: 'Freshness', term: 'Feed freshness' },
	{ label: 'Extra sources', term: 'Enrichment' },
	{ label: 'Vulnerability records', term: 'CVE record quality' },
	{ label: 'Check again', term: 'Rescan' },
	{
		label: 'Vulnerability data · Exploited list · Packages · Sources',
		term: 'Vulnerability feed (Grype DB) · KEV catalog · SBOM index · feeds'
	},
	{ label: 'Review / Review status', term: 'Triage / triage status' },
	{ label: REVIEW_STATUSES.untriaged, term: 'untriaged' },
	{ label: 'Needs a decision', term: 'Licence-policy violation, untriaged' },
	{ label: 'Warning', term: 'Licence-policy warning' },
	{ label: 'Mixed · N of M', term: 'Per-product triage status differs' },
	{ label: REVIEW_STATUSES.not_affected, term: 'not affected' },
	{ label: REVIEW_STATUSES.fix_planned, term: 'fix planned' },
	{ label: REVIEW_STATUSES.mitigated, term: 'mitigated' },
	{ label: REVIEW_STATUSES.accepted, term: 'accepted' },
	{ label: 'Why?', term: 'Justification' },
	{
		label: 'Severity: Critical / High / Medium / Low / Negligible / Not rated yet',
		term: 'CVSS severity'
	}
	// NOTE: EPSS has no plain label; it is never shown as a rating (EXPERIENCE Glossary).
];

/** Shared failure words. */
export const failures = {
	noAnswer: 'The server did not answer. Try again.',
	tryAgain: 'Try again',
	sessionEnded: 'Your session has ended. Sign in again.'
} as const;

/** The summary lines of the surfaces before their stories fill them. */
export const surfaces = {
	nothingYet: 'Nothing here yet.',
	homeNoSources: 'No sources are connected yet.',
	helpComing: 'Help is coming.',
	settingsSummary: 'How Armoury is set up, and your own preferences.'
} as const;

/** Settings: the panel list and the empty and unknown panels. */
export const settings = {
	panels: 'Settings panels',
	connections: 'Connections',
	sources: 'Sources',
	policy: 'Policy',
	access: 'Access',
	signals: 'Signals',
	personal: 'Personal',
	notFound: 'Not found',
	noSuchPanel: 'There is no such settings panel.'
} as const;

/** Settings → Personal. */
export const personal = {
	theme: 'Theme',
	light: 'Light',
	dark: 'Dark',
	shortcuts: 'Single-key shortcuts',
	shortcutsHint: 'Keys that work on their own, outside text fields. ⌘K and ⌘↵ always work.',
	on: 'On',
	off: 'Off'
} as const;

/** The ⌘K palette (UX-DR6). */
export const palette = {
	title: 'Search or jump to',
	actions: 'Actions',
	goTo: (label: string): string => `Go to ${label}`,
	switchTheme: 'Switch theme…',
	shortcuts: 'Keyboard shortcuts',
	current: 'Current',
	escape: 'esc',
	footerKeys: '↑ ↓ move · ↵ open · esc close',
	footerClose: 'esc close',
	footerFinds: 'Also finds CVE IDs, package@version and fingerprints',
	footerTurnOff: 'Single-key shortcuts can be turned off in Settings → Personal.',
	noMatch: 'No matches. Try a CVE ID, package@version or fingerprint.',
	commonActions: 'Common actions',
	results: (count: number): string => (count === 1 ? '1 result' : `${count} results`)
} as const;

/** The keyboard map (UX-DR7): its sections, the bindings without a surface label, and the key caps. */
export const keys = {
	go: 'Go to',
	lists: 'Lists',
	actions: 'Actions',
	next: 'Next item',
	previous: 'Previous item',
	search: 'Search the list',
	palette: 'Search or jump to',
	saveNext: 'Save and next',
	export: 'Export this view',
	shortcuts: 'Keyboard shortcuts',
	close: 'Close the palette',
	nextPanel: 'Next panel',
	previousPanel: 'Previous panel',
	caps: {
		go: 'g',
		next: 'J',
		previous: 'K',
		search: '/',
		command: '⌘',
		k: 'K',
		enter: '↵',
		export: 'x',
		help: '?',
		escape: 'Esc'
	}
} as const;

/** Settings → Access. */
export const access = {
	readOnly: 'Read only. The Helm values set these; change them there and upgrade the release.',
	usersAndRoles: 'Users and roles',
	sessions: 'Sessions',
	bootstrapAdmin: 'Bootstrap admin',
	idleTimeout: 'Idle timeout',
	longestSession: 'Longest session',
	signInLimits: 'Sign-in limits',
	perUsername: 'Per username',
	perAddress: 'Per address',
	sso: 'Single sign-on (OIDC)',
	issuer: 'Issuer',
	clientId: 'Client ID',
	redirectUrl: 'Redirect URL',
	scopes: 'Scopes',
	usernameClaim: 'Username claim',
	roleClaim: 'Role claim',
	status: 'Status',
	off: 'Off',
	nobody: 'Nobody'
} as const;

/** The sign-in page and the session client. */
export const signIn = {
	title: 'Sign in',
	username: 'Username',
	password: 'Password',
	submit: 'Sign in',
	sso: 'Sign in with SSO',
	insecure:
		'This page is not served over HTTPS, so your browser will not keep the sign-in. Open Armoury over HTTPS or through a port-forward on localhost.',
	invalidBody: 'Enter a username and a password.',
	serverFailed: 'The server could not sign you in. Try again.',
	noCookie:
		'Your browser did not keep the sign-in cookie. Open Armoury over HTTPS or on localhost, and allow its cookies.',
	/** The `?error=` codes of an OIDC callback. */
	oidcErrors: {
		no_role:
			'Your account has no Armoury role. Ask an administrator to add you to a group that maps to a role.',
		idp_unavailable: 'The identity provider did not answer. Try again, or sign in with a password.',
		oidc_failed: 'The single sign-on could not be completed. Try again.'
	} as Record<string, string>
} as const;

/** The browser tab title of a page. */
export const pageTitle = (label: string): string => `${label} · Armoury`;

/** What the live region says when a surface opens: its title and summary, or the title alone. */
export const surfaceAnnouncement = (title: string, summary?: string): string =>
	summary ? `${title} — ${summary}` : title;

export type DurationUnit = 'day' | 'hour' | 'minute' | 'second';

const UNIT_WORDS: Record<DurationUnit, [one: string, many: string]> = {
	day: ['day', 'days'],
	hour: ['hour', 'hours'],
	minute: ['minute', 'minutes'],
	second: ['second', 'seconds']
};

/** One part of a duration in words: "1 hour", "30 minutes". */
export function durationPart(count: number, unit: DurationUnit): string {
	const [one, many] = UNIT_WORDS[unit];
	return `${count} ${count === 1 ? one : many}`;
}

/** The parts of a duration as one reading ("1 hour 30 minutes"); none is "0 seconds". */
export function durationWords(parts: string[]): string {
	return parts.join(' ') || durationPart(0, 'second');
}

/** The per-username sign-in limit as one sentence. */
export const usernameLimit = (failures: number, window: string, block: string): string =>
	failures === 1
		? `1 failed sign-in in ${window} blocks it for ${block}`
		: `${failures} failed sign-ins in ${window} block it for ${block}`;

/** The per-address sign-in limit as one sentence. */
export const addressLimit = (attempts: number, window: string): string =>
	attempts === 1 ? `1 attempt in ${window}` : `${attempts} attempts in ${window}`;

/** The bootstrap admin as a role holder. */
export const bootstrapAdminHolder = (username: string): string => `${username} (bootstrap admin)`;

/** The OIDC users that hold a role through their role claim. */
export const oidcRoleHolders = (claim: string, values: string[]): string =>
	`OIDC users whose ${claim} claim has ${values.join(', ')}`;
