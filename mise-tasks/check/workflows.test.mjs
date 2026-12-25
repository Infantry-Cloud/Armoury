// AR L12: `check/workflows` rejects actionlint errors and each R13 violation, naming the workflow file.
// SD-14: it reads the parsed YAML, so other runs-on, indentation and trigger forms cannot escape R13.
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
const ON_DEVELOP = "github.event_name == 'push' && github.ref == 'refs/heads/develop'";
const SAME_REPO = "github.event_name == 'push' || github.event.pull_request.head.repo.full_name == github.repository";

const ci = ({
	on = 'on:\n  push:\n  pull_request:\n',
	permissions = 'permissions:\n  contents: read\n',
	arcIf = `    if: ${ON_DEVELOP}\n`,
	runsOn = '    runs-on: armoury-arc\n',
	jobPermissions = '',
} = {}) => `name: ci\n${on}${permissions}jobs:\n  fast:\n    runs-on: ubuntu-24.04\n    steps:\n${STEP}  cluster:\n${arcIf}${runsOn}${jobPermissions}    steps:\n${STEP}`;
const doubleIndent = (text) => text.replace(/^( +)/gm, (spaces) => spaces + spaces);

const CLEAN = {
	'.github/actionlint.yaml': 'self-hosted-runner:\n  labels:\n    - armoury-arc\n',
	'.github/workflows/ci.yml': ci(),
	'.github/workflows/build.yml': `name: build\non:\n  push:\n    branches: [develop, main]\npermissions:\n  contents: read\njobs:\n  build:\n    runs-on: armoury-arc\n    steps:\n${STEP}  publish:\n    runs-on: armoury-arc\n    permissions:\n      contents: read\n      packages: write\n    steps:\n${STEP}`,
};

// [defect, workflow content for ci.yml, text the output must contain]
const DEFECTS = [
	['actionlint error', `${ci()}      - run: echo \${{ github.nope.value }}\n`, 'ci.yml'],
	['no top-level permissions', ci({ permissions: '' }), 'ci.yml:1: declare top-level'],
	['write at top level', ci({ permissions: 'permissions:\n  contents: write\n' }), 'top-level permissions must be read-only'],
	['pull_request_target', ci({ on: 'on:\n  pull_request_target:\n' }), 'pull_request_target'],
	['ARC job without a condition', ci({ arcIf: '' }), 'job cluster runs on armoury-arc outside develop'],
	['ARC job for same-repo pull requests', ci({ arcIf: `    if: ${SAME_REPO}\n` }), 'job cluster runs on armoury-arc outside develop'],
	['ARC job for a push to every branch', ci({ on: 'on:\n  push:\n', arcIf: '' }), 'job cluster runs on armoury-arc outside develop'],
	['ARC job for a push to another branch', ci({ on: "on:\n  push:\n    branches: [develop, 'ci/**']\n", arcIf: '' }), 'job cluster runs on armoury-arc outside develop'],
	['unagreed job write scope', ci({ jobPermissions: '    permissions:\n      contents: write\n' }), 'job cluster may not have contents: write'],
	['ARC label in a runs-on list', ci({ arcIf: '', runsOn: '    runs-on: [self-hosted, armoury-arc]\n' }), 'job cluster runs on armoury-arc outside develop'],
	['ARC label in a runs-on group', ci({ arcIf: '', runsOn: '    runs-on:\n      group: arc\n      labels: armoury-arc\n' }), 'job cluster runs on armoury-arc outside develop'],
	['4-space indentation', doubleIndent(ci({ arcIf: '' })), 'job cluster runs on armoury-arc outside develop'],
	['pull_request_target in an on list', ci({ on: 'on: [push, pull_request_target]\n' }), 'pull_request_target'],
	['ci-gate misses a job', `${ci()}  ci-gate:\n    if: always()\n    needs: [fast]\n    runs-on: ubuntu-24.04\n    steps:\n${STEP}`, 'job ci-gate must need every other job; add cluster'],
	['ci-gate without always()', `${ci()}  ci-gate:\n    needs: [fast, cluster]\n    runs-on: ubuntu-24.04\n    steps:\n${STEP}`, 'job ci-gate needs `if: always()`'],
	['workflow_run trigger', ci({ on: 'on:\n  pull_request:\n  workflow_run:\n    workflows: [ci]\n    types: [completed]\n' }), 'workflow_run'],
];

// Allowed forms that a line-based reader rejected or misread.
const CLEAN_FORMS = [
	['multi-line if', ci({ arcIf: `    if: >-\n      github.event_name == 'push' &&\n      github.ref == 'refs/heads/develop'\n` })],
	['4-space indentation with the condition', doubleIndent(ci())],
	['ci-gate needs every job', `${ci()}  ci-gate:\n    if: always()\n    needs: [fast, cluster]\n    runs-on: ubuntu-24.04\n    steps:\n${STEP}`],
	['push-only workflow on ARC', ci({ on: 'on:\n  push:\n    branches: [develop, main]\n', arcIf: '' })],
	['concurrency that cancels older pull request runs', ci({ permissions: "permissions:\n  contents: read\nconcurrency:\n  group: ci-${{ github.event.pull_request.number || github.run_id }}\n  cancel-in-progress: ${{ github.event_name == 'pull_request' }}\n" })],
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
	const allowed = CLEAN_FORMS.map(([form, content]) => {
		const { status, output } = run({ '.github/workflows/ci.yml': content });
		return { form, status, output: status === 0 ? '' : output };
	});
	assert.deepEqual(allowed, CLEAN_FORMS.map(([form]) => ({ form, status: 0, output: '' })));

	const repo = spawnSync(WORKFLOWS, [REPO_ROOT], { encoding: 'utf8', timeout: 60_000 });
	assert.equal(repo.status, 0, `${repo.stdout}${repo.stderr}`);
});
