// AR L13: `ci/junit-contract` binds a testcase to its contract only on an exact planned identity, never on a VAL ID alone.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const ADAPTER = fileURLToPath(new URL('./junit-contract', import.meta.url));
const report = (cases) => `<?xml version="1.0" encoding="UTF-8"?>\n<testsuites><testsuite name="s">${cases}</testsuite></testsuites>\n`;
const testcase = (attrs, body = '') =>
	`<testcase ${Object.entries(attrs).map(([key, value]) => `${key}="${value}"`).join(' ')}>${body}</testcase>`;

// [report kind, base, testcase attributes, body, expected test-file or null]; STORY-1.1 plans these tests.
const CASES = [
	['cargo', '', { name: 'val_2_generated_message_roundtrip', classname: 'agent-proto::val_2_roundtrip' }, '', 'agent-proto/tests/val_2_roundtrip.rs'],
	['cargo', '', { name: 'val_2_generated_message_roundtrip', classname: 'armoury-agent::val_2_roundtrip' }, '', null],
	['cargo', '', { name: 'val_2_generated_message_roundtrip', classname: 'agent-proto::bin/agent-proto' }, '', null],
	['file', '', { name: 'VAL-5 pins check rejects floating references', file: '/home/runner/_work/Armoury/Armoury/mise-tasks/check/pins.test.mjs' }, '<failure message="x"/>', 'mise-tasks/check/pins.test.mjs'],
	['file', '', { name: 'VAL-5 pins check rejects floating references', file: 'pins.test.mjs' }, '', null],
	['file', '', { name: 'VAL-5 a different test', file: '/w/mise-tasks/check/pins.test.mjs' }, '', null],
	['classname', 'web', { name: 'VAL-4 root layout disables SSR and uses the static adapter', classname: 'src/routes/val-4.test.ts' }, '', 'web/src/routes/val-4.test.ts'],
	['classname', 'web', { name: 'VAL-4 root layout disables SSR and uses the static adapter', classname: 'src/routes/other.test.ts' }, '', null],
	['classname', 'web/e2e', { name: 'loads the web app @VAL-10', classname: 'smoke.spec.ts' }, '<skipped/>', 'web/e2e/smoke.spec.ts'],
];

function adapt(dir, index, kind, base, xml) {
	const source = join(dir, `in-${index}.xml`);
	const target = join(dir, `out-${index}.xml`);
	writeFileSync(source, xml);
	const args = ['--kind', kind, ...(base ? ['--base', base] : []), source, target];
	const result = spawnSync(ADAPTER, args, { encoding: 'utf8', timeout: 60_000 });
	return { result, output: result.status === 0 ? readFileSync(target, 'utf8') : '' };
}

test('AR L13 junit-contract binds only exact planned tests and keeps every result', (t) => {
	const dir = mkdtempSync(join(tmpdir(), 'junit-contract-'));
	t.after(() => rmSync(dir, { recursive: true, force: true }));

	const observed = CASES.map(([kind, base, attrs, body], index) => {
		const { result, output } = adapt(dir, index, kind, base, report(testcase(attrs, body)));
		return {
			case: `${kind} ${attrs.classname ?? attrs.file} ${attrs.name}`,
			status: result.status,
			testFile: output.match(/name="test-file" value="([^"]+)"/)?.[1] ?? null,
			contract: output.match(/name="contract" value="([^"]+)"/)?.[1] ?? null,
			resultKept: body === '' || output.includes(body.replace(/^<(\w+).*$/, '<$1')),
		};
	});
	assert.deepEqual(
		observed,
		CASES.map(([kind, , attrs, , testFile]) => ({
			case: `${kind} ${attrs.classname ?? attrs.file} ${attrs.name}`,
			status: 0,
			testFile,
			contract: testFile ? 'STORY-1.1' : null,
			resultKept: true,
		})),
	);

	const unsafe = adapt(dir, 'dtd', 'file', '', `<?xml version="1.0"?><!DOCTYPE x [<!ENTITY e "x">]>${report('')}`);
	assert.equal(unsafe.result.status, 1, 'a report with a DOCTYPE is refused');
	assert.match(unsafe.result.stderr, /DOCTYPE or entities/);
});
