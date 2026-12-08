# Sprint Change Proposal 2026-12-08: signed ledger checkpoints move to Epic 4

- Status: approved by Daniel, 2026-12-08 (scope: moderate; one answer for the batch).
- Trigger: Epic 2 trace (`_bmad-output/test-artifacts/traceability/epic-2-trace.md`, "For Daniel") and
  DW-72. Daniel, 2026-12-08: the ledger must also detect a change by a database superuser, and sooner
  than Epic 9. He chose option B: move Story 9.6 to directly after Story 4.5 and add the removed-tail
  criterion.
- Mode: batch. One approval covers the changes in section 4.
- Scope: moderate. One story moves from Epic 9 to Epic 4 and gains criteria; four other stories and
  the architecture change wording. No code changes with this proposal.

## 1. Issue summary

NFR11 says that the evidence store is tamper-evident: recorded scans, feed versions and decisions
"cannot be silently edited or deleted". Story 2.1 built the hash chain. Its tests show that the
application login and the owner login cannot change a ledger row, and that verification reports an
edited or removed entry.

Two changes by a database superuser are not detected today:

1. **A removed tail.** The superuser deletes the newest entries. Verification reports `intact` with
   fewer entries, because nothing records where the chain must end (DW-72).
2. **A full recompute.** The superuser rewrites entries and computes every later hash again. The hash
   has no key, so the new chain verifies.

The plan closes case 2 in Story 9.6 (signed checkpoints), eight epics after the ledger. No criterion
closes case 1. Every epic from 3 to 8 writes evidence into the ledger before that story.

One fact about case 1 matters for the design. A checkpoint is itself a ledger entry. A superuser who
removes the tail also removes the newest checkpoints, and the shorter chain still verifies against
the checkpoints that stay. So the newest signed checkpoint must also be kept outside the database.

## 2. Impact analysis

| Area | Impact |
| --- | --- |
| Epic 4 | Gains Story 4.11 (signed ledger checkpoints), built directly after Story 4.5. It is high risk: ATDD, Code Review and the TEA test review apply. |
| Epic 9 | Loses Story 9.6. Stories 9.7 to 9.9 keep their numbers (numbers are never used again). Story 9.4 no longer sets up the signing key. |
| Story 5.5 | Shows the checkpoint status in Reports → Audit trail. Checkpoints exist before Epic 5, so the story no longer waits for Epic 9. |
| Story 8.3 | Its metric list gains the checkpoint age and signing failures. |
| Stories 9.7, 9.9 | Their references change from Story 9.6 to Story 4.11. No criterion changes. |
| PRD | No change. NFR11 is delivered sooner. |
| Architecture | Retention item 2 and the Signing paragraph gain three rules: the newest checkpoint is also kept outside the database, verification trusts only keys from outside the database, and the limits are stated. |
| UX | No change. Reports → Audit trail is still not drawn (EXPERIENCE Open item 36). |
| Code | None now. Story 4.11 extends `evidence/` and `signing/`. |
| Sprint status | `4-11-signed-ledger-checkpoints` after `4-5-...`; `9-6-signed-ledger-checkpoints` is removed. |
| Loop | `.pi/extensions/bmad-flow/flow.json` lists `4.11` as high risk. |
| Linear | INF-85 keeps its key `story:9:9.6` and moves to Epic 4 (INF-16) and its milestone, through Reconcile. |
| Deferred work | DW-72: the removed-tail part moves to Story 4.11. The archive anchor part stays with Story 9.7. |

Dependencies of the moved story:

- **Signing module.** Story 4.5 creates it, with cosign in the image. That is why the story goes
  directly after Story 4.5.
- **The control-plane signing key.** Story 9.4 sets it up today (the operator key from a Secret, or a
  key generated at first start). Story 4.11 needs it first, so that part moves with the story.
  Story 9.4 keeps pack signing, the Settings view and the `keyless` mode.
- **Reports → Audit trail.** It does not exist before Story 5.5. Story 4.11 reports the checkpoint in
  `GET /api/v1/evidence/verification`; Story 5.5 shows it.
- **`/metrics`.** It does not exist before Story 8.3. Story 4.11 reports a failure as a health signal.

## 3. Approach

Direct adjustment: move one story and change wording. No rollback and no change to the MVP scope.

- **Effort:** one high-risk story more in Epic 4, one less in Epic 9. The work is the same, plus the
  copy outside the database and the removed-tail tests.
- **Risk:** low for the plan. The story has an open question (a database restore, section 4.1,
  criterion 1) that Daniel decides when the story is planned.
