// AC-11/AC-14: `ci:publish` waits for green ci-gate, codeql, cluster and e2e check runs, then copies both images to GHCR and checks their digests.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const PUBLISH = fileURLToPath(new URL('./publish', import.meta.url));
const SHA = 'c'.repeat(40);
const BUILT = `sha256:${'a'.repeat(64)}`;
const OTHER = `sha256:${'f'.repeat(64)}`;
const CHECK = (status, conclusion = null) => ({ id: 7, status, conclusion });
const GREEN = [CHECK('completed', 'success')];

// Shims record `tool<TAB>OKTETO_CONTEXT<TAB>args`; crane digest prints $PUBLISH_DIGEST.
const SHIMS = {
	okteto: `case "$1 $2" in "registrytoken get") cat >/dev/null; echo '{"Username":"u","Secret":"s"}' ;; esac`,
	crane: `case "$1" in digest) echo "$PUBLISH_DIGEST" ;; auth) cat >/dev/null ;; esac`,
};

function shimBin(dir) {
	const bin = join(dir, 'bin');
	mkdirSync(bin);
	for (const [tool, body] of Object.entries(SHIMS)) {
		const shim = join(bin, tool);
		writeFileSync(shim, `#!/bin/sh\nprintf '%s\\t%s\\t%s\\n' ${tool} "\${OKTETO_CONTEXT:-}" "$*" >> "$PUBLISH_CALLS"\n${body}\nexit 0\n`);
		chmodSync(shim, 0o755);
	}
	return bin;
}

// A fake GitHub API: each check-runs query gets the next entry of its check name's list (the last repeats).
// The ci.yml runs list stays empty, as GitHub's head_sha filter did for 1cb05966 (2026-12-02).
async function fakeApi(checks, queries) {
	const server = createServer((request, response) => {
		queries.push({ url: request.url, auth: request.headers.authorization });
		response.setHeader('content-type', 'application/json');
		if (!request.url.includes('/check-runs')) {
			response.end(JSON.stringify({ total_count: 0, workflow_runs: [] }));
			return;
		}
		const list = checks[new URL(request.url, 'http://x').searchParams.get('check_name')] ?? [];
		const check = list.length > 1 ? list.shift() : list[0];
		response.end(JSON.stringify({ total_count: check ? 1 : 0, check_runs: check ? [check] : [] }));
	});
	await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
	return server;
}

async function publish(dir, gate, digest, codeql = GREEN, e2e = GREEN) {
	const queries = [];
	const server = await fakeApi({ 'ci-gate': [...gate], codeql: [...codeql], cluster: GREEN, e2e: [...e2e] }, queries);
	const calls = join(mkdtempSync(join(dir, 'case-')), 'calls.log');
	const env = {
		...process.env,
		PATH: `${join(dir, 'bin')}${delimiter}${process.env.PATH}`,
		PUBLISH_CALLS: calls,
		PUBLISH_DIGEST: digest,
		ARMOURY_OKTETO_CONTEXT: 'okteto-probe',
		ARMOURY_CONTROL_PLANE_IMAGE: `registry.invalid/ns/armoury-control-plane@${BUILT}`,
		ARMOURY_AGENT_IMAGE: `registry.invalid/ns/armoury-agent@${BUILT}`,
		ARMOURY_CI_POLL_SECONDS: '0.05',
		ARMOURY_CI_WAIT_MINUTES: '0.005',
		GITHUB_API_URL: `http://127.0.0.1:${server.address().port}`,
		GITHUB_REF: 'refs/heads/main',
		GITHUB_REPOSITORY: 'Infantry-Cloud/Armoury',
		GITHUB_REPOSITORY_OWNER: 'Infantry-Cloud',
		GITHUB_SHA: SHA,
		GITHUB_TOKEN: 'token-probe',
	};
	const child = spawn(PUBLISH, [], { env, stdio: ['ignore', 'pipe', 'pipe'] });
	let output = '';
	child.stdout.on('data', (chunk) => (output += chunk));
	child.stderr.on('data', (chunk) => (output += chunk));
	const status = await new Promise((resolve) => child.on('close', resolve));
	server.close();
	const recorded = existsSync(calls) ? readFileSync(calls, 'utf8').split('\n').filter(Boolean) : [];
	const parsed = recorded.map((line) => line.split('\t'));
	return {
		status,
		output,
		queries,
		copies: parsed.filter(([tool, , args]) => tool === 'crane' && args.startsWith('copy ')).map(([, , args]) => args),
		tokenContexts: parsed.filter(([tool, , args]) => tool === 'okteto' && args.startsWith('registrytoken')).map(([, context]) => context),
	};
}

test('AC-11 ci:publish copies to GHCR only after green check runs of each required job and checks each digest', async (t) => {
	const dir = mkdtempSync(join(tmpdir(), 'ci-publish-'));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	shimBin(dir);

	const green = await publish(dir, [CHECK('in_progress'), CHECK('completed', 'success')], BUILT);
	assert.equal(green.status, 0, green.output);
	assert.deepEqual(green.copies, [
		`copy registry.invalid/ns/armoury-control-plane@${BUILT} ghcr.io/infantry-cloud/armoury-control-plane:sha-${SHA}`,
		`copy registry.invalid/ns/armoury-agent@${BUILT} ghcr.io/infantry-cloud/armoury-agent:sha-${SHA}`,
	]);
	assert.deepEqual(green.tokenContexts, ['okteto-probe'], 'registrytoken runs in the explicit Okteto context');
	assert.ok(green.queries.length >= 2, 'it waits while ci-gate is in progress');
	assert.match(green.queries[0].url, new RegExp(`/repos/Infantry-Cloud/Armoury/commits/${SHA}/check-runs\\?check_name=ci-gate&app_id=15368`));
	assert.equal(green.queries[0].auth, 'Bearer token-probe');
	const names = new Set(green.queries.map(({ url }) => new URL(url, 'http://x').searchParams.get('check_name')));
	assert.deepEqual([...names], ['ci-gate', 'codeql', 'cluster', 'e2e']);

	const observed = {
		redCi: await publish(dir, [CHECK('completed', 'failure')], BUILT),
		noCiRun: await publish(dir, [], BUILT),
		redCodeql: await publish(dir, GREEN, BUILT, [CHECK('completed', 'failure')]),
		noCodeqlRun: await publish(dir, GREEN, BUILT, []),
		skippedE2e: await publish(dir, GREEN, BUILT, GREEN, [CHECK('completed', 'skipped')]),
		digestMismatch: await publish(dir, GREEN, OTHER),
	};
	assert.deepEqual(
		Object.fromEntries(Object.entries(observed).map(([name, run]) => [name, { failed: run.status !== 0, copies: run.copies.length }])),
		{
			redCi: { failed: true, copies: 0 },
			noCiRun: { failed: true, copies: 0 },
			redCodeql: { failed: true, copies: 0 },
			noCodeqlRun: { failed: true, copies: 0 },
			skippedE2e: { failed: true, copies: 0 },
			digestMismatch: { failed: true, copies: 1 },
		},
	);
	assert.match(observed.digestMismatch.output, /has digest sha256:f+, expected sha256:a+/);
});
