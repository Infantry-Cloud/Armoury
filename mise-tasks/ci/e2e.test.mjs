// DW-112: `ci:e2e` names its Playwright spec files in okteto.yaml, so a new spec file that is not in
// the list never runs in CI. Each spec file of web/e2e must be in exactly one `playwright test` command.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const REPO = fileURLToPath(new URL('../..', import.meta.url));
// Only `perf:minute-29` runs the timed install spec, in the namespace that it creates.
const OUTSIDE_CI = ['minute-29.spec.ts'];

test('ci:e2e runs every Playwright spec file one time', () => {
	const manifest = readFileSync(`${REPO}okteto.yaml`, 'utf8');
	const commands = manifest.split('\n').filter((line) => /npx playwright test /.test(line));
	const listed = commands.flatMap((line) => [...line.matchAll(/e2e\/([\w-]+\.spec\.ts)/g)].map((match) => match[1]));
	const files = readdirSync(`${REPO}web/e2e`).filter((name) => name.endsWith('.spec.ts') && !OUTSIDE_CI.includes(name));
	assert.deepEqual([...listed].sort(), files.sort());
});
