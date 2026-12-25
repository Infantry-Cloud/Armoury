// Story 1.7 (UX-DR33, UX-DR47): the catalogue holds no retired label and no American spelling, and the review statuses in enum order.
import { readdirSync, readFileSync } from 'node:fs';
import ts from 'typescript';
import { expect, test } from 'vitest';
import {
	GLOSSARY,
	REVIEW_STATUSES,
	addressLimit,
	durationPart,
	durationWords,
	pageTitle,
	surfaceAnnouncement,
	usernameLimit
} from './catalogue';

// UX-DR47; "Running" is banned only as a whole label (EXPERIENCE Open item 35), so it is checked apart.
const RETIRED = [
	'Posture',
	'Issues',
	'Issue',
	'Blast radius',
	'Graph explorer',
	'Artifacts',
	'Artifact',
	'Evidence',
	'triage',
	'Things to look at',
	"Where it's affected",
	'Weakness',
	'ingredients',
	"What's inside",
	'Chosen by your team',
	'Came along with them',
	'Shipped not running',
	'Undeployed',
	'Being attacked in the wild',
	'chance of attack',
	"Doesn't affect us",
	'Fixed for now',
	'Workaround in place',
	'Mark reviewed',
	'Plan the fix',
	'Skip'
];
// Phrases that hold a retired word in another sense, allowed word for word.
const ALLOWED = ['GitHub issue', 'issues their tokens', 'OCI artifacts'];
// American spellings, each with its inflections; the -ize list names the verbs the product is likely to use.
const AMERICAN = [
	// Only the noun differs: "licensed" and "licensing" are British too.
	/\blicenses?\b/i,
	/\bcolors?\b|\bcolored\b|\bcoloring\b/i,
	/\bbehaviors?\b/i,
	/\borganizations?\b/i,
	/\b(?:organiz|prioritiz|recogniz|customiz|authoriz|summariz|finaliz|initializ|synchroniz|minimiz|maximiz|optimiz|normaliz|categoriz|analyz)(?:e|es|ed|ing)\b/i,
	/\bcatalogs?\b|\bcataloged\b/i,
	/\bcancel(?:ed|ing)\b/i,
	/\bcenters?\b|\bcentered\b/i
];

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const wholeWords = (phrases: string[], flags: string) =>
	new RegExp(`(?<![\\p{L}'])(?:${phrases.map(escape).join('|')})(?!\\p{L})`, flags);
const RETIRED_PATTERN = wholeWords(RETIRED, 'iu');
const ALLOWED_PATTERN = wholeWords(ALLOWED, 'gu');

/** The copy problems of one catalogue string. */
function problems(copy: string): string[] {
	const text = copy.replaceAll('’', "'");
	const found: string[] = [];
	const retired = RETIRED_PATTERN.exec(text.replace(ALLOWED_PATTERN, '…'));
	if (retired) found.push(`retired label "${retired[0]}"`);
	if (/^\s*running\s*$/i.test(text)) found.push('retired label "Running"');
	for (const spelling of AMERICAN) {
		const match = spelling.exec(text);
		if (match) found.push(`American spelling "${match[0]}"`);
	}
	return found;
}

/** The `term` values of the GLOSSARY rows. */
function glossaryTerms(declaration: ts.VariableDeclaration): ts.Node[] {
	const terms: ts.Node[] = [];
	const find = (node: ts.Node): void => {
		if (ts.isPropertyAssignment(node) && node.name.getText() === 'term')
			terms.push(node.initializer);
		ts.forEachChild(node, find);
	};
	if (declaration.initializer) find(declaration.initializer);
	return terms;
}

/** Every catalogue file: the folder's modules, except the tests and the copy guard. */
const catalogueFiles = (): string[] =>
	readdirSync(new URL('./', import.meta.url)).filter(
		(file) => file.endsWith('.ts') && !file.endsWith('.test.ts') && file !== 'copy-guard.ts'
	);

/** Every string and template fragment of the catalogue files, except the glossary's technical terms (kept verbatim, as exports use them). */
const catalogueStrings = (): string[] => catalogueFiles().flatMap(fileStrings);

function fileStrings(file: string): string[] {
	const path = new URL(`./${file}`, import.meta.url);
	const source = ts.createSourceFile(
		file,
		readFileSync(path, 'utf8'),
		ts.ScriptTarget.Latest,
		true
	);
	const strings: string[] = [];
	const skipped = new Set<ts.Node>();
	const visit = (node: ts.Node): void => {
		if (ts.isImportDeclaration(node) || ts.isTypeNode(node)) return;
		// A key names a recorded value (`artifact.removed`); only its words are shown.
		if (ts.isPropertyAssignment(node)) return visit(node.initializer);
		if (ts.isVariableDeclaration(node) && node.name.getText() === 'GLOSSARY') {
			glossaryTerms(node).forEach((term) => skipped.add(term));
		}
		if (skipped.has(node)) return;
		if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node))
			strings.push(node.text);
		if (ts.isTemplateHead(node) || ts.isTemplateMiddle(node) || ts.isTemplateTail(node)) {
			strings.push(node.text);
		}
		ts.forEachChild(node, visit);
	};
	visit(source);
	return strings;
}

