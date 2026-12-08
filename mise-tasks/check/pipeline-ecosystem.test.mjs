// Story 2.6 AC 4: package feeds differ only in the connector (`inventory/connector.rs`, `packages/`).
// Enumeration, the SBOM job and the scan job must not name an ecosystem or a connector variant.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const REPO = fileURLToPath(new URL('../..', import.meta.url));
const SOURCE = join(REPO, 'control-plane/src');
const PIPELINE = ['inventory/enumerate', 'inventory/enumerate.rs', 'inventory/reenumerate', 'inventory/reenumerate.rs', 'inventory/sbom', 'scan'];
const RULES = [
	['a connector variant', /\b(?:Connector|ConnectionKind)::(?:Npm|Pypi|Maven|Cargo|Go)\b|\b(?:Npm|Pypi|Maven|Cargo)\b|\bGo::/],
	['an ecosystem name', /"(?:npm|pypi|maven|cargo|go|golang)"/],
	['a branch on the ecosystem', /\becosystem\s*(?:==|!=)|\bmatch\b[^{]*\becosystem\b/],
];

// Rust files below `path`, without the test modules (`tests.rs`, `tests/`).
function sources(path) {
	if (!statSync(path, { throwIfNoEntry: false })) return [];
	if (statSync(path).isFile()) return path.endsWith('.rs') ? [path] : [];
	return readdirSync(path)
		.filter((name) => name !== 'tests.rs' && name !== 'tests')
		.flatMap((name) => sources(join(path, name)));
}

// One line for each rule that a line of code breaks; `//` comments do not count.
function ecosystemBranches(file, text) {
	return text.split('\n').flatMap((line, index) => {
		const code = line.replace(/\/\/.*$/, '');
		return RULES.filter(([, pattern]) => pattern.test(code)).map(([what]) => `${file}:${index + 1}: ${what}`);
	});
}

test('enumeration, the SBOM job and the scan job name no ecosystem', () => {
	const files = PIPELINE.flatMap((path) => sources(join(SOURCE, path)));
	assert.ok(files.length >= 10, `the pipeline has its source files (${files.length} found)`);
	assert.deepEqual(files.flatMap((file) => ecosystemBranches(relative(REPO, file), readFileSync(file, 'utf8'))), []);

	// The rule fails for each kind of branch, and a comment or a package-or-registry check passes.
	const found = (code) => ecosystemBranches('x.rs', code).map((line) => line.replace('x.rs:1: ', ''));
	assert.deepEqual(found('Connector::Cargo(cargo) => cargo.own_package(),'), ['a connector variant']);
	assert.deepEqual(found('if kind.ecosystem == Some("go") {'), ['an ecosystem name', 'a branch on the ecosystem']);
	assert.deepEqual(found('match artifact.ecosystem.as_deref() {'), ['a branch on the ecosystem']);
	assert.deepEqual(found('let query = if kind.ecosystem.is_none() { // not an npm tarball'), []);
});