- **Timeline:** superuser detection arrives in Epic 4, not in Epic 9.

Limits that stay after Story 4.11 (the story states them in the chart README):

- A change to entries that are newer than the latest checkpoint is not detected until the next
  checkpoint. The interval (default: daily) sets that window.
- A person who controls the database, the object store and the signing key can forge a checkpoint.
  Only a log outside the cluster covers that case: Story 9.9 (Rekor), which stays optional in Epic 9.

Options that were not chosen: (A) keep the plan, with no detection before Epic 9; (C) a keyed-hash
seal now, which Story 9.6 would replace later (rework on a high-risk capability).

## 4. Changes

### 4.1 `epics.md`: new Story 4.11, placed directly after Story 4.5

```markdown
### Story 4.11: Signed ledger checkpoints

Moved from Story 9.6 (sprint-change-proposal-2026-12-08-ledger-checkpoints.md). Built directly after
Story 4.5. High risk (tamper evidence, signing).

As a compliance lead,
I want the evidence ledger sealed at regular intervals by a signature, with the newest seal kept outside the database,
So that even a database administrator cannot rewrite history or remove its newest entries without detection.

**Acceptance Criteria:**

**Given** the open questions of this story (how an operator records a database restore, which looks the same as a removed tail; where the newest checkpoint is kept outside the database; which public keys verification trusts after a key rotation)
**When** this story is planned
**Then** the decisions are recorded in `architecture.md` (Retention) and approved by the user before implementation.

**Given** the checkpoint interval setting
**When** no value is set
**Then** a checkpoint is made daily; an admin can set another interval in Helm values (ARCH30, PROC2).

**Given** the `signing` module from Story 4.5
**When** the control plane starts
**Then** it uses the operator key from the configured Secret, or generates a key on first start and stores it in a named Secret in its own namespace when none was supplied (ARCH18, `key` mode; Story 9.4 adds `keyless`)
**And** each public key in use is appended to the ledger, so older checkpoints stay verifiable after rotation
**And** the private key never appears in the database, in API responses or in logs, proven by a test.

**Given** the interval elapses
**When** the checkpoint job runs
**Then** it appends a checkpoint entry with the chain head hash, entry count and covered time range, signed by the `signing` module with that key (NFR11, ARCH18, ARCH30)
**And** the same signed checkpoint is written outside the database and is never overwritten there
**And** a signing failure leaves the previous checkpoint in force, is reported as a health signal (Story 8.3 adds the `/metrics` value), and is retried; no unsigned checkpoint is ever written.

**Given** chain verification (Story 2.1)
**When** it runs
**Then** it also verifies every checkpoint signature and that each checkpoint matches the chain at its position, and it trusts only public keys that it reads from outside the database
**And** a test that rewrites and fully recomputes the chain as a superuser makes verification fail at the first checkpoint after the change
**And** a test that removes the newest entries as a superuser, the newest checkpoint entries included, makes verification report that the ledger ends before the newest checkpoint kept outside the database
**And** a test that appends, as a superuser, a checkpoint signed with another key and that key's public key makes verification refuse that checkpoint.

**Given** a ledger with checkpoints
**When** `GET /api/v1/evidence/verification` responds
**Then** it names the latest signed checkpoint, its time and the number of newer entries that no checkpoint covers yet
**And** the chart README gives the offline verification command for a checkpoint and states the limits: a change to entries newer than the latest checkpoint is not detected until the next checkpoint, and a person who controls the database, the object store and the signing key is covered only by Rekor anchoring (Story 9.9).
```

### 4.2 `epics.md`: Story 9.6 is removed from Epic 9

OLD: the whole section `### Story 9.6: Signed ledger checkpoints`.

NEW: no section. One line under the Epic 9 heading: "Story 9.6 (signed ledger checkpoints) moved to
Epic 4 as Story 4.11 on 2026-12-08; Stories 9.7 to 9.9 keep their numbers."

Three of its four criteria are in Story 4.11. The fourth (Reports → Audit trail) goes to Story 5.5.

### 4.3 `epics.md`: Story 9.4 (Sign evidence packs)

OLD (first criterion):

> **Given** the `signing` module from Story 4.5 **When** a pack is generated **Then** this story extends it to sign the pack manifest in the configured signing mode — `key` by default, with the operator key from the configured Secret, or a key the control plane generated on first start and stored in a named Secret when none was supplied (FR25, ARCH18) **And** Settings → Signals shows the signing public key in use, and each public key is appended to the ledger so older packs stay verifiable after rotation.

NEW:

