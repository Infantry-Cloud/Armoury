// Story 1.3 contract test: the session cookie secures every operation except the public ones, so
// a new operation is secured by default.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const REPO = fileURLToPath(new URL('../..', import.meta.url));
const METHODS = ['get', 'put', 'post', 'delete', 'options', 'head', 'patch', 'trace'];
// The Story 1.2 decision for health and instance, and the sign-in itself.
const PUBLIC = ['createSession', 'getHealthz', 'getInstance', 'getReadyz'];

function contract() {
	const result = spawnSync('yq', ['-o=json', '.', 'api/openapi.yaml'], { cwd: REPO, encoding: 'utf8' });
	assert.equal(result.status, 0, `yq failed: ${result.error?.message ?? result.stderr}`);
	return JSON.parse(result.stdout);
}

const operations = (spec) =>
	Object.values(spec.paths).flatMap((item) => Object.entries(item).filter(([method]) => METHODS.includes(method)).map(([, operation]) => operation));

test('every operation needs the session cookie except the four public ones', () => {
	const spec = contract();
	assert.deepEqual(spec.components.securitySchemes?.session, { type: 'apiKey', in: 'cookie', name: 'armoury_session' });
	assert.deepEqual(spec.security, [{ session: [] }], 'the session scheme is the global default');

	const all = operations(spec);
	const ids = all.map((operation) => operation.operationId);
	for (const id of ['createSession', 'deleteCurrentSession', 'getMe']) assert.ok(ids.includes(id), `the contract has ${id}`);
	// An operation may override the default only to make itself public.
	const overrides = all.filter((operation) => operation.security !== undefined);
	assert.deepEqual(
		overrides.map((operation) => [operation.operationId, operation.security]).sort(),
		PUBLIC.map((id) => [id, []]),
	);
});
