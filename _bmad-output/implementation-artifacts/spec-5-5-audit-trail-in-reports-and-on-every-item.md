---
title: 'Story 5.5: Audit trail in Reports and on every item'
type: 'feature'
created: '2026-12-25'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '0fc1ec99b5ce3a03cc100010b95495aa433692aa'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/web/README.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The ledger holds every scan, feed version and decision, but a person can read it only for one piece of software, and only as a type, a name and a time. Reports is empty. Nobody sees in the app whether the chain is intact.

**Approach:** Add one read of the ledger (list with filters, one entry) and use it three times: Reports → Audit trail for the fleet, the Audit trail tab of Software and a new History tab on Findings. Reports also shows the chain verification, the latest signed checkpoint and the offline command. The layout and the broken-chain words are in `EXPERIENCE.md` Reports, "Audit trail, first version" (O16, decided in this plan).

## Acceptance Criteria (from epics.md, Story 5.5)

1. **Given** Reports (`/reports`), whose first group this story adds **When** the user opens **Audit trail** **Then** it lists the whole fleet's ledger entries newest first with type, subject (plain label with its technical ID small in mono), actor, time and tool/feed versions, 25 per page with cursor pagination and a pager total, and filters by type, subject and time window (D9, UX-DR27) **And** Reports shows only the groups that exist so far — Audit trail now; Exports arrive in Story 6.5 and Audit reports in Story 9.5 — and auditors see all of it.
2. **Given** a superseded entry **When** it renders **Then** both the original and the superseding entry are visible and linked; no edit or delete affordance exists anywhere (NFR11, UX-DR36).
3. **Given** the chain verification from Story 2.1 **When** Reports → Audit trail renders **Then** it shows the current verification result ("Chain intact — N entries, verified 4 min ago") or the first broken entry, named in plain words with a link to it; the layout and wording of the broken-chain state are set by UX before Build (O16) **And** it shows the latest signed checkpoint, its time and the number of newer entries that no checkpoint covers yet (Story 4.11), and gives a copyable offline verification command for checkpoints; Story 9.9 adds the anchoring status to the same group.
4. **Given** a piece of software, a finding or (from Story 9.5) an audit report **When** the user opens its Audit trail tab (Software, Reports) or History tab (Findings; not drawn — EXPERIENCE Open item 15) **Then** it lists that subject's entries newest first under "Entries are never edited or removed.", with a link that opens Reports → Audit trail filtered to that subject.

## Boundaries & Constraints

**Always:** Every read needs the auditor role. The order is `seq` descending. Each word of the UI comes from the catalogue; an entry type without words shows as recorded. "Chain intact" shows only for an `intact` answer. The focus and link rules of Story 5.10 hold for the new rows, tabs and links.

**Never:** No change to `evidence.append`, to the hash format, to the checks of `evidence/verify/` or to grants. No write endpoint for entries. No Export, no Exports or Audit reports group, no anchoring cell, no verification schedule, no "Generate audit report". No search by name in the subject filter: a person starts from the item or from an entry.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Page | more than 25 entries | 25 rows, `next_cursor`, total of the filters; no row twice or lost while entries arrive | Forged cursor: 400 `invalid_request` |
| Filters | type, subject kind or subject, `from`, `to` | All apply together; `from` inclusive, `to` exclusive; the web "To" day is whole, in the reader's zone | NUL, or `from` after `to`: 400 |
| Earlier key | A decision made on GHSA-x; the finding is now CVE-y | `subject=finding:<id of CVE-y>` also lists the entry of GHSA-x | Unknown finding: only entries with that exact subject |
| Name gone | Connection deleted, or an odd subject | Name from the entry's content, else the technical ID only | N/A |
| One entry | `GET /evidence/entries/{id}` | The entry with its content as text | Unknown ID: 404 `not_found` |
| Superseded | A decision, then a new one | The old has `superseded_by`, the new has `supersedes`; each links to the other | N/A |
| Broken chain | `first_broken` in the ledger / not in it | Error band with the entry in words and a link / "Entry N is not in the audit trail." | N/A |
| No answer | The object store does not answer | Inline error with Try again; the list still works | 500 envelope |
| No checkpoint | A new install | "No checkpoint yet."; no command | N/A |
| Draft review | Answers given, then History and back | The answers stay; ⌘↵ on History saves nothing | N/A |

</frozen-after-approval>

## Code Map

Server (`control-plane/src/`):

