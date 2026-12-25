---
title: 'Story 5.5: Audit trail in Reports and on every item'
type: 'feature'
created: '2026-12-25'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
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

- [ ] T1 `api/openapi.yaml` -- `listAuditEntries`, `getAuditEntry`; `AuditEntry` gains `seq`, `subject`, `subject_kind` (enum), `subject_name`, `feed_version`, `decision` (status, reason), `supersedes`, `superseded_by`; `AuditEntryDetail` adds the content and its digest; `LatestCheckpoint.object_key` -- the contract.
- [ ] T2 `migrations/0035_ledger_reads.sql`, `evidence/trail/`, `triage/store.rs`, `inventory/software/` -- one read of the ledger for the fleet, a subject and one entry.
- [ ] T3 `control-plane/tests/audit_trail.rs` (in `database.rs`) -- the matrix rows of the server, roles, and the old software tests with the new cursor.
- [ ] T4 `web/src/lib/trail/`, `lib/messages/trail.ts`, `design/CodeBlock.svelte` -- calls, keys, URL filters, words, rows, the item trail with its link.
- [ ] T5 `routes/(app)/reports/` -- the redirect, the page, filters, entry detail, verification and checkpoint.
- [ ] T6 `SoftwareTabs`, `IssueOverview`, `ReviewPanel`, `findings/+page.svelte` -- the link on the Software tab and the History tab.
- [ ] T7 Web unit tests beside the code, `surfaces.test.ts`, and `web/e2e/audit-trail.spec.ts` (stubs plus one pass on real data), `focus.spec.ts`, `okteto.yaml`.
- [ ] T8 Item 107: `control-plane/src/commands.rs`; `AGENTS.md` layout.
- [ ] T9 Item 123 (`cn` keeps the nine type sizes, with a unit test); item 110 (ESLint refuses `eval`, `new Function`, script URLs, HTML sinks in `.svelte`, with a test that lints a bad sample); item 117 (test of the insecure-origin warning; the sign-out alert already has one in `shell.spec.ts`); item 122 (test that sign-out clears the cache).

## AC-to-test

| AC | Planned test | Level | Result |
|---|---|---|---|
| 1 | `control-plane/tests/audit_trail.rs` (pages, filters, names, versions, roles); `reports/audit-trail/*.test.ts` (rows, filters, URL); `web/e2e/audit-trail.spec.ts` | DB, unit, e2e | |
| 2 | `audit_trail.rs` (both links, no write route); rows and detail tests | DB, unit | |
| 3 | `reports/audit-trail/verification.test.ts` (intact, broken, missing entry, failed, no checkpoint, command); `evidence.spec.ts` or `audit-trail.spec.ts` on the real chain | unit, e2e | |
| 4 | `audit_trail.rs` (earlier key); Software and Findings tab tests; `audit-trail.spec.ts` (History, link, draft kept) | DB, unit, e2e | |

**Open Portfolio items:** the story owns 107, 110, 117, 122 and 123: all are tasks above. Items on touched files that stay where they are: 23 (copied test helpers), 31 and 108 (Story 9.7), 34 (Story 9.7), 81 (`main.rs` bundle reasons), 52 (finding reads, Daniel).

## Implementation Notes

## Spec Change Log

- 2026-12-25 -- Unattended: O16 and Open items 15 and 36 are decided in the plan (Daniel's standing approval), from the assumption in `DESIGN.md`. `EXPERIENCE.md` Reports "Audit trail, first version" holds the layout and the broken-chain words.
- 2026-12-25 -- Unattended: risk `normal`. The story shows the result of the verification and adds reads and two indexes; it changes no append, hash, check, key, role rule or grant.
- 2026-12-25 -- Unattended: the subject filter has kinds and one exact subject, and no search by name. A decision that applies through an alias is part of a finding's History, because its status shows on the finding.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is; the newer `EXPERIENCE.md` changes are those of Story 5.9 and of this plan.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 11, answered by the loop. The spec is about 3,900 tokens, inside the target.

## Review Triage Log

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
