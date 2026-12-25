// Hard-coded copy scanner (UX-DR33): user-facing words in web/src must come from the message catalogue.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { parse } from 'svelte/compiler';
import ts from 'typescript';

export type Violation = { file: string; line: number; rule: string; text: string };

/** Generated types, the catalogue, the test-only rule files (their rule names), tests and type declarations. */
const SKIPPED = [
	/^lib\/api\//,
	/^lib\/messages\/(catalogue|connections|home|issues|policy|review|software|sources|trail|copy-guard)\.ts$/,
	/^lib\/theme\/guards\.ts$/,
	/\.test\.ts$/,
	/\.d\.ts$/
];
const SCANNED = /\.(svelte|ts)$/;
// Attributes and props whose static value a person reads or hears.
const USER_FACING = new Set([
	'title',
	'alt',
	'placeholder',
	'label',
	'summary',
	'message',
	'aria-label',
	'aria-description',
	'aria-roledescription',
	'aria-valuetext',
	'aria-placeholder',
	'aria-braillelabel',
	'aria-brailleroledescription'
]);
const LETTER = /\p{L}/u;
// ponytail: a literal that starts with a capital then lower case ("Light", "Sign out"); a lower-case
// fragment in a script escapes it (spec Decisions). Upgrade path: a typed message key per prop.
const COPY_LIKE = /^[A-Z][a-z’']*(?:[\s,.:;!?…—-]|$)/;
// An acronym, a number or a capitalised word followed by another word ("SSO is off", "3 issues").
const PHRASE = /^[\p{Lu}\d][\p{L}\d]*\s+\p{L}/u;
// A template part that holds an English function word ("failed sign-ins in" after a value); class lists hold none.
const TEMPLATE_WORDS =
	/^\p{Ll}[\p{Ll}-]*\s(?:.*\s)?(?:a|an|and|are|as|at|by|for|has|have|in|is|it|of|on|or|the|to|with)(?:\s|$)/u;

/** True when a literal reads as copy. */
const looksLikeCopy = (text: string) => COPY_LIKE.test(text) || PHRASE.test(text);
// Template keys that hold a script expression or declaration.
const EXPRESSION_KEYS = new Set(['expression', 'test', 'key', 'declaration']);
// Template keys that hold patterns, types or locations, never copy.
const IGNORED_KEYS = new Set([
	'context',
	'parameters',
	'typeParams',
	'index',
	'name_loc',
	'metadata'
]);

type Node = { type?: string; start?: number; end?: number; [key: string]: unknown };

const lineAt = (text: string, offset: number) => text.slice(0, offset).split('\n').length;

/** True when a literal sits where copy cannot: a module path, a property key, a type, a log or an Error. */
function exempt(node: ts.Node): boolean {
	const parent = node.parent;
	if (ts.isImportDeclaration(parent) || ts.isExportDeclaration(parent)) return true;
	if (ts.isExternalModuleReference(parent) || ts.isLiteralTypeNode(parent)) return true;
	if (
		(ts.isPropertyAssignment(parent) || ts.isPropertyDeclaration(parent)) &&
		parent.name === node
	) {
		return true;
	}
	if (ts.isElementAccessExpression(parent) && parent.argumentExpression === node) return true;
	if (ts.isCallExpression(parent)) {
		const callee = parent.expression;
		if (callee.kind === ts.SyntaxKind.ImportKeyword) return true;
		if (ts.isPropertyAccessExpression(callee) && callee.expression.getText() === 'console') {
			return true;
		}
	}
	return ts.isNewExpression(parent) && parent.expression.getText() === 'Error';
}

/** Copy-like literals in TypeScript source that starts at `offset` in the file; `prefix` was added to make it parse. */
function scanScript(
	file: string,
	text: string,
	source: string,
	offset = 0,
	prefix = ''
): Violation[] {
	const tree = ts.createSourceFile(
		file,
		prefix + source,
		ts.ScriptTarget.Latest,
		true,
		ts.ScriptKind.TS
	);
	const violations: Violation[] = [];
	const visit = (node: ts.Node): void => {
		if (ts.isTypeNode(node) && !ts.isExpressionWithTypeArguments(node)) return;
		const part = ts.isTemplateHead(node) || ts.isTemplateMiddle(node) || ts.isTemplateTail(node);
		const literal = part || ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node);
		const words = literal ? node.text.trim() : '';
		const copy = looksLikeCopy(words) || (part && TEMPLATE_WORDS.test(words));
		if (literal && copy && !exempt(node)) {
			const at = offset + node.getStart(tree) - prefix.length;
			violations.push({ file, line: lineAt(text, at), rule: 'copy-like literal', text: node.text });
		}
		ts.forEachChild(node, visit);
	};
	visit(tree);
	return violations;
}

