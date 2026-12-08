// `mise run clean` keeps the build units that Cargo reports, deletes the other units and the scratch data of earlier runs.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, rmSync, truncateSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const CLEAN = fileURLToPath(new URL('./clean', import.meta.url));
const KEPT = 'b20b19c52211495b';
const OLD = '1a1c82dc0d886305';

/** Runs a copy of the task in a small repository whose `cargo` reports the lines in CARGO_REPORT. */
function run(t, { report, incrementalBytes = 1, args = [], usedKb } = {}) {
	const root = mkdtempSync(join(tmpdir(), 'clean-task-'));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	const target = join(root, 'target');
	const units = join(target, 'debug/build');
	const lines = report ?? [
		JSON.stringify({ reason: 'compiler-artifact', filenames: [join(units, `serde/${KEPT}/out/libserde-${KEPT}.rlib`)] }),
		JSON.stringify({ reason: 'build-script-executed', out_dir: join(units, `serde/${OLD}/out`) }),
		JSON.stringify({ reason: 'compiler-artifact', filenames: [join(target, 'debug/armoury')] }),
		'not json',
	];
	const files = {
		[`target/debug/build/serde/${KEPT}/out/libserde-${KEPT}.rlib`]: 'kept',
		[`target/debug/build/serde/${OLD}/out/output`]: 'kept by its build script',
		'target/debug/build/serde/0123456789abcdef/out/libserde-0123456789abcdef.rlib': 'old',
		'target/debug/build/gone/fedcba9876543210/out/libgone.rlib': 'old package',
		'target/debug/incremental/armoury-1p0fde066su7j/s-1/dep-graph.bin': '',
		'target/debug/armoury': 'binary',
		'target/debug/build/armoury/aaaaaaaaaaaaaaaa/out/armoury': 'binary',
		'target/debug/build/armoury/bbbbbbbbbbbbbbbb/out/armoury-bbbbbbbbbbbbbbbb': 'an older binary',
		'tmp/armoury-httpapi-spa-1234/index.html': 'scratch',
		'tmp/armoury-check/rust.xml': 'report',
		'cache/armoury/codeql-cargo-target/debug/lib.rlib': 'codeql',
		'report.jsonl': `${lines.join('\n')}\n`,
		'bin/cargo': '#!/bin/sh\ncat "$CARGO_REPORT"\n',
	};
	for (const [path, content] of Object.entries(files)) {
		mkdirSync(dirname(join(root, path)), { recursive: true });
		writeFileSync(join(root, path), content);
	}
	// A sparse file: it reports `incrementalBytes` but takes almost no disk space.
	truncateSync(join(root, 'target/debug/incremental/armoury-1p0fde066su7j/s-1/dep-graph.bin'), incrementalBytes);
	const task = join(root, 'mise-tasks/clean');
	mkdirSync(dirname(task), { recursive: true });
	copyFileSync(CLEAN, task);
	chmodSync(task, 0o755);
	chmodSync(join(root, 'bin/cargo'), 0o755);
	// A `du` that reports `usedKb`, so a test of the limit needs no large folder.
	if (usedKb !== undefined) writeFileSync(join(root, 'bin/du'), `#!/bin/sh\nprintf '%s\\t%s\\n' ${usedKb} target\n`, { mode: 0o755 });

	const result = spawnSync(task, args, {
		encoding: 'utf8',
		env: {
			...process.env,
			PATH: `${join(root, 'bin')}${delimiter}${process.env.PATH}`,
			CARGO_TARGET_DIR: target,
			CARGO_REPORT: join(root, 'report.jsonl'),
			TMPDIR: join(root, 'tmp'),
			XDG_CACHE_HOME: join(root, 'cache'),
		},
		timeout: 60_000,
	});
	const present = (path) => existsSync(join(root, path));
	return { status: result.status, output: `${result.stdout}${result.stderr}`, present };
}

test('clean keeps the reported units and deletes the other units and the scratch data', (t) => {
	const { status, output, present } = run(t);
	assert.equal(status, 0, output);
	assert.match(output, /kept 3 build units; removed 3 old units/);
	assert.ok(present(`target/debug/build/serde/${KEPT}`), 'a reported unit stays');
	assert.ok(present(`target/debug/build/serde/${OLD}`), 'the unit of a build-script output stays');
	assert.ok(!present('target/debug/build/serde/0123456789abcdef'), 'an old unit goes');
	assert.ok(!present('target/debug/build/gone'), 'a package without a reported unit goes');
	assert.ok(present('target/debug/armoury'), 'the binary stays');
	assert.ok(present('target/debug/build/armoury/aaaaaaaaaaaaaaaa'), 'the unit of the reported binary copy stays');
	assert.ok(!present('target/debug/build/armoury/bbbbbbbbbbbbbbbb'), 'an older unit of the binary goes');
	assert.ok(present('target/debug/incremental/armoury-1p0fde066su7j'), 'a small incremental cache stays');
	assert.ok(!present('tmp/armoury-httpapi-spa-1234'), 'test scratch goes');
	assert.ok(present('tmp/armoury-check/rust.xml'), 'the gate reports stay');
	assert.ok(!present('cache/armoury/codeql-cargo-target'), 'the CodeQL build goes');
});

test('clean deletes the incremental cache above 2 GiB', (t) => {
	const { status, output, present } = run(t, { incrementalBytes: 2 ** 31 + 1 });
	assert.equal(status, 0, output);
	assert.match(output, /and the incremental cache/);
	assert.ok(!present('target/debug/incremental'));
});

test('clean deletes nothing when cargo reports no unit', (t) => {
	const { status, output, present } = run(t, { report: ['{"reason":"build-finished","success":true}'] });
	assert.equal(status, 1, output);
	assert.match(output, /cargo reported no build unit/);
	assert.ok(present('target/debug/build/gone'));
});

test('clean --if-above deletes nothing at or below the limit, and cleans above it', (t) => {
	for (const limit of ['1', '0']) {
		const below = run(t, { args: ['--if-above', limit] });
		assert.equal(below.status, 0, below.output);
		assert.equal(below.output, '', `limit ${limit}: no build and no message`);
		assert.ok(below.present('target/debug/build/serde/0123456789abcdef'), `limit ${limit}: an old unit stays`);
		assert.ok(below.present('tmp/armoury-httpapi-spa-1234'), `limit ${limit}: the scratch data stays`);
	}
	const above = run(t, { args: ['--if-above', '1'], usedKb: 2 * 1024 * 1024 });
	assert.equal(above.status, 0, above.output);
	assert.match(above.output, /holds 2 GiB, above the limit of 1 GiB/);
	assert.match(above.output, /kept 3 build units; removed 3 old units/);
	assert.ok(!above.present('target/debug/build/serde/0123456789abcdef'), 'above the limit an old unit goes');
	const exact = run(t, { args: ['--if-above', '2'], usedKb: 2 * 1024 * 1024 });
	assert.equal(exact.output, '', 'at the limit nothing runs');
	const wrong = run(t, { args: ['--if-above', '1.5'] });
	assert.equal(wrong.status, 2, wrong.output);
	assert.match(wrong.output, /whole number of GiB/);
	assert.ok(wrong.present('target/debug/build/serde/0123456789abcdef'));
});