> **Given** the `signing` module from Story 4.5 and the control-plane signing key from Story 4.11 **When** a pack is generated **Then** this story extends the module to sign the pack manifest in the configured signing mode — `key` by default, with the key that Story 4.11 set up (FR25, ARCH18) **And** Settings → Signals shows the signing public key in use; the public keys that Story 4.11 appends to the ledger keep older packs verifiable after rotation.

ADD to the `keyless` criterion:

> **And** from then on ledger checkpoints are signed in the configured mode too, and verification accepts the checkpoints of both modes.

Rationale: the key setup must exist before the first checkpoint. `keyless` stays in Epic 9.

### 4.4 `epics.md`: Story 5.5 (audit trail)

OLD: "…the layout and wording of the broken-chain state are set by UX before Build (O16); Stories 9.6 and 9.9 add the checkpoint and anchoring status to the same group."

NEW: "…the layout and wording of the broken-chain state are set by UX before Build (O16)
**And** it shows the latest signed checkpoint, its time and the number of newer entries that no checkpoint covers yet (Story 4.11), and gives a copyable offline verification command for checkpoints; Story 9.9 adds the anchoring status to the same group."

### 4.5 `epics.md`: smaller edits

| Place | OLD | NEW |
| --- | --- | --- |
| Story 4.5, signing module clause | "(…used for bundles here; Story 9.4 extends it to packs and checkpoints)" | "(…used for bundles here; Story 4.11 uses it for ledger checkpoints and Story 9.4 extends it to packs)" |
| Story 8.3, metric list | "…ledger chain status, disk headroom and ledger and history partition runway in days (Story 2.1)" | "…ledger chain status, the age of the latest signed checkpoint and checkpoint signing failures (Story 4.11), disk headroom and ledger and history partition runway in days (Story 2.1)" |
| Story 9.7, archive criterion | "covered by a signed checkpoint" | "covered by a signed checkpoint (Story 4.11)" |
| Story 9.9, anchoring criterion | "a checkpoint is signed (Story 9.6)" | "a checkpoint is signed (Story 4.11)" |
| NFR placement | "NFR11 E2 (ledger, history tables), E5 (superseding decisions), E9 (sealed packs)" | "NFR11 E2 (ledger, history tables), E4 (signed ledger checkpoints), E5 (superseding decisions), E9 (sealed packs)" |
| Epic 4 summary | (ends) "…both connected or air-gapped." | adds "The evidence ledger is sealed by signed checkpoints, so a database administrator's rewrite or removed tail is detected." |
| Epic 4, covered | "…NFR4, NFR5, NFR12; ARCH6, ARCH19–21, …" | "…NFR4, NFR5, NFR11 (signed ledger checkpoints), NFR12; ARCH6, ARCH18 (`key` mode), ARCH19–21, ARCH30 (checkpoints), …" |
| Epic 5, covered | "UX-DR27 (Audit trail group, per-item tabs)" | "UX-DR27 (Audit trail group with the checkpoint status, per-item tabs)" |
| Epic 9, covered | "ARCH30 (signed checkpoints and archive) … UX-DR27 (Audit reports; checkpoint and anchoring status in the Audit trail group)" | "ARCH30 (archive) … UX-DR27 (Audit reports; anchoring status in the Audit trail group)" |

### 4.6 `architecture.md`

Retention (ARCH30), item 2. OLD:

> At a configurable interval (default daily), a checkpoint entry records the chain head hash, entry count and covered time range, signed in the configured signing mode. Signed checkpoints also detect a full-chain recompute by a database superuser.

NEW:

> At a configurable interval (default daily), a checkpoint entry records the chain head hash, entry count and covered time range, signed in the configured signing mode (Story 4.11, amended 2026-12-08). Signed checkpoints detect a full-chain recompute by a database superuser. Each signed checkpoint is also written outside the database and never overwritten there, so verification also detects a removed tail: the ledger must hold the entry that the newest outside checkpoint names. Verification trusts only public keys that it reads from outside the database. Limits: a change to entries newer than the latest checkpoint is not detected until the next checkpoint, and a person who controls the database, the object store and the signing key is covered only by Rekor anchoring (item 8).

Signing paragraph and the "two distinct roles" line: "created by Story 4.5 (bundles) and extended by
Story 9.4 (packs, checkpoints)" becomes "created by Story 4.5 (bundles), used by Story 4.11 (ledger
checkpoints, with the control-plane key in `key` mode) and extended by Story 9.4 (packs, `keyless`)".

The mirror of ARCH30 in the `epics.md` requirements list gets the same sentence.

### 4.7 Other files

