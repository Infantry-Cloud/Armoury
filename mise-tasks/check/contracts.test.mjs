// AR L13/R23: `check:contracts` skips drafts, passes valid contracts and fails, naming the spec, on an invalid one.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const CONTRACTS = fileURLToPath(new URL('./contracts', import.meta.url));
const VALIDATOR = fileURLToPath(new URL('../../_bmad/custom/scripts/validate_story_contract.py', import.meta.url));
const ZERO = `sha256:${'0'.repeat(64)}`;

// A minimal untracked micro-contract (SPEC-*) with one manual VAL, so no locked test is needed.
function spec(name, { status, approval, intent = 'A fixture contract for the check:contracts test.' }) {
	const approved = approval === 'approved';
	return `---
title: 'Fixture ${name}'
status: '${status}'
---

## Acceptance Contract

- Contract ID: SPEC-fixture-${name}
- Revision: 1
- Risk: low

### Intent

${intent}

### Scope

- In scope: nothing.
- Out of scope: everything.

### Sources

- [Source: README.md#Overview]

### Assumptions and Dependencies

- None.

### Acceptance Criteria

- AC-1 [P0]: Given the fixture, when it is read, then it parses.

### Validation Design

| VAL ID | Covers | Method | Level | Planned check or procedure | Expected evidence | Owner | Manual reason |
| --- | --- | --- | --- | --- | --- | --- | --- |
| VAL-1 | AC-1 | manual | inspection | Read the fixture | A note | Test Architect | Fixture only |

### Open Questions

- None.

### Change Control

After approval, any change creates a new revision.

## Contract Approval

- Status: ${approval}
- Approved by: ${approved ? 'Daniel' : 'pending'}
- Validation approved by: ${approved ? 'Daniel' : 'pending'}
- Approved at: ${approved ? '2026-12-01T00:00:00Z' : 'pending'}
- Contract digest: ${approved ? ZERO : 'pending'}
- Validation artifacts: ${approved ? `specs/${name}.md` : 'pending'}

### Locked Tests

- None.

## Delivery Evidence

### Validation Results

| VAL ID | Result | Evidence | Build or run |
| --- | --- | --- | --- |

### Exceptions

| VAL ID | Reason | Owner | Expires |
| --- | --- | --- | --- |

### Review Record

- Reviewed by: pending
- Review session: pending
- Reviewed at: pending
`;
}

// Writes the spec; an approved one gets the validator's real digest of its contract.
function write(root, name, options) {
	const file = join(root, 'specs', `${name}.md`);
	writeFileSync(file, spec(name, options));
	if (options.approval === 'approved') {
		const digest = spawnSync('python3', [VALIDATOR, 'digest', file], { encoding: 'utf8' }).stdout.trim();
		assert.match(digest, /^sha256:[0-9a-f]{64}$/);
		writeFileSync(file, spec(name, options).replace(ZERO, digest));
	}
	return file;
}

function check(root) {
	const result = spawnSync(CONTRACTS, [root], { encoding: 'utf8' });
	return { status: result.status, output: `${result.stdout}${result.stderr}` };
}

test('AR L13 check:contracts skips drafts, passes valid contracts and fails on an invalid one', (t) => {
	const root = mkdtempSync(join(tmpdir(), 'check-contracts-'));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	mkdirSync(join(root, '_bmad'));
	mkdirSync(join(root, 'specs'));

	write(root, 'draft', { status: 'draft', approval: 'draft' });
	const drafts = check(root);
	assert.equal(drafts.status, 0, drafts.output);
	assert.match(drafts.output, /contracts: SKIPPED specs\/draft\.md \(draft\)/);

	write(root, 'approved', { status: 'ready-for-dev', approval: 'approved' });
	const valid = check(root);
	assert.equal(valid.status, 0, valid.output);
	assert.match(valid.output, /contracts: VALID specs\/approved\.md \(approved\)/);

	// An edit after approval changes the digest.
	const file = join(root, 'specs', 'approved.md');
	writeFileSync(file, spec('approved', { status: 'ready-for-dev', approval: 'approved', intent: 'A changed intent.' }).replace(ZERO, `sha256:${'1'.repeat(64)}`));
	const edited = check(root);
	assert.equal(edited.status, 1, edited.output);
	assert.match(edited.output, /contracts: INVALID specs\/approved\.md \(approved\)/);
	assert.match(edited.output, /digest does not match/);
	assert.match(edited.output, /1 contract\(s\) invalid/);

	// A done spec is checked as delivered, so missing evidence fails.
	rmSync(file);
	write(root, 'done', { status: 'done', approval: 'approved' });
	const delivered = check(root);
	assert.equal(delivered.status, 1, delivered.output);
	assert.match(delivered.output, /contracts: INVALID specs\/done\.md \(delivered\)/);
	assert.match(delivered.output, /VAL-1 has no delivery evidence/);
});