- `evidence/mod.rs` (223 lines) -- `Ledger` and `impl Evidence for Api`. Put the reads in `evidence/trail/` (`mod.rs` page and entry, `store.rs` SQL, `names.rs` subject names).
- `inventory/software/trail.rs` `entries`, `Entry`, `EntryAfter`; `software/mod.rs` `audit_trail` -- the present read, ordered by time. Replace with the shared one, keep the 404 outside scope and the contract path. `encode`/`decode` (base64url JSON) is the cursor pattern.
- `triage/store.rs` `issue`, `aliases`, `attached` -- the decisions that apply to a finding; add `subjects(sql, issue_id)`: the ledger subjects of those decisions. `posture::is_issue_id` guards the ID.
- `evidence/checkpoint/statement.rs` `outside_keys(made_at)` -- the exact object name; `LatestCheckpoint` gains `object_key` in the response mapping only.
- Subjects and names: `artifact:` (`inventory.artifacts.repository` + `version`), `cluster:` (`agentgw.clusters.name`), `connection:` (payload `url`), `finding:` (payload package + `vulnerability_id`), `enrichment_snapshot:` (payload `version`), `grype_db:`, `feed_bundle:`, `checkpoint:`, `key:` (text after the colon), `signature-policy`. Test subjects such as `größe:✓` exist: never cast text to a UUID in SQL; parse in Rust, then `= ANY`.
- Actors: `user:<id>` with payload `user_name` or `changed_by`, else the ID; `agent:<id>` -> `armoury-agent`; others -> `armoury`.
- `migrations/0004_evidence_ledger.sql` -- the ledger has only `(seq, recorded_at)` and `(id)` indexes. New `0035_ledger_reads.sql`: `(subject, seq)` and `(supersedes)` where not null.
- `main.rs` (498 lines) -- `bundle`, `ledger`, `signing` go to `commands.rs` (item 107).
- `api/openapi.yaml` `AuditEntry`, `LatestCheckpoint`; then `mise run gen:api`.

Web (`web/src/`):

- `routes/(app)/reports/+page.svelte` -- replace with a redirect as in `issues/+page.ts` (307); the page is `reports/audit-trail/`.
- `lib/software/software.ts` `ENTRY_WORDS`, `entryWords`, `entryLine`, `dbWords`; `software/TrailRows.svelte`; `lib/messages/software.ts` `entries` -- move to `lib/trail/` and `lib/messages/trail.ts`, with words for all 27 recorded types (`rg` for `entry_type` in `control-plane/src`).
- `software/SoftwareTabs.svelte` audit-trail tab; `lib/issues/IssueOverview.svelte` (one tab now, `role="tablist"`), `lib/issues/ReviewPanel.svelte` (`submit` also runs from ⌘↵), `findings/+page.svelte`.
- Reuse: `design/{Surface,Pager,Loaded,ErrorBand,InlineError,CopyButton,StatusChip}.svelte`, `keepPage`, `spacing-list-width-reports` (420px, unused), the filter frame of `findings/IssueFilters.svelte`, the code block of `clusters/AgentInstall.svelte` (extract `design/CodeBlock.svelte`: third use).
- `components/ui/cn.ts` -- `createCn` from `cn/config`.
- Tests that name `/reports`: `surfaces.test.ts` and e2e `palette`, `issues`, `review`, `shell`, `a11y`, `focus`. The list of specs of `ci:e2e` is in `okteto.yaml`. One address has 20 sign-ins in 15 minutes: extend a spec that is signed in, or stub.

## Tasks & Acceptance

**Execution:**

- [x] T1 `api/openapi.yaml` -- `listAuditEntries`, `getAuditEntry`; `AuditEntry` gains `seq`, `subject`, `subject_kind` (enum), `subject_name`, `feed_version`, `decision` (status, reason), `supersedes`, `superseded_by`; `AuditEntryDetail` adds the content and its digest; `LatestCheckpoint.object_key` -- the contract.
- [x] T2 `migrations/0035_ledger_reads.sql`, `evidence/trail/`, `triage/store.rs`, `inventory/software/` -- one read of the ledger for the fleet, a subject and one entry.
- [x] T3 `control-plane/tests/audit_trail.rs` (in `database.rs`) -- the matrix rows of the server, roles, and the old software tests with the new cursor.
- [x] T4 `web/src/lib/trail/`, `lib/messages/trail.ts`, `design/CodeBlock.svelte` -- calls, keys, URL filters, words, rows, the item trail with its link.
- [x] T5 `routes/(app)/reports/` -- the redirect, the page, filters, entry detail, verification and checkpoint.
- [x] T6 `SoftwareTabs`, `IssueOverview`, `ReviewPanel`, `findings/+page.svelte` -- the link on the Software tab and the History tab.
- [x] T7 Web unit tests beside the code, `surfaces.test.ts`, and the Story 5.5 tests in `web/e2e/evidence.spec.ts` (stubs plus one pass on real data), `focus.spec.ts`.
- [x] T8 Item 107: `control-plane/src/commands.rs`; `AGENTS.md` layout.
- [x] T9 Item 123 (`cn` keeps the nine type sizes, with a unit test); item 110 (ESLint refuses `eval`, `new Function`, script URLs, HTML sinks in `.svelte`, with a test that lints a bad sample); item 117 (test of the insecure-origin warning; the sign-out alert already has one in `shell.spec.ts`); item 122 (test that sign-out clears the cache).

