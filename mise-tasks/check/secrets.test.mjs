// AR L11: `check/secrets` fails on a secret in the working copy, names the file, and honours the reasoned allowlist.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const SECRETS = fileURLToPath(new URL('./secrets', import.meta.url));
const CONFIG = fileURLToPath(new URL('../../.gitleaks.toml', import.meta.url));
// Built at run time, so this file never holds a token-shaped literal.
const token = () => `gh${'p'}_${randomBytes(27).toString('base64url').replace(/[-_]/g, 'x').slice(0, 36)}`;

function run(files) {
	const root = mkdtempSync(join(tmpdir(), 'secrets-'));
	copyFileSync(CONFIG, join(root, '.gitleaks.toml'));
	for (const [path, content] of Object.entries(files)) {
		mkdirSync(join(root, path, '..'), { recursive: true });
		writeFileSync(join(root, path), content);
	}
	const result = spawnSync(SECRETS, [root], { encoding: 'utf8', timeout: 60_000, env: { ...process.env, TMPDIR: root } });
	rmSync(root, { recursive: true, force: true });
	return { status: result.status, output: `${result.stdout}${result.stderr}` };
}

test('AR L11 secrets check fails on a token in a source file and skips build output', () => {
	const leak = run({ 'control-plane/src/config.rs': `//! Config.\nconst TOKEN: &str = "${token()}";\n` });
	assert.equal(leak.status, 1, leak.output);
	assert.match(leak.output, /control-plane\/src\/config\.rs/);

	const ignored = run({ 'target/debug/build.log': `token ${token()}\n`, 'web/src/app.ts': '// App.\nexport {};\n' });
	assert.equal(ignored.status, 0, ignored.output);
});
