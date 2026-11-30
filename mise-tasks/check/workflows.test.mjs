// AR L12: `check/workflows` rejects actionlint errors and each R13 violation, naming the workflow file.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const WORKFLOWS = fileURLToPath(new URL('./workflows', import.meta.url));
const REPO_ROOT = fileURLToPath(new URL('../..', import.meta.url));
const SHA = 'a'.repeat(40);
const STEP = `      - uses: actions/checkout@${SHA} # v7\n      - run: mise run ci:fast\n`;
const SAME_REPO = "github.event_name == 'push' || github.event.pull_request.head.repo.full_name == github.repository";

const ci = ({ on = 'on:\n  push:\n  pull_request:\n', permissions = 'permissions:\n  contents: read\n', arcIf = `    if: ${SAME_REPO}\n`, jobPermissions = '' } = {}) =>
	`name: ci\n${on}${permissions}jobs:\n  fast:\n    runs-on: ubuntu-24.04\n    steps:\n${STEP}  cluster:\n${arcIf}    runs-on: armoury-arc\n${jobPermissions}    steps:\n${STEP}`;

const CLEAN = {
	'.github/actionlint.yaml': 'self-hosted-runner:\n  labels:\n    - armoury-arc\n',
	'.github/workflows/ci.yml': ci(),
	'.github/workflows/build.yml': `name: build\non:\n  push:\npermissions:\n  contents: read\njobs:\n  build:\n    runs-on: armoury-arc\n    steps:\n${STEP}  publish:\n    runs-on: armoury-arc\n    permissions:\n      contents: read\n      packages: write\n    steps:\n${STEP}`,
};

// [defect, workflow content for ci.yml, text the output must contain]
const DEFECTS = [
	['actionlint error', `${ci()}      - run: echo \${{ github.nope.value }}\n`, 'ci.yml'],
	['no top-level permissions', ci({ permissions: '' }), 'ci.yml:1: declare top-level'],
	['write at top level', ci({ permissions: 'permissions:\n  contents: write\n' }), 'top-level permissions must be read-only'],
	['pull_request_target', ci({ on: 'on:\n  pull_request_target:\n' }), 'pull_request_target'],
	['ARC job without same-repo condition', ci({ arcIf: '' }), 'job cluster runs on armoury-arc for pull requests'],
	['unagreed job write scope', ci({ jobPermissions: '    permissions:\n      contents: write\n' }), 'job cluster may not have contents: write'],
];

function fixture(overrides = {}) {
	const root = mkdtempSync(join(tmpdir(), 'workflows-'));
	for (const [path, content] of Object.entries({ ...CLEAN, ...overrides })) {
		mkdirSync(dirname(join(root, path)), { recursive: true });
		writeFileSync(join(root, path), content);
	}
	return root;
}

test('AR L12 workflows check rejects actionlint errors and R13 violations', (t) => {
	const roots = [];
	t.after(() => roots.forEach((root) => rmSync(root, { recursive: true, force: true })));
	const run = (overrides) => {
		const root = fixture(overrides);
		roots.push(root);
		const result = spawnSync(WORKFLOWS, [root], { encoding: 'utf8', timeout: 60_000 });
		return { status: result.status, output: `${result.stdout}${result.stderr}` };
	};

	const clean = run();
	assert.equal(clean.status, 0, clean.output);
	const observed = DEFECTS.map(([defect, content, expected]) => {
		const { status, output } = run({ '.github/workflows/ci.yml': content });
		return { defect, status, named: output.includes(expected) };
	});
	assert.deepEqual(observed, DEFECTS.map(([defect]) => ({ defect, status: 1, named: true })));

	const repo = spawnSync(WORKFLOWS, [REPO_ROOT], { encoding: 'utf8', timeout: 60_000 });
	assert.equal(repo.status, 0, `${repo.stdout}${repo.stderr}`);
});