## AC-to-test

| AC | Planned test | Level | Result |
|---|---|---|---|
| 1 | `control-plane/tests/audit_trail.rs` (pages, filters), `audit_trail_names.rs` (names, actors, versions), `roles.rs`; `reports/audit-trail/audit-trail.test.ts` (rows, filters), `lib/trail/filters.test.ts` (URL, days), `surfaces.test.ts` (auditor); `web/e2e/evidence.spec.ts` "the real ledger", "the pager", "a finding opens its entries" | DB, unit, e2e | pass |
| 2 | `audit_trail.rs` "one_entry_holds_its_content_…" (both links, 405 for each write), `mise-tasks/check/api.test.mjs`; `audit-trail.test.ts` and `lib/trail/item-trail.test.ts` (links, controls) | DB, tasks, unit | pass |
| 3 | `reports/audit-trail/verification.test.ts` (intact, running, failed, broken, missing entry, checkpoint, command); `ledger_checkpoints.rs` (`object_key`); `evidence.spec.ts` "the real ledger", "a broken chain" | unit, DB, e2e | pass |
| 4 | `audit_trail.rs` "the_history_of_a_finding_…"; `lib/trail/item-trail.test.ts`, `software-detail.test.ts`, `issues-list.test.ts`; `evidence.spec.ts` "History", "a finding opens its entries" | DB, unit, e2e | pass |

**Open Portfolio items:** the story owns 107, 110, 117, 122 and 123: all are tasks above. Items on touched files that stay where they are: 23 (copied test helpers), 31 and 108 (Story 9.7), 34 (Story 9.7), 81 (`main.rs` bundle reasons), 52 (finding reads, Daniel).

## Implementation Notes

- `superseded_by` is a list: one decision can apply to two findings through an alias, and each finding then gets its own newer decision, so one entry can have two replacements.
- The page cursor holds `seq` and the entry time, which are the key of the table: a tampered ledger can hold one `seq` twice, and both rows stay readable.
- Migration 0017 already had an index `ledger_subject (subject, recorded_at)`. 0035 replaces it with `(subject, seq)`, because no read uses the old order any more.
- `commands.rs` has its own `thiserror` enum: `check/lob` (R6) allows `anyhow` only in `main.rs`. The printed reasons are the same.
- The code records 29 entry types, not 27; all have words. A subject of no known kind has `subject_kind: other` and is not in the menu.
- `httpapi/cursor.rs` holds the cursor pattern for Software and the trail; `posture/issues` and `agentgw/running` keep their copies.
- `evidence::Person` (review pass 1): the entries of connections, cluster tokens, revocations and bundle imports now record the `user_name`, as decisions did. Older entries show the user ID.
- The keyboard sweep of `a11y.spec.ts` counts the parts of a native date field as one control. The end of the Findings tab bar wraps under the tabs at 320px.

## Spec Change Log