- `sprint-status.yaml`: add `4-11-signed-ledger-checkpoints: backlog` directly after
  `4-5-offline-feed-bundle-format-and-creation`; remove `9-6-signed-ledger-checkpoints`.
- `.pi/extensions/bmad-flow/flow.json`: `highRiskStories` gains `"4.11"`.
- `story-lifecycle.md`, "High-risk stories": the known list gains 4.11 (signed ledger checkpoints).
- `deferred-work.md`, DW-72: owner "Story 4.11 (the removed tail and the chain head) and Story 9.7
  (the anchor after an archive)".
- `epic-2-trace.md` is not changed: it is the record of the trace on 2026-12-08.

## 5. Handoff

- **Scope class:** moderate (backlog order and wording; no replan).
- **After approval, the agent:** applies sections 4.1 to 4.7, each group in its own jj change; runs
  Linear Reconcile (INF-85 moves to Epic 4 with a comment that names this proposal); runs
  `plan --check`; compiles no epic context (Epic 4 is not started).
- **Later, the loop:** builds Story 4.11 directly after Story 4.5 as a high-risk story.
- **Success:** Story 4.11's three superuser tests pass in CI, and `GET /api/v1/evidence/verification`
  names the latest checkpoint.

## Checklist record

| Item | Status | Note |
| --- | --- | --- |
| 1.1 Triggering story | [x] | Story 2.1 (ledger), found by the Epic 2 trace; DW-72. |
| 1.2 Core problem | [x] | A requirement gap: NFR11 against a superuser has no early story, and the removed-tail case has no criterion. |
| 1.3 Evidence | [x] | `control-plane/src/evidence/verify.rs` (no stored head, unkeyed hash); DW-72; Story 9.6 text. |
| 2.1 Current epic | [x] | Epic 2 is complete; no Epic 2 story changes. |
| 2.2 Epic-level changes | [x] | Epic 4 gains Story 4.11; Epic 9 loses Story 9.6. No epic is added, removed or renumbered. |
| 2.3 Later epics | [x] | Stories 5.5, 8.3, 9.4, 9.7 and 9.9 change wording. |
| 2.4 New or obsolete epics | [N/A] | None. |
| 2.5 Order and priority | [x] | Story 4.11 directly after Story 4.5; no forward dependency. |
| 3.1 PRD | [x] | No conflict; NFR11 unchanged. |
| 3.2 Architecture | [x] | Retention item 2 and Signing gain three rules (section 4.6). |
| 3.3 UX | [N/A] | Reports → Audit trail is not drawn yet (Open item 36). |
| 3.4 Other artifacts | [x] | Sprint status, `flow.json`, `story-lifecycle.md`, DW-72, Linear. |
| 4.1 Direct adjustment | [x] | Viable; effort low, risk low. Chosen. |
| 4.2 Rollback | [N/A] | Nothing to revert. |
| 4.3 MVP review | [N/A] | Scope is unchanged. |
| 4.4 Path | [x] | Direct adjustment (option B). |
| 5.1 to 5.5 Proposal parts | [x] | Sections 1 to 5. |
| 6.1, 6.2 Review | [x] | Each OLD text was read in the current files on 2026-12-08. |
| 6.3 Approval | [x] | Daniel, 2026-12-08. |
| 6.4 Sprint status | [x] | `4-11-signed-ledger-checkpoints` added after `4-5-...`; `9-6-...` removed (2026-12-08). |
| 6.5 Handoff | [x] | Applied on 2026-12-08: `epics.md`, `architecture.md`, sprint status, `flow.json`, `story-lifecycle.md`, DW-72; Linear Reconcile done (`plan --check` exit 0). |

## Applied (2026-12-08)

- The edits are local changes and are not pushed; the next `develop` push carries them.
- One addition to section 4.5: the `## Epic 4` paragraph of `epics.md` also names Story 4.11, so that the Linear block of Epic 4 follows its source.
- Linear: INF-85 is now "Story 4.11: Signed ledger checkpoints" under Epic 4 (INF-16) and its milestone, blocked by INF-54; it no longer waits for INF-84. INF-83 (Story 9.4) and INF-62 (Story 5.5) are blocked by INF-85. The managed blocks of INF-16, INF-21, INF-54, INF-62, INF-78, INF-83, INF-85, INF-86 and INF-100 were refreshed. `changed` notes: INF-85, INF-83, INF-62, INF-16, INF-21.
- Parked for Daniel, not caused by this change: `status-ahead` on Epic 2 (Linear In Review, local `in-progress`; the lifecycle sets In Review at the epic end) and `restore-block` on six Story 1.1 task issues (INF-101 and five more; baselines of 2026-11-08).
