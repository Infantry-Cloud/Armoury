// AR L2: the readiness extension refuses Write, Edit and apply_patch on forbidden paths and allows the rest.
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const REPO_ROOT = fileURLToPath(new URL('../..', import.meta.url));
const { default: extension } = await import('../../.pi/extensions/readiness-enforce.ts');

// Registers the extension on a stub Pi and returns its tool_call handler.
function handler() {
	let onToolCall;
	extension({ on: (name, fn) => name === 'tool_call' && (onToolCall = fn) });
	return (toolName, input) => onToolCall({ toolName, input }, { cwd: REPO_ROOT, hasUI: false });
}

// [tool, input, refused rule ID or null]
const CALLS = [
	['Write', { path: 'control-plane/src/utils/mod.rs', content: '' }, 'R1'],
	['Edit', { path: 'web/src/lib/common/x.ts', edits: [] }, 'R1'],
	['Edit', { path: 'control-plane/src/httpapi/server/generated/src/models.rs', edits: [] }, 'R20'],
	['write', { path: `${REPO_ROOT}web/src/lib/api/schema.d.ts`, content: '' }, 'R20'],
	['Edit', { path: 'control-plane/src/auth/generated/operations.json', edits: [] }, 'R20'],
	['apply_patch', { changes: [{ path: 'README.md', action: 'update' }, { path: 'CLAUDE.md', action: 'add' }] }, 'AGENTS'],
	['apply_patch', { patch: '--- a/web/src/lib/api/schema.d.ts\n+++ b/web/src/lib/api/schema.d.ts\n' }, 'R20'],
	['Write', { path: 'control-plane/src/scan/mod.rs', content: '' }, null],
	['Edit', { path: 'mise-tasks/gen/okteto.yml', edits: [] }, null],
	['Read', { path: 'control-plane/src/httpapi/server/generated/src/models.rs' }, null],
];

test('AR L2 readiness extension refuses forbidden paths for every write tool', () => {
	const call = handler();
	const observed = CALLS.map(([tool, input]) => {
		const outcome = call(tool, input);
		return { tool, path: input.path ?? input.changes?.at(-1)?.path ?? 'patch', refused: outcome?.reason?.match(/^Readiness rule (\S+):/)?.[1] ?? null };
	});
	assert.deepEqual(
		observed,
		CALLS.map(([tool, input, rule]) => ({ tool, path: input.path ?? input.changes?.at(-1)?.path ?? 'patch', refused: rule })),
	);
});

test('AR L2 refuses a path whose folders do not exist yet, also behind a symlink', () => {
	// NOTE: on macOS tmpdir() is a symlink, which made the unresolved path look like one outside the repository.
	const cwd = mkdtempSync(join(tmpdir(), 'readiness-l2-'));
	mkdirSync(join(cwd, '.pi'));
	writeFileSync(join(cwd, '.pi/readiness.rules.json'), JSON.stringify({ rules: [{ id: 'R1', pattern: '(^|/)utils/', reason: 'x' }] }));
	let onToolCall;
	extension({ on: (name, fn) => name === 'tool_call' && (onToolCall = fn) });
	assert.match(onToolCall({ toolName: 'write', input: { path: 'new/deep/utils/a.rs' } }, { cwd }).reason, /^Readiness rule R1/);
});

test('R7 readiness extension warns after a write leaves a source file above 300 lines', () => {
	const cwd = mkdtempSync(join(tmpdir(), 'readiness-r7-'));
	mkdirSync(join(cwd, 'src'));
	writeFileSync(join(cwd, 'src/big.ts'), 'x\n'.repeat(301));
	writeFileSync(join(cwd, 'src/small.ts'), 'x\n'.repeat(300));
	writeFileSync(join(cwd, 'notes.md'), 'x\n'.repeat(900));
	let onResult;
	extension({ on: (name, fn) => name === 'tool_result' && (onResult = fn) });
	const result = (toolName, input, isError = false) =>
		onResult({ toolName, input, isError, content: [{ type: 'text', text: 'ok' }] }, { cwd });

	const warned = result('write', { path: 'src/big.ts' });
	assert.equal(warned.content[0].text, 'ok');
	assert.match(warned.content[1].text, /^Readiness rule R7: src\/big\.ts has 301 lines; check\/lob fails above 500/);
	assert.equal(result('edit', { path: 'src/small.ts' }), undefined);
	assert.equal(result('write', { path: 'notes.md' }), undefined);
	assert.equal(result('write', { path: 'src/big.ts' }, true), undefined);
	assert.equal(result('read', { path: 'src/big.ts' }), undefined);
});
