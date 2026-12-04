// `check/codeql` fails on a result, on a missing database and on a rule-wide exclude; a dismissal covers one place only.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const CODEQL = fileURLToPath(new URL('./codeql', import.meta.url));
const CONFIG = fileURLToPath(new URL('../../.github/codeql/codeql-config.yml', import.meta.url));
const RULE = 'rust/hard-coded-cryptographic-value';
const SOURCE = 'src/sample.rs';
const DISMISSAL = { rule: RULE, path: SOURCE, snippet: 'const PASSWORD', reason: 'a test value' };

// A `codeql` that makes one database per name in SHIM_DATABASES and gives the Rust database the results in SHIM_SARIF.
const SHIM = `#!/bin/sh
case "$1 $2" in
  "database create") for name in $SHIM_DATABASES; do mkdir -p "$3/$name" && : > "$3/$name/codeql-database.yml"; done ;;
  "database analyze")
    for argument in "$@"; do case "$argument" in --output=*) output="\${argument#--output=}" ;; esac; done
    case "$3" in */rust/) cp "$SHIM_SARIF" "$output" ;; *) echo '{"runs":[]}' > "$output" ;; esac ;;
esac
`;

const sarif = (...lines) => ({
	runs: [
		{
			results: lines.map((startLine) => ({
				ruleId: RULE,
				message: { text: 'This hard-coded value is used as a password.' },
				locations: [{ physicalLocation: { artifactLocation: { uri: SOURCE }, region: { startLine } } }],
			})),
		},
	],
});

/** Runs a copy of the step in a small repository, so `root` is the fixture and not this workspace. */
function run(t, { results = sarif(), dismissals = [], databases = 'rust javascript actions', config } = {}) {
	const root = mkdtempSync(join(tmpdir(), 'codeql-step-'));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	const files = {
		'.github/codeql/dismissals.json': JSON.stringify(dismissals),
		[SOURCE]: '//! Sample.\nconst PASSWORD: &str = "sample";\nconst OTHER: &str = "sample";\n',
		'results.sarif': JSON.stringify(results),
		'bin/codeql': SHIM,
	};
	for (const [path, content] of Object.entries(files)) {
		mkdirSync(dirname(join(root, path)), { recursive: true });
		writeFileSync(join(root, path), content);
	}
	const step = join(root, 'mise-tasks/check/codeql');
	mkdirSync(dirname(step), { recursive: true });
	copyFileSync(CODEQL, step);
	copyFileSync(CONFIG, join(root, '.github/codeql/codeql-config.yml'));
	if (config) writeFileSync(join(root, '.github/codeql/codeql-config.yml'), config);
	chmodSync(step, 0o755);
	chmodSync(join(root, 'bin/codeql'), 0o755);

	const result = spawnSync(step, [], {
		encoding: 'utf8',
		env: {
			...process.env,
			PATH: `${join(root, 'bin')}${delimiter}${process.env.PATH}`,
			TMPDIR: root,
			XDG_CACHE_HOME: join(root, 'cache'),
			SHIM_DATABASES: databases,
			SHIM_SARIF: join(root, 'results.sarif'),
		},
		timeout: 60_000,
	});
	return { status: result.status, output: `${result.stdout}${result.stderr}` };
}

test('codeql step passes without a result and fails on each result, with its place and rule', (t) => {
	const clean = run(t);
	assert.equal(clean.status, 0, clean.output);
	assert.match(clean.output, /codeql: no results/);

	const failed = run(t, { results: sarif(2) });
	assert.equal(failed.status, 1, failed.output);
	assert.match(failed.output, new RegExp(`codeql: ${SOURCE}:2 ${RULE}: This hard-coded value`));
});

test('codeql step accepts a dismissal only for its rule, its file and a line that holds its snippet', (t) => {
	const dismissed = run(t, { results: sarif(2), dismissals: [DISMISSAL] });
	assert.equal(dismissed.status, 0, dismissed.output);
	assert.match(dismissed.output, new RegExp(`codeql: dismissed ${SOURCE}:2 ${RULE}: a test value`));

	// Line 3 holds the same value but not the snippet, so its result stays.
	const otherLine = run(t, { results: sarif(2, 3), dismissals: [DISMISSAL] });
	assert.equal(otherLine.status, 1, otherLine.output);
	assert.match(otherLine.output, new RegExp(`codeql: ${SOURCE}:3 ${RULE}`));

	for (const change of [{ rule: 'rust/cleartext-logging' }, { path: 'src/other.rs' }]) {
		const result = run(t, { results: sarif(2), dismissals: [{ ...DISMISSAL, ...change }] });
		assert.equal(result.status, 1, `${JSON.stringify(change)}: ${result.output}`);
		assert.match(result.output, new RegExp(`codeql: ${SOURCE}:2 ${RULE}`));
	}
});

test('codeql step refuses a stale dismissal and a dismissal without a reason', (t) => {
	const stale = run(t, { dismissals: [DISMISSAL] });
	assert.equal(stale.status, 1, stale.output);
	assert.match(stale.output, /matches no result; delete it/);

	for (const key of ['rule', 'path', 'snippet', 'reason']) {
		const result = run(t, { results: sarif(2), dismissals: [{ ...DISMISSAL, [key]: ' ' }] });
		assert.equal(result.status, 1, `${key}: ${result.output}`);
		assert.match(result.output, /a dismissal needs rule, path, snippet and reason/);
	}
});

test('codeql step fails when a language has no database', (t) => {
	const result = run(t, { databases: 'rust javascript' });
	assert.equal(result.status, 1, result.output);
	assert.match(result.output, /analysed 2 of 3 language databases/);
});

test('codeql step refuses a rule-wide exclude in the configuration', (t) => {
	const config = `packs:\n  rust:\n    - codeql/rust-queries@0.1.46:x.qls\nquery-filters:\n  - exclude:\n      id: ${RULE}\n`;
	const result = run(t, { results: sarif(2), config });
	assert.equal(result.status, 1, result.output);
	assert.match(result.output, /must keep 'query-filters: \[\]'/);
});
