// AC-10: `ci:gate` (the required ci-gate job) fails unless every needed job succeeded.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const GATE = fileURLToPath(new URL('./gate', import.meta.url));

function gate(needs, onDevelop) {
	const env = { ...process.env };
	delete env.ARMOURY_CI_NEEDS;
	delete env.ARMOURY_CI_ON_DEVELOP;
	if (onDevelop !== undefined) env.ARMOURY_CI_ON_DEVELOP = onDevelop;
	if (needs !== undefined) env.ARMOURY_CI_NEEDS = typeof needs === 'string' ? needs : JSON.stringify(needs);
	const result = spawnSync(GATE, [], { encoding: 'utf8', env, timeout: 30_000 });
	return { status: result.status, output: `${result.stdout}${result.stderr}` };
}

const jobs = (results) => Object.fromEntries(Object.entries(results).map(([job, result]) => [job, { result }]));

test('AC-10 ci-gate passes only when every needed job succeeded', () => {
	assert.equal(gate(jobs({ fast: 'success', cluster: 'success', e2e: 'success' })).status, 0);

	for (const result of ['failure', 'skipped', 'cancelled']) {
		const outcome = gate(jobs({ fast: 'success', cluster: result, e2e: 'success' }));
		assert.equal(outcome.status, 1, `${result} must fail the gate`);
		assert.match(outcome.output, /FAILED, not successful: cluster/);
	}

	for (const needs of [undefined, {}, 'not json']) {
		assert.notEqual(gate(needs).status, 0, `ARMOURY_CI_NEEDS=${JSON.stringify(needs)} must fail the gate`);
	}
});

test('SD-23 only cluster and e2e may be skipped, and only outside develop', () => {
	const skipped = jobs({ fast: 'success', codeql: 'success', cluster: 'skipped', e2e: 'skipped' });
	assert.equal(gate(skipped, 'false').status, 0);
	for (const onDevelop of ['true', '', undefined]) assert.equal(gate(skipped, onDevelop).status, 1, `ARMOURY_CI_ON_DEVELOP=${onDevelop}`);
	for (const job of ['fast', 'codeql']) assert.equal(gate({ ...skipped, [job]: { result: 'skipped' } }, 'false').status, 1, job);
	for (const result of ['failure', 'cancelled']) assert.equal(gate({ ...skipped, e2e: { result } }, 'false').status, 1, result);
});
