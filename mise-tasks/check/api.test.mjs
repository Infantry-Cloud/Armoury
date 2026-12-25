// Contract tests of api/openapi.yaml: the session cookie secures every operation except the public
// ones (Story 1.3), and every operation declares the role that the RBAC middleware reads (Story 1.4).
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const REPO = fileURLToPath(new URL('../..', import.meta.url));
const METHODS = ['get', 'put', 'post', 'delete', 'options', 'head', 'patch', 'trace'];
// The Story 1.2 decision for health and instance, the sign-in itself, and the two OIDC steps.
const PUBLIC = ['createSession', 'finishOidcSignIn', 'getHealthz', 'getInstance', 'getReadyz', 'startOidcSignIn'];
const ROLES = ['admin', 'analyst', 'auditor'];
// `gen:api` writes it; `check:api` compares it with a fresh generation.
const POLICY_TABLE = 'control-plane/src/auth/generated/operations.json';

function contract() {
	const result = spawnSync('yq', ['-o=json', '.', 'api/openapi.yaml'], { cwd: REPO, encoding: 'utf8' });
	assert.equal(result.status, 0, `yq failed: ${result.error?.message ?? result.stderr}`);
	return JSON.parse(result.stdout);
}

// Every operation with its method (lower case) and path.
const entries = (spec) =>
	Object.entries(spec.paths).flatMap(([path, item]) =>
		Object.entries(item)
			.filter(([method]) => METHODS.includes(method))
			.map(([method, operation]) => ({ path, method, operation })),
	);
const operations = (spec) => entries(spec).map(({ operation }) => operation);
const isPublic = (operation) => Array.isArray(operation.security) && operation.security.length === 0;

// The RBAC rules of the contract; an empty list means the spec is valid.
function roleProblems(spec) {
	const problems = [];
	for (const operation of operations(spec)) {
		const id = operation.operationId;
		const role = operation['x-armoury-role'];
		if (!ROLES.includes(role)) problems.push(`${id}: x-armoury-role ${JSON.stringify(role)} is not one of ${ROLES.join(', ')}`);
		if (isPublic(operation) && role !== 'auditor') problems.push(`${id}: a public operation declares auditor`);
		const setting = operation['x-armoury-role-setting'];
		if (setting !== undefined && (typeof setting !== 'string' || setting.trim() === '')) problems.push(`${id}: x-armoury-role-setting is a non-empty string`);
		const ciToken = operation['x-armoury-ci-token'];
		if (ciToken !== undefined && ciToken !== true) problems.push(`${id}: x-armoury-ci-token is true when present`);
	}
	return problems;
}

test('every operation needs the session cookie except the six public ones', () => {
	const spec = contract();
	assert.deepEqual(spec.components.securitySchemes?.session, { type: 'apiKey', in: 'cookie', name: 'armoury_session' });
	assert.deepEqual(spec.security, [{ session: [] }], 'the session scheme is the global default');

	const all = operations(spec);
	const ids = all.map((operation) => operation.operationId);
	for (const id of ['createSession', 'deleteCurrentSession', 'getMe', 'getAuthConfig']) assert.ok(ids.includes(id), `the contract has ${id}`);
	// An operation may override the default only to make itself public.
	const overrides = all.filter((operation) => operation.security !== undefined);
	assert.deepEqual(
		overrides.map((operation) => [operation.operationId, operation.security]).sort(),
		PUBLIC.map((id) => [id, []]),
	);
});

test('every operation declares x-armoury-role, and the RBAC extensions are well formed', () => {
	const spec = contract();
	assert.ok(operations(spec).length >= 9, 'the contract has its operations');
	assert.deepEqual(roleProblems(spec), []);

	// The check itself fails on a missing or unknown role and on malformed extensions (ARCH12).
	const broken = structuredClone(spec);
	delete broken.paths['/api/v1/me'].get['x-armoury-role'];
	broken.paths['/api/v1/sessions/current'].delete['x-armoury-role'] = 'root';
	broken.paths['/api/v1/healthz'].get['x-armoury-role'] = 'admin';
	broken.paths['/api/v1/instance'].get['x-armoury-role-setting'] = '';
	broken.paths['/api/v1/readyz'].get['x-armoury-ci-token'] = 'yes';
	assert.equal(roleProblems(broken).length, 5, roleProblems(broken).join('\n'));
});

