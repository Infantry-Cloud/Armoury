// AR R22/SD-15: `ci:ruleset` fails when the main ruleset on GitHub differs from .github/rulesets/main.json.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const TASK = fileURLToPath(new URL('./ruleset', import.meta.url));
const EXPECTED = JSON.parse(readFileSync(fileURLToPath(new URL('../../.github/rulesets/main.json', import.meta.url)), 'utf8'));
const clone = (value) => JSON.parse(JSON.stringify(value));

// A fake GitHub API that serves one ruleset (id 7) under the list and get endpoints.
async function check(root, ruleset, queries) {
	const server = createServer((request, response) => {
		queries.push({ url: request.url, auth: request.headers.authorization });
		response.setHeader('content-type', 'application/json');
		if (request.url.startsWith('/repos/Infantry-Cloud/Armoury/rulesets?')) {
			response.end(JSON.stringify(ruleset ? [{ id: 7, name: ruleset.name, enforcement: ruleset.enforcement }] : []));
		} else if (request.url === '/repos/Infantry-Cloud/Armoury/rulesets/7' && ruleset) {
			response.end(JSON.stringify({ id: 7, source_type: 'Repository', ...ruleset }));
		} else {
			response.statusCode = 404;
			response.end('{}');
		}
	});
	await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
	const env = { ...process.env, GITHUB_API_URL: `http://127.0.0.1:${server.address().port}`, GITHUB_REPOSITORY: 'Infantry-Cloud/Armoury', GITHUB_TOKEN: 'token-probe' };
	const child = spawn(TASK, [root], { env, stdio: ['ignore', 'pipe', 'pipe'] });
	let output = '';
	child.stdout.on('data', (chunk) => (output += chunk));
	child.stderr.on('data', (chunk) => (output += chunk));
	const status = await new Promise((resolve) => {
		child.on('error', (error) => resolve(`spawn failed: ${error.code}`));
		child.on('close', resolve);
	});
	server.close();
	return { status, output };
}

test('SD-15 ci:ruleset fails when the main ruleset on GitHub drifts from the committed copy', async (t) => {
	const root = mkdtempSync(join(tmpdir(), 'ci-ruleset-'));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	mkdirSync(join(root, '.github', 'rulesets'), { recursive: true });
	writeFileSync(join(root, '.github', 'rulesets', 'main.json'), JSON.stringify(EXPECTED));

	const queries = [];
	const same = await check(root, clone(EXPECTED), queries);
	assert.equal(same.status, 0, same.output);
	assert.match(same.output, /matches \.github\/rulesets\/main\.json/);
	assert.equal(queries[0].auth, 'Bearer token-probe');

	const reordered = clone(EXPECTED);
	reordered.rules.reverse();
	assert.equal((await check(root, reordered, [])).status, 0, 'rule order alone is not drift');

	const hidden = clone(EXPECTED);
	delete hidden.bypass_actors;
	const notVisible = await check(root, hidden, []);
	assert.equal(notVisible.status, 0, notVisible.output);
	assert.match(notVisible.output, /::warning.*bypass_actors/);

	const disabled = { ...clone(EXPECTED), enforcement: 'disabled' };
	const noGate = clone(EXPECTED);
	noGate.rules = noGate.rules.filter((rule) => rule.type !== 'required_status_checks');
	const bypass = { ...clone(EXPECTED), bypass_actors: [{ actor_id: 5, actor_type: 'RepositoryRole', bypass_mode: 'always' }] };
	const observed = {
		disabled: await check(root, disabled, []),
		noGate: await check(root, noGate, []),
		bypass: await check(root, bypass, []),
		deleted: await check(root, null, []),
	};
	assert.deepEqual(
		Object.fromEntries(Object.entries(observed).map(([name, run]) => [name, run.status])),
		{ disabled: 1, noGate: 1, bypass: 1, deleted: 1 },
	);
	assert.match(observed.disabled.output, /enforcement/);
	assert.match(observed.noGate.output, /rules/);
	assert.match(observed.bypass.output, /bypass_actors/);
	assert.match(observed.deleted.output, /found 0 rulesets named "main: require ci-gate"/);
});
