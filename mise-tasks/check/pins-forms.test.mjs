// AC-2: `check/pins` also rejects the Cargo, Okteto and COPY --from forms that VAL-5 (locked) does not list.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const PINS = fileURLToPath(new URL('./pins', import.meta.url));
const DIGEST = `sha256:${'b'.repeat(64)}`;
const AGENT = '[package]\nname = "agent"\nedition = "2024"\n\n';
const POD = (image) => `apiVersion: v1\nkind: Pod\nmetadata:\n  name: age\nspec:\n  containers:\n    - name: age\n      image: ${image}\n`;

// A pinned tree that already uses each form correctly, so every defect below changes one thing only.
const CLEAN = {
	'.gitignore': 'mise.local.toml\n',
	'mise.toml': '[tools]\nnode = "26.13.1"\n',
	'mise.lock': '# lock\n',
	'mise.local.toml.example': '[env]\n',
	'Cargo.lock': '# lock\n',
	'agent/Cargo.toml': `${AGENT}[dependencies]\nserde.version = "=1.0.228"\nfoo = { git = "https://example.invalid/foo", rev = "0123abc" }\n\n[dependencies.kube]\nversion = "=2.0.1"\n`,
	'agent/Dockerfile': `FROM docker.io/library/rust:1.91.1@${DIGEST} AS build\nFROM build AS run\nCOPY --from=build /a /a\nCOPY --from=docker.io/library/busybox:1.37@${DIGEST} /bin/sh /bin/sh\n`,
	'okteto.yaml': 'dev:\n  control-plane:\n    image: ${OKTETO_BUILD_CONTROL_PLANE_DEV_IMAGE}\n',
	'mise-tasks/check/test-db.yaml': POD(`docker.io/apache/age:release_PG18_1.8.0@${DIGEST}`),
};

// [form, file, content, file the checker must name]
const DEFECTS = [
	['dotted-key requirement', 'agent/Cargo.toml', `${AGENT}[dependencies]\nserde.version = "1"\n`, 'agent/Cargo.toml'],
	['[dependencies.<name>] table', 'agent/Cargo.toml', `${AGENT}[dependencies.kube]\nversion = "2.0.1"\n`, 'agent/Cargo.toml'],
	['git dependency without rev', 'agent/Cargo.toml', `${AGENT}[dependencies]\nfoo = { git = "https://example.invalid/foo" }\n`, 'agent/Cargo.toml'],
	['=1 requirement', 'agent/Cargo.toml', `${AGENT}[dependencies]\nkube = "=1"\n`, 'agent/Cargo.toml'],
	['Okteto build image outside an Okteto manifest', 'mise-tasks/check/test-db.yaml', POD('${OKTETO_BUILD_AGE_IMAGE}'), 'mise-tasks/check/test-db.yaml'],
	['COPY --from an image without digest', 'agent/Dockerfile', `FROM docker.io/library/rust:1.91.1@${DIGEST}\nCOPY --from=docker.io/library/busybox:1.37 /bin/sh /bin/sh\n`, 'agent/Dockerfile'],
];

function fixture(overrides = {}) {
	const root = mkdtempSync(join(tmpdir(), 'pins-forms-'));
	for (const [path, content] of Object.entries({ ...CLEAN, ...overrides })) {
		mkdirSync(dirname(join(root, path)), { recursive: true });
		writeFileSync(join(root, path), content);
	}
	return root;
}

test('AC-2 pins check rejects dotted, table, rev-less git, =1, misplaced Okteto and COPY --from forms', (t) => {
	const roots = [];
	t.after(() => roots.forEach((root) => rmSync(root, { recursive: true, force: true })));
	const run = (overrides) => {
		const root = fixture(overrides);
		roots.push(root);
		return spawnSync(PINS, [root], { encoding: 'utf8', timeout: 60_000 });
	};

	const clean = run();
	assert.equal(clean.status, 0, `the pinned forms are accepted:\n${clean.stdout}${clean.stderr}`);
	const observed = DEFECTS.map(([form, path, content, named]) => {
		const result = run({ [path]: content });
		return { form, status: result.status, namesFile: `${result.stdout}${result.stderr}`.includes(named) };
	});
	assert.deepEqual(
		observed,
		DEFECTS.map(([form]) => ({ form, status: 1, namesFile: true })),
	);
});