test('the auth configuration is read-only and the OIDC steps are public redirects', () => {
	const spec = contract();
	const config = spec.paths['/api/v1/auth/config'] ?? {};
	assert.deepEqual(Object.keys(config).filter((key) => METHODS.includes(key)), ['get'], 'no API changes the auth configuration');
	assert.equal(config.get?.operationId, 'getAuthConfig');
	assert.ok(!isPublic(config.get), 'getAuthConfig needs a session');
	assert.equal(config.get?.responses?.['200']?.content?.['application/json']?.schema?.$ref, '#/components/schemas/AuthConfig');

	for (const [path, id, query] of [
		['/api/v1/auth/oidc/authorize', 'startOidcSignIn', []],
		['/api/v1/auth/oidc/callback', 'finishOidcSignIn', ['code', 'error', 'state']],
	]) {
		const operation = spec.paths[path]?.get;
		assert.equal(operation?.operationId, id, `GET ${path}`);
		assert.deepEqual(Object.keys(spec.paths[path]).filter((key) => METHODS.includes(key)), ['get'], `${path} has only GET`);
		const parameters = (operation.parameters ?? []).filter((parameter) => parameter.in === 'query');
		assert.deepEqual(parameters.map((parameter) => parameter.name).sort(), query, `${id} query parameters`);
		assert.ok(parameters.every((parameter) => !parameter.required), `${id}: every query parameter is optional`);
		const redirect = operation.responses?.['303'];
		assert.ok(redirect, `${id} answers 303`);
		assert.deepEqual(Object.keys(redirect.headers ?? {}).sort(), ['Location', 'Set-Cookie'], `${id} 303 headers`);
		assert.equal(operation.responses?.['404']?.content?.['application/json']?.schema?.$ref, '#/components/schemas/Error', `${id}: 404 when OIDC is off`);
	}

	const instance = spec.components.schemas.Instance;
	assert.ok(instance.required.includes('oidc_sign_in'), 'Instance.oidc_sign_in is required');
	assert.equal(instance.properties.oidc_sign_in?.type, 'boolean');
});

// Story 2.1: the two read operations of the evidence ledger; the Kubernetes probes stay as they are.
test('the ledger entries, their verification and storage health are auditor reads, and the probes stay public', () => {
	const spec = contract();
	const resolve = (schema) => (schema?.$ref ? spec.components.schemas[schema.$ref.replace('#/components/schemas/', '')] : schema);
	const body = (operation) => resolve(operation?.responses?.['200']?.content?.['application/json']?.schema);
	for (const [path, id] of [['/api/v1/evidence/entries', 'listAuditEntries'], ['/api/v1/evidence/entries/{id}', 'getAuditEntry'], ['/api/v1/evidence/verification', 'getEvidenceVerification'], ['/api/v1/health', 'getHealth']]) {
		const item = spec.paths[path] ?? {};
		assert.deepEqual(Object.keys(item).filter((key) => METHODS.includes(key)), ['get'], `${path} has only GET: no API writes the ledger`);
		assert.equal(item.get.operationId, id, `GET ${path}`);
		assert.equal(item.get['x-armoury-role'], 'auditor', `${id}: every role reads it`);
		assert.ok(!isPublic(item.get), `${id} needs a session`);
		assert.equal(item.get.responses?.['401']?.content?.['application/json']?.schema?.$ref, '#/components/schemas/Error', `${id}: 401 envelope`);
	}

	const verification = body(spec.paths['/api/v1/evidence/verification'].get);
	assert.deepEqual(verification.properties.status.enum, ['intact', 'broken']);
	// Story 4.11: the entries that no signed checkpoint covers yet.
	assert.deepEqual([...verification.required].sort(), ['entries', 'status', 'uncovered_entries']);
	const broken = resolve(verification.properties.first_broken);
	assert.deepEqual(Object.keys(broken.properties).sort(), ['id', 'reason', 'seq']);
	const checkpoint = resolve(verification.properties.latest_checkpoint);
	// Story 5.5: `object_key` names the object that the offline command verifies.
	assert.deepEqual(Object.keys(checkpoint.properties).sort(), ['head_seq', 'id', 'made_at', 'object_key', 'seq']);
	assert.deepEqual([...checkpoint.required].sort(), ['head_seq', 'id', 'made_at', 'object_key', 'seq']);

	const health = body(spec.paths['/api/v1/health'].get);
	assert.deepEqual(health.properties.status.enum, ['ok', 'warning']);
	assert.deepEqual([...health.required].sort(), ['status', 'storage', 'warnings']);
	assert.deepEqual(Object.keys(resolve(resolve(health.properties.warnings).items).properties).sort(), ['code', 'message']);
	const storage = resolve(health.properties.storage);
	assert.deepEqual(Object.keys(storage.properties).sort(), ['capacity_bytes', 'database_bytes', 'history_bytes', 'ledger_bytes', 'note', 'used_percent']);
	assert.deepEqual([...storage.required].sort(), ['database_bytes', 'history_bytes', 'ledger_bytes']);

	// `healthz` and `readyz` are the liveness and readiness probes: public, and without sizes.
	assert.deepEqual(Object.keys(spec.components.schemas.Health.properties), ['status']);
	for (const path of ['/api/v1/healthz', '/api/v1/readyz']) assert.ok(isPublic(spec.paths[path].get), `${path} stays public`);
});

