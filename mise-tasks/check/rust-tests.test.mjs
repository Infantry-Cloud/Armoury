// With `autotests = false`, Cargo ignores a file of control-plane/tests that no root declares, so a new
// test file would never run. Each file must be one `mod` line of `standalone.rs` or `database.rs`.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const REPO = fileURLToPath(new URL('../..', import.meta.url));
const TESTS = `${REPO}control-plane/tests/`;
const ROOTS = ['standalone', 'database'];

const declared = (root) => [...readFileSync(`${TESTS}${root}.rs`, 'utf8').matchAll(/^mod (\w+);$/gm)].map((match) => match[1]);

// The sections of a manifest as `[header, body]` pairs: a section starts at each line that opens with `[`.
const sections = (manifest) =>
	manifest.split(/^(?=\[)/m).map((section) => [section.slice(0, section.indexOf('\n')).trim(), section]);

test('each Rust test file of the control plane is declared one time, in one root', () => {
	const files = readdirSync(TESTS)
		.filter((name) => name.endsWith('.rs'))
		.map((name) => name.slice(0, -'.rs'.length))
		.filter((name) => !ROOTS.includes(name));
	const modules = ROOTS.flatMap((root) => declared(root).filter((name) => name !== 'blackbox'));
	assert.deepEqual([...modules].sort(), files.sort());
});

test('each root declares the shared blackbox module one time and lists its test files in order', () => {
	for (const root of ROOTS) {
		const modules = declared(root);
		assert.equal(modules.filter((name) => name === 'blackbox').length, 1, `${root}.rs: mod blackbox;`);
		const files = modules.filter((name) => name !== 'blackbox');
		assert.deepEqual(files, [...files].sort(), `${root}.rs: alphabetical order`);
	}
});

test('the control plane builds exactly the two test programs', () => {
	const manifest = sections(readFileSync(`${REPO}control-plane/Cargo.toml`, 'utf8'));
	const pkg = manifest.find(([header]) => header === '[package]')?.[1] ?? '';
	assert.match(pkg, /^autotests = false$/m);
	const targets = manifest
		.filter(([header]) => header === '[[test]]')
		.map(([, body]) => ({ name: body.match(/^name = "([^"]+)"$/m)?.[1], path: body.match(/^path = "([^"]+)"$/m)?.[1] }));
	assert.deepEqual(
		targets.sort((a, b) => a.name.localeCompare(b.name)),
		ROOTS.map((root) => ({ name: root, path: `tests/${root}.rs` })).sort((a, b) => a.name.localeCompare(b.name)),
	);
});