test('the copy test reads every catalogue file', () => {
	expect(catalogueFiles()).toEqual(
		expect.arrayContaining(['catalogue.ts', 'issues.ts', 'policy.ts', 'review.ts'])
	);
	const strings = catalogueStrings();
	expect(strings).toContain('Signature policy');
	expect(strings).toContain('Does this vulnerability impact us?');
	// The verb stays: the change of the label once took it too.
	expect(strings).toContain(
		'Read only. An admin adds clusters, issues their tokens and revokes them.'
	);
});

test('no catalogue string holds a retired label or an American spelling', () => {
	const strings = catalogueStrings();
	expect(strings).toContain('Sign-out did not work. Try again.');
	expect(strings).toContain('Registry catalogue');
	expect(strings.flatMap((text) => problems(text).map((problem) => `${text}: ${problem}`))).toEqual(
		[]
	);
});

test.each([
	['Issues', 'retired label "Issues"'],
	['Open the blast radius', 'retired label "blast radius"'],
	['Running', 'retired label "Running"'],
	['Where it’s affected', 'retired label'],
	['License', 'American spelling "License"'],
	['Pick a color', 'American spelling "color"'],
	['Prioritized findings', 'American spelling "Prioritized"'],
	['The KEV catalog', 'American spelling "catalog"'],
	['Canceled', 'American spelling "Canceled"'],
	['Behavior', 'American spelling "Behavior"'],
	['Your organization', 'American spelling "organization"'],
	['Center', 'American spelling "Center"'],
	['One Issue', 'retired label "Issue"'],
	['3 issues', 'retired label "issues"'],
	['This issue’s places', 'retired label "issue"'],
	['GitHub issues', 'retired label "issues"'],
	['An admin issues tokens', 'retired label "issues"'],
	['Open the GitHub issue of this issue', 'retired label "issue"'],
	['Artifacts', 'retired label "Artifacts"']
])('the copy test fails %j', (text, problem) => {
	const found = problems(text);
	expect(found.length).toBeGreaterThan(0);
	expect(found.join()).toContain(problem);
});

test.each([
	'Not seen running in any connected cluster.',
	'Licences',
	'Running replicas are copies.',
	'Skipping',
	'Evidential',
	'Catalogue',
	'Centre',
	'Prize',
	'Licensed under MIT',
	'Licensing',
	'Open a GitHub issue',
	'An admin adds clusters, issues their tokens and revokes them.',
	'OIDC issuer',
	'Registry images and OCI artifacts'
])('the copy test passes %j', (text) => {
	expect(problems(text)).toEqual([]);
});

test('the five review statuses are defined once, keyed by the locked enum in enum order', () => {
	expect(Object.entries(REVIEW_STATUSES)).toEqual([
		['untriaged', 'Not reviewed yet'],
		['not_affected', 'Not impacted'],
		['fix_planned', 'Fix planned'],
		['mitigated', 'Mitigated'],
		['accepted', 'Risk accepted']
	]);
	const labels = GLOSSARY.map((entry) => entry.label);
	for (const status of Object.values(REVIEW_STATUSES)) expect(labels).toContain(status);
	expect(GLOSSARY.find((entry) => entry.term === 'Posture')?.label).toBe('Home');
});

test('the glossary says what a finding is, here and in the API', () => {
	expect(GLOSSARY.find((entry) => entry.label === 'Findings / finding')?.term).toBe(
		'Finding group in the API: one vulnerability or licence in one package version, across all its places. There, a finding is one match in one place'
	);
});

test('messages with values are whole sentences', () => {
	expect(pageTitle('Findings')).toBe('Findings · Armoury');
	expect(surfaceAnnouncement('Findings', 'Nothing here yet.')).toBe('Findings — Nothing here yet.');
	expect(durationWords([durationPart(1, 'hour'), durationPart(30, 'minute')])).toBe(
		'1 hour 30 minutes'
	);
	expect(durationWords([])).toBe('0 seconds');
	expect(durationPart(1, 'day')).toBe('1 day');
	expect(usernameLimit(1, '1 minute', '1 hour')).toBe(
		'1 failed sign-in in 1 minute blocks it for 1 hour'
	);
	expect(usernameLimit(5, '15 minutes', '15 minutes')).toBe(
		'5 failed sign-ins in 15 minutes block it for 15 minutes'
	);
	expect(addressLimit(1, '1 minute')).toBe('1 attempt in 1 minute');
	expect(addressLimit(20, '15 minutes')).toBe('20 attempts in 15 minutes');
});
