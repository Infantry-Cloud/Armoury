// AR L4: `check/lob` rejects each Locality of Behaviour violation (R1, R2, R4, R6, R7, R8) and names file and rule.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const LOB = fileURLToPath(new URL('./lob', import.meta.url));
const REPO_ROOT = fileURLToPath(new URL('../..', import.meta.url));
const PACKAGE = (name) => `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2024"\n`;

// A two-crate workspace that follows every rule.
const CLEAN = {
	'Cargo.toml': '[workspace]\nresolver = "3"\nmembers = ["agent", "control-plane"]\n',
	'agent/Cargo.toml': PACKAGE('armoury-agent'),
	'agent/src/main.rs': '//! Agent entrypoint.\nuse anyhow::Result;\nfn main() {}\n',
	'control-plane/Cargo.toml': PACKAGE('armoury'),
	'control-plane/src/main.rs': '//! Control-plane entrypoint.\n#[allow(clippy::expect_used)]\nfn main() {}\n',
	'control-plane/src/scan/mod.rs': '//! Scan capability.\n// anyhow is only named in this comment.\npub fn run() {}\n',
	'web/src/routes/+page.svelte': '<!-- Home page. -->\n<h1>Armoury</h1>\n',
	'mise-tasks/check/step': '#!/usr/bin/env bash\n#MISE description="A gate step"\nset -euo pipefail\n',
};

// [rule, file, content, text the output must contain]
const DEFECTS = [
	['R1', 'control-plane/src/utils/mod.rs', '//! Helpers.\n', 'R1 control-plane/src/utils/'],
	['R2', 'control-plane/src/scan/mod.rs', '//! Scan.\n#[allow(clippy::unwrap_used)]\npub fn run() {}\n', 'R2 control-plane/src/scan/mod.rs:2'],
	['R4 static mut', 'control-plane/src/scan/mod.rs', '//! Scan.\nstatic mut COUNT: u32 = 0;\n', 'R4 control-plane/src/scan/mod.rs:2'],
	['R4 singleton', 'control-plane/src/scan/mod.rs', '//! Scan.\nstatic CACHE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();\n', 'R4 control-plane/src/scan/mod.rs:2'],
	['R6', 'control-plane/src/scan/mod.rs', '//! Scan.\npub fn run() -> anyhow::Result<()> { Ok(()) }\n', 'R6 control-plane/src/scan/mod.rs:2'],
	['R7 purpose', 'web/src/routes/+page.svelte', '<h1>Armoury</h1>\n', 'R7 web/src/routes/+page.svelte:1'],
	['R7 size', 'control-plane/src/scan/mod.rs', `//! Scan.\n${'pub fn f() {}\n'.repeat(500)}`, 'R7 control-plane/src/scan/mod.rs'],
	['R8', 'agent/Cargo.toml', `${PACKAGE('armoury-agent')}\n[dependencies]\narmoury = { path = "../control-plane" }\n`, 'R8 agent/Cargo.toml'],
];

function fixture(overrides = {}) {
	const root = mkdtempSync(join(tmpdir(), 'lob-'));
	for (const [path, content] of Object.entries({ ...CLEAN, ...overrides })) {
		mkdirSync(dirname(join(root, path)), { recursive: true });
		writeFileSync(join(root, path), content);
	}
	return root;
}

test('AR L4 lob check names the file and rule of each Locality of Behaviour violation', (t) => {
	const roots = [];
	t.after(() => roots.forEach((root) => rmSync(root, { recursive: true, force: true })));
	const run = (overrides) => {
		const root = fixture(overrides);
		roots.push(root);
		const result = spawnSync(LOB, [root], { encoding: 'utf8', timeout: 60_000 });
		return { status: result.status, output: `${result.stdout}${result.stderr}` };
	};

	const clean = run();
	assert.equal(clean.status, 0, clean.output);
	const observed = DEFECTS.map(([rule, path, content, expected]) => {
		const { status, output } = run({ [path]: content });
		return { rule, status, named: output.includes(expected) };
	});
	assert.deepEqual(observed, DEFECTS.map(([rule]) => ({ rule, status: 1, named: true })));

	const repo = spawnSync(LOB, [REPO_ROOT], { encoding: 'utf8', timeout: 60_000 });
	assert.equal(repo.status, 0, `${repo.stdout}${repo.stderr}`);
});

test('R7 lob check warns above 300 lines and adds a GitHub annotation in Actions', (t) => {
	const root = fixture({ 'control-plane/src/scan/mod.rs': `//! Scan.\n${'pub fn f() {}\n'.repeat(300)}` });
	t.after(() => rmSync(root, { recursive: true, force: true }));
	const run = (env) => spawnSync(LOB, [root], { encoding: 'utf8', timeout: 60_000, env: { ...process.env, ...env } });

	const local = run({ GITHUB_ACTIONS: '' });
	assert.equal(local.status, 0, local.stderr);
	assert.match(local.stdout, /lob: warning R7 control-plane\/src\/scan\/mod\.rs: 301 lines/);
	assert.doesNotMatch(local.stdout, /::warning/);
	const ci = run({ GITHUB_ACTIONS: 'true' });
	assert.match(ci.stdout, /^::warning file=control-plane\/src\/scan\/mod\.rs,title=R7 file size::301 lines/m);
});