/** Every string literal and template part inside an ESTree expression. */
function literalsIn(node: unknown): string[] {
	if (Array.isArray(node)) return node.flatMap(literalsIn);
	if (typeof node !== 'object' || node === null) return [];
	const current = node as Node;
	if (current.type === 'Literal' && typeof current.value === 'string') return [current.value];
	if (current.type === 'TemplateElement') {
		return [String((current.value as { cooked?: string } | undefined)?.cooked ?? '')];
	}
	return Object.entries(current).flatMap(([key, value]) =>
		key === 'loc' ? [] : literalsIn(value)
	);
}

/** The static text of an attribute value, and the literals written into its expressions. */
function attributeTexts(value: unknown): string[] {
	const parts = (Array.isArray(value) ? value : [value]) as Node[];
	return parts.flatMap((part) => {
		if (part?.type === 'Text') return [String(part.data)];
		return part?.type === 'ExpressionTag' ? literalsIn(part.expression) : [];
	});
}

/** Template text, user-facing attributes and copy-like literals of one Svelte component. */
function scanSvelte(file: string, text: string): Violation[] {
	const ast = parse(text, { modern: true });
	const violations: Violation[] = [];
	const report = (at: number, rule: string, found: string) =>
		violations.push({ file, line: lineAt(text, at), rule, text: found.trim() });

	for (const script of [ast.instance, ast.module]) {
		const content = script?.content as Node | undefined;
		if (content?.start === undefined || content.end === undefined) continue;
		violations.push(
			...scanScript(file, text, text.slice(content.start, content.end), content.start)
		);
	}

	// `component`: the attributes being walked belong to a component (a capitalised tag).
	const walk = (node: unknown, key = '', component = false): void => {
		if (Array.isArray(node)) return node.forEach((child) => walk(child, key, component));
		if (typeof node !== 'object' || node === null) return;
		const current = node as Node;
		const start = current.start ?? 0;
		if (EXPRESSION_KEYS.has(key) && current.type && current.end !== undefined) {
			const source = text.slice(start, current.end);
			// A declaration ({@const}) parses as a statement; anything else as one parenthesised expression.
			const [body, prefix] = key === 'declaration' ? [source, ''] : [`${source})`, '('];
			violations.push(...scanScript(file, text, body, start, prefix));
			return;
		}
		if (current.type === 'Text' && LETTER.test(String(current.data))) {
			report(start, 'template text', String(current.data));
			return;
		}
		if (current.type === 'Attribute') {
			const name = String(current.name);
			const texts = attributeTexts(current.value);
			// Named copy attributes hold no words at all; any other prop of a component, or a `value`, no copy-like text.
			const copy = USER_FACING.has(name)
				? texts.find((part) => LETTER.test(part))
				: (component || name === 'value') && texts.find((part) => looksLikeCopy(part.trim()));
			if (copy) report(start, `static ${name}`, copy);
			// Static parts of other attributes (classes, hrefs) are not copy; their expressions are scanned.
			const parts = Array.isArray(current.value) ? current.value : [current.value];
			parts.forEach((part) => (part as Node)?.type === 'ExpressionTag' && walk(part));
			return;
		}
		const isComponent = current.type === 'Component';
		for (const [child, value] of Object.entries(current)) {
			if (!IGNORED_KEYS.has(child)) walk(value, child, isComponent && child === 'attributes');
		}
	};
	walk(ast.fragment);
	return violations;
}

/** Every hard-coded user-facing string in one file. */
export function scan(file: string, text: string): Violation[] {
	return file.endsWith('.svelte') ? scanSvelte(file, text) : scanScript(file, text, text);
}

/** The scanned files under `root` (web/src) as paths relative to it, with `/` separators. */
export function sourceFiles(root: string): string[] {
	const entries = readdirSync(root, { recursive: true, withFileTypes: true });
	return entries
		.filter((entry) => entry.isFile() && SCANNED.test(entry.name))
		.map((entry) => relative(root, join(entry.parentPath, entry.name)).split(sep).join('/'))
		.filter((path) => !SKIPPED.some((skipped) => skipped.test(path)))
		.sort((left, right) => left.localeCompare(right));
}

/** Every hard-coded user-facing string in web/src. */
export function scanSources(root: string): Violation[] {
	return sourceFiles(root).flatMap((path) => scan(path, readFileSync(join(root, path), 'utf8')));
}
