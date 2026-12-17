// Story 1.7 (UX-DR33, UX-DR47): the catalogue holds no retired label and no American spelling, and the review statuses in enum order.
import { readFileSync } from 'node:fs';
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
	'Findings',
	'Finding',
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
const RETIRED_PATTERN = new RegExp(
	`(?<![\\p{L}'])(?:${RETIRED.map(escape).join('|')})(?![\\p{L}'])`,
	'iu'
);

/** The copy problems of one catalogue string. */
function problems(copy: string): string[] {
	const text = copy.replaceAll('’', "'");
	const found: string[] = [];
	const retired = RETIRED_PATTERN.exec(text);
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

/** Every string and template fragment of the catalogue files, except the glossary's technical terms (kept verbatim, as exports use them). */
function catalogueStrings(): string[] {
	return [
		'catalogue.ts',
		'connections.ts',
		'home.ts',
		'issues.ts',
		'software.ts',
		'sources.ts'
	].flatMap(fileStrings);
}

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

test('no catalogue string holds a retired label or an American spelling', () => {
	const strings = catalogueStrings();
	expect(strings).toContain('Sign-out did not work. Try again.');
	expect(strings).toContain('Registry catalogue');
	expect(strings.flatMap((text) => problems(text).map((problem) => `${text}: ${problem}`))).toEqual(
		[]
	);
});

test.each([
	['Findings', 'retired label "Findings"'],
	['Open the blast radius', 'retired label "blast radius"'],
	['Running', 'retired label "Running"'],
	['Where it’s affected', 'retired label'],
	['License', 'American spelling "License"'],
	['Pick a color', 'American spelling "color"'],
	['Prioritized issues', 'American spelling "Prioritized"'],
	['The KEV catalog', 'American spelling "catalog"'],
	['Canceled', 'American spelling "Canceled"'],
	['Behavior', 'American spelling "Behavior"'],
	['Your organization', 'American spelling "organization"'],
	['Center', 'American spelling "Center"'],
	['One Finding', 'retired label "Finding"']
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
	'Licensing'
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

test('messages with values are whole sentences', () => {
	expect(pageTitle('Issues')).toBe('Issues · Armoury');
	expect(surfaceAnnouncement('Issues', 'Nothing here yet.')).toBe('Issues — Nothing here yet.');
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