test('the generated policy table matches the contract', () => {
	const spec = contract();
	const expected = entries(spec).map(({ path, method, operation }) => ({
		method: method.toUpperCase(),
		path,
		operation_id: operation.operationId,
		role: operation['x-armoury-role'],
		public: isPublic(operation),
		role_setting: operation['x-armoury-role-setting'] ?? null,
		ci_token: operation['x-armoury-ci-token'] === true,
	}));
	const table = JSON.parse(readFileSync(join(REPO, POLICY_TABLE), 'utf8'));
	const byId = (left, right) => left.operation_id.localeCompare(right.operation_id);
	assert.deepEqual([...table].sort(byId), expected.sort(byId));
});

// Story 2.9 (ARCH14): an answer-bearing operation is tagged posture, software, exposure or reports.
const ANSWER_TAGS = ['posture', 'software', 'exposure', 'reports'];

// The answer-bearing operations whose 2xx JSON schema does not require `provenance` ($ref resolved).
function provenanceProblems(spec) {
	const resolve = (schema) => (schema?.$ref ? spec.components.schemas[schema.$ref.replace('#/components/schemas/', '')] : schema);
	const problems = [];
	for (const operation of operations(spec)) {
		if (!(operation.tags ?? []).some((tag) => ANSWER_TAGS.includes(tag))) continue;
		const answers = Object.entries(operation.responses ?? {}).filter(([status]) => status.startsWith('2'));
		if (answers.length === 0) problems.push(`${operation.operationId}: no 2xx answer`);
		for (const [status, answer] of answers) {
			const body = resolve(answer.content?.['application/json']?.schema);
			const provenance = resolve(body?.properties?.provenance);
			if (!body?.required?.includes('provenance') || !provenance) problems.push(`${operation.operationId} ${status}: provenance is not required`);
			else if (provenance !== spec.components.schemas.Provenance) problems.push(`${operation.operationId} ${status}: provenance is not the shared Provenance schema`);
		}
	}
	return problems;
}

test('every answer-bearing operation declares the shared provenance block', () => {
	const spec = contract();
	assert.equal(spec.paths['/api/v1/posture']?.get?.operationId, 'getPosture');
	assert.equal(spec.paths['/api/v1/posture'].get['x-armoury-role'], 'auditor');
	assert.deepEqual(provenanceProblems(spec), []);
	assert.deepEqual([...spec.components.schemas.Provenance.required].sort(), ['caveats', 'coverage', 'freshness', 'sources']);

	// The check fails on an answer without provenance, on one whose provenance is optional, and on an inline copy.
	const broken = structuredClone(spec);
	broken.components.schemas.Posture.required = broken.components.schemas.Posture.required.filter((name) => name !== 'provenance');
	broken.paths['/api/v1/software'] = {
		get: { operationId: 'listSoftware', tags: ['software'], responses: { 200: { content: { 'application/json': { schema: { type: 'object', properties: {} } } } } } }
	};
	broken.paths['/api/v1/exposure'] = {
		get: {
			operationId: 'getExposure',
			tags: ['exposure'],
			responses: { 200: { content: { 'application/json': { schema: { type: 'object', required: ['provenance'], properties: { provenance: { type: 'object' } } } } } } }
		}
	};
	const found = provenanceProblems(broken);
	assert.equal(found.length, 3, found.join('\n'));
	assert.match(found.join('\n'), /getExposure 200: provenance is not the shared Provenance schema/);
});