- 2026-12-25 -- Unattended: O16 and Open items 15 and 36 are decided in the plan (Daniel's standing approval), from the assumption in `DESIGN.md`. `EXPERIENCE.md` Reports "Audit trail, first version" holds the layout and the broken-chain words.
- 2026-12-25 -- Unattended: risk `normal`. The story shows the result of the verification and adds reads and two indexes; it changes no append, hash, check, key, role rule or grant.
- 2026-12-25 -- Unattended: the subject filter has kinds and one exact subject, and no search by name. A decision that applies through an alias is part of a finding's History, because its status shows on the finding.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is; the newer `EXPERIENCE.md` changes are those of Story 5.9 and of this plan.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 11, answered by the loop. The spec is about 3,900 tokens, inside the target.

- 2026-12-25 -- Build session, before the review: the rows of an item trail said that an entry is replaced, but did not link to the other entry (AC 2). They link now. An entry row in Reports keeps the keyboard focus.
- 2026-12-25 -- Unattended: `user_name` goes into the entries of connections, clusters and bundle imports (review finding B3). The ledger is append-only, so a name that is not recorded now is never known. No append, hash or grant changes.
- 2026-12-25 -- Unattended: the browser tests of the story are in `evidence.spec.ts`, which signs in one time already, so `ci:e2e` makes no more sign-ins (Story 5.10 note).
- 2026-12-25 -- Build review pass 1 (Review Triage Log): 23 rows. Patched 17, measured 1, rejected 4, deferred 1 (Portfolio item 137). Items 107, 110, 117, 122 and 123 are resolved.
- 2026-12-25 -- Dev deployment (`localhost:8080`, schema 35, 8,126 entries): Reports in Light and Dark at 1440px and in Light at 900px, a decision that replaces another, and the History of a decided finding show as planned. The verification took 2.6 s and answered `intact`. The two files of the newest checkpoint, made from the recorded content of its entry, and the recorded public key pass the offline command: "Verified OK".
- 2026-12-25 -- Count for each page, on the dev ledger: 12 ms for all entries and 16 ms for a subject kind, in SQL. The page itself takes 1 ms (index scans).
- 2026-12-25 -- `mise run e2e`, first run: 3 red. One was a check of the contrast during a colour transition; the test now waits for the end of it. Two were time limits on a loaded cluster (another project's CI): a sign-in hook of 30 s (DW-102) and a first load of 5 s. Second run on the final patch: 101 of 101 in 12.1 min.
- 2026-12-25 -- Database tests: 139 of 140 of the touched groups in one run; the red one was a wrong expectation of a new test (the stored URL ends with `/`), corrected. The six `audit_trail*` tests pass on the final patch. The cluster had no free CPU for the test Pod, so that last run used a copy of the task outside the repository with a request of 200m in place of 1. The full `check:test-db` runs in CI.
- 2026-12-25 -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: all steps passed (DW-136). `check:test-tasks`: 138 of 138.
- 2026-12-25 -- Build ends: spec `done`, Portfolio `review`. `mise run dev` ends with this session, so the close stage must start it. No push.
- 2026-12-25 -- Close stage, patch `4cd5965a`: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (DW-136). `mise run e2e` against `mise run dev`: 101 of 101 in 12.7 min. The deployment answered `/api/v1/readyz` with 200 (schema 35) and served the same `index.html` as `web/build` and the same Rust and SQL sources.
- 2026-12-25 -- CI run 51778811576 on `4cd5965a`: `ci-gate` red. `codeql`: two results for the fixed registry password in `audit_trail_names.rs`; the test now uses `secret()`. `cluster`: the test database Pod got no node in 300 s (`Insufficient cpu`), so no database test ran.
- 2026-12-25 -- Unattended: the close stage fixed the CodeQL results in a new change and pushed `develop` again (`jj-vcs.md` "Story close", step 5). It also ended the dev container with `okteto down`, which gives 1 CPU back to the cluster; `mise run dev` starts it again.
- 2026-12-25 -- Final patch `e65da737`: `mise run check` passed, `mise run check:codeql` has no results, and the six `audit_trail*` database tests pass. `mise run e2e` did not run again on the workstation, because only that test file changed; `ci:e2e` ran on this commit.
- 2026-12-25 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51788566535 on `e65da737`: `ci-gate` green (`fast`, `cluster` with 330 of 330 database tests, `codeql`, `e2e`). The story owns no open Portfolio item. Story closed in Portfolio.

## Review Triage Log

Pass 1, 2026-12-25: four layers on `anthropic/claude-fable-5-2`, over the diff from `0fc1ec99b5ce` without generated code and planning files. The implementation subagent could not be continued, so the Build session applied the patches.

| Finding | Claim | Verdict | Evidence and route |
|---|---|---|---|
| Blind 1 | The zone restore in `filters.test.ts` sets `TZ` to the text "undefined" | low | real: Node stores the text. Patched |
| Blind 2, Edge 1, Auditor 2 | A From day after the To day gives a 400 that Try again cannot end | medium | real: `min`/`max` do not stop typed days. Patched: `parseTrail` drops such an end; test added |
| Blind 3 | "Who" is a raw user ID for connections, clusters and bundle imports | medium | real: with OIDC it is `<issuer>#<sub>`. Patched: `evidence::Person`; tests use the real writes |
| Blind 4, Edge 2 | A tool named `constructor` shows the source of a function | low | real for a tampered entry. Patched: `Object.hasOwn`, as `typeWords` does |
| Blind 5 | The tab keys take Alt or Command with an arrow | low | real: Alt and an arrow is Back in a browser. Patched |
| Blind 6 | The count reads the whole ledger, and no number is recorded | low | the plan accepts the read with a `ponytail:` note. Measured on the dev ledger: see the Change Log |
| Blind 7 | Two copies of the cursor functions stay | low | rejected: both are in files that this story does not touch, and each has its own range checks. The Implementation Notes name them |
| Blind 8a | The wiring rule of `AGENTS.md` names only `main.rs` | low | real wording. Deferred: an agent-context rule changes with Daniel |
| Blind 8b | `kube_client` has a `map_err` that changes nothing | low | real. Patched: the line is as before |
| Blind 9 | `audit_trail.rs` has 465 lines | low | real. Patched: the names have their own file |
| Blind 10 | The offline check does not say where the public key is | medium | real: the command cannot run without it. Patched: a link to the recorded signing keys |
| Blind 11 | The times have no zone, and the file beside them is in UTC | low | real. Patched in the entry detail and the checkpoint; the rows stay short |
| Blind 12 | History can show an old list after a save | low | real until the next read. Patched: `readAnew` asks for the entries too |
| Blind 13, Auditor 5 | The test of the entry words compares with a copy | medium | real: a new type fails nothing. Patched: the test reads the Rust sources; a type in a constant or a parameter is not found, and a `NOTE:` says so |
| Blind 14, Auditor 7 | The new browser spec adds a sign-in | medium | real: 18 of 20 before it. Patched: its tests are in `evidence.spec.ts` |
| Edge 3 | With one entry ID on two rows, only the first opens | low | rejected: only a superuser can make it; the list shows both rows and the verification names the number. The fix needs a new parameter |
| Edge 4 | A year outside 1970 to 2999 stays in the field and is not applied | low | rejected: no ledger has such a day, and the check exists so that a half-typed year waits |
| Gap 1, Auditor 1 | No test turns the page or changes a filter after it | medium | real. Patched: "the pager" in `evidence.spec.ts` |
| Gap 2 | No test chooses in the Subject menu | medium | real. Patched: "a finding opens its entries" chooses a kind, then all |
| Gap 3 | The names are checked only against made-up contents | low | real. Patched for decisions, connections and clusters. Rejected for the feeds and removed software: the auditor compared each writer with the reader, and they agree |
| Auditor 3 | Two sentences are not in the UX decision | low | real. Patched: `EXPERIENCE.md` has both |
| Auditor 4 | The `AC-to-test` table names the wrong files for two parts | low | real. Corrected in the table |
| Auditor 6 | Two Rust unit tests check private helpers | low | rejected: harmless, and the cheapest place for the ranges |

## Design Notes

- One read, three views: the web asks `/evidence/entries?subject=finding:<id>` for History; Software keeps its endpoint, which calls the same SQL.
- The content goes over the wire as `jsonb_pretty` text: a JSON object would lose large numbers in the browser.
- Counting the filtered ledger reads it once for each page (`ponytail:`; upgrade: a stored count). The Build measures it on the dev ledger.
- The command names the real files (`object_key`), so a person copies the two objects and runs it as it is:

```sh
cosign verify-blob --key signing.pub \
  --bundle '<made_at>.json.sigstore.json' \
  --insecure-ignore-tlog=true \
  '<made_at>.json'
```

## Verification

**Commands:**

- `mise run check` -- expected: all steps pass.
- `mise run check:test-db` with the new and the evidence, decision and software tests -- expected: pass.
- `mise run dev:migrate`, then `mise run e2e` -- expected: pass.

**Manual checks:**

- On `localhost:8080`, Light and Dark, 1440px and 900px: Reports with and without a filter, an entry, the real verification; the History of a decided finding; the link from Software. The offline command verifies the latest checkpoint with the two objects and the public key.

**Who runs what:** the implementer does T1 to T9 and proves them with `mise run gen:api`, `mise run check:rust`, `mise run check:web`, `mise run check:test-db` for the touched tests, and `mise run check:lob`. `mise run dev` already runs for the Build session at `localhost:8080`: use it to look, never stop it or start a second one. The Build session owns `dev:migrate`, the full `e2e` run, `mise run check` and the manual checks. Use jj read-only, never git.