// Story 2.3 AC 1 and Story 2.4 AC 9: Syft and Grype run only in the control plane with one fleet
// configuration, so no write operation takes an SBOM, a file upload or a scan setting.
// NOTE: a story that adds an upload (Story 11.2) changes this rule on purpose, with its own guard.
const PIPELINE_INPUT = /sbom|syft|grype|scan|cyclonedx|spdx/i;
// Story 4.6: the signed offline feed bundle (feeds, never an SBOM or a scan setting), admin only.
const UPLOADS = { importFeedBundle: { type: 'application/octet-stream', role: 'admin' } };

function pipelineInputProblems(spec) {
	const deref = (node) => {
		let current = node;
		while (current?.$ref) current = current.$ref.replace('#/components/', '').split('/').reduce((at, key) => at?.[key], spec.components);
		return current ?? {};
	};
	const names = (schema, depth = 0) => {
		const node = deref(schema);
		if (depth > 8) return [];
		const nested = [node.items, node.additionalProperties, ...(node.allOf ?? []), ...(node.oneOf ?? []), ...(node.anyOf ?? [])].filter((each) => typeof each === 'object' && each !== null);
		return [...Object.entries(node.properties ?? {}).flatMap(([name, property]) => [name, ...names(property, depth + 1)]), ...nested.flatMap((each) => names(each, depth + 1))];
	};
	const problems = [];
	for (const { path, operation } of entries(spec).filter((entry) => entry.method !== 'get')) {
		const id = operation.operationId;
		const content = deref(operation.requestBody).content ?? {};
		const upload = UPLOADS[id];
		const allowed = (type) => type === 'application/json' || (type === upload?.type && operation['x-armoury-role'] === upload.role);
		for (const type of Object.keys(content).filter((type) => !allowed(type))) problems.push(`${id}: request body ${type}`);
		const parameters = [...(spec.paths[path].parameters ?? []), ...(operation.parameters ?? [])].map((parameter) => deref(parameter).name);
		const fields = Object.values(content).flatMap((body) => names(body.schema));
		for (const name of [...parameters, ...fields].filter((name) => PIPELINE_INPUT.test(name))) problems.push(`${id}: input ${name}`);
	}
	return problems;
}

test('no write operation takes an SBOM, a scan setting or an upload other than the feed bundle', () => {
	const spec = contract();
	assert.deepEqual(pipelineInputProblems(spec), []);

	// The rule fails for a body field, a nested field, a parameter and another content type.
	const body = (properties) => ({ content: { 'application/json': { schema: { type: 'object', properties } } } });
	const withCheck = (change) => {
		const copy = structuredClone(spec);
		change(copy.paths['/api/v1/artifacts/{id}/checks'].post);
		return pipelineInputProblems(copy);
	};
	assert.deepEqual(withCheck((check) => (check.requestBody = body({ sbom: { type: 'string' } }))), ['checkArtifact: input sbom']);
	assert.deepEqual(withCheck((check) => (check.requestBody = body({ options: { type: 'object', properties: { grype_config: { type: 'string' } } } }))), ['checkArtifact: input grype_config']);
	assert.deepEqual(withCheck((check) => (check.parameters = [...(check.parameters ?? []), { name: 'scan_severity', in: 'query' }])), ['checkArtifact: input scan_severity']);
	assert.deepEqual(withCheck((check) => (check.requestBody = { content: { 'multipart/form-data': { schema: { type: 'object' } } } })), ['checkArtifact: request body multipart/form-data']);
	const octets = { content: { 'application/octet-stream': { schema: { type: 'string', format: 'binary' } } } };
	assert.deepEqual(withCheck((check) => (check.requestBody = octets)), ['checkArtifact: request body application/octet-stream']);

	// The bundle upload stays octet-stream only and admin only.
	const withImport = (change) => {
		const copy = structuredClone(spec);
		change(copy.paths['/api/v1/feed-bundles'].post);
		return pipelineInputProblems(copy);
	};
	assert.deepEqual(withImport((upload) => (upload['x-armoury-role'] = 'analyst')), ['importFeedBundle: request body application/octet-stream']);
	assert.deepEqual(withImport((upload) => (upload.requestBody = { content: { 'multipart/form-data': { schema: { type: 'object' } } } })), ['importFeedBundle: request body multipart/form-data']);
});

