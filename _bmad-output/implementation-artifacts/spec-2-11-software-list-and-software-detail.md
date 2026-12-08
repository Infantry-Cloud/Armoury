---
title: 'Story 2.11: Software list and software detail'
type: 'feature'
created: '2026-12-08'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-11-software-list-and-software-detail'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Software shows only gap rows: no API lists artifacts or returns one with its packages, issues, failure or history, and nobody can ask Armoury to check one piece of software again.

**Approach:** New read-only `inventory` artifact reads (list, detail, packages, audit trail), a `checkArtifact` write that re-queues the SBOM and scan through the same River jobs with a ledger entry, and a `retryConnection` write for the unreachable-registry band. Software renders the paged list, the detail tabs, the error band and Check again.

## Boundaries & Constraints

**Always:**
- Scope = Story 2.9 rule (`removed_at IS NULL`, `connection_id IS NOT NULL`). Order: name (`repository`), version, `id`; keyset cursor (opaque, as `posture/issues`), `limit` 1–100, default 25; bad cursor 400 `invalid_request`. Name = `repository`; version = package `version`, else the lowest tag, else the short digest.
- Issue count of an artifact = distinct issue keys (2.10: `vulnerability_id` + package type, name, version) among its findings. Counts come from the server; the SPA sums nothing.
- State per artifact, as `posture/store.rs` `SCOPE` decides it: `checked|waiting|failed|unsupported|no_database`. Step from its open River jobs (`inventory.sbom`, `scan.artifact`, `args->>'artifact_id' = ANY($1)`, one query per page): running SBOM = `reading_packages` ("Reading packages · step 1 of 2"), running scan = `checking_issues` ("Checking for issues · step 2 of 2"), available/pending/scheduled = `waiting` ("Waiting its turn"); `retryable` = failed with `next_attempt_at` and `attempt`.
- `GET /api/v1/artifacts` (`listArtifacts`, tag `software`, auditor): items `id, name, version?, type, source {kind, connection_id, host}, state, step?, issues?` (absent unless checked), `package_count?`. `page`: `Page` fields only.
- `GET /api/v1/artifacts/{id}` (`getArtifact`, auditor; 404 outside scope): the item fields plus `digest, tags[], built_at?, last_checked_at?, packages {count, direct?, indirect?}, failure? {stage: sbom|scan, reason, at, attempt?, next_attempt_at?}, issues_trend[]` (posture's trend restricted to the artifact) and required `provenance` (sources: syft, grype, grype_db with versions and times; coverage of this one artifact; feed freshness as posture; caveats = the SBOM caveats).
- `GET /api/v1/artifacts/{id}/packages` (`listArtifactPackages`, auditor): `inventory.sbom_packages` rows (name, version, type, purl), paged as above by name, version, type, purl.
- `GET /api/v1/artifacts/{id}/audit-trail` (`listArtifactAuditTrail`, auditor): ledger entries with subject `artifact:{id}`, newest first, cursor on `(recorded_at, seq)`: `id, recorded_at, entry_type, actor` (a user's name, else `armoury`), `tool_versions`, `finding_count?`.
- `listFindings` gains `artifact_id` (uuid): only groups with a place on that artifact; `page.total` filtered, `counts` stay fleet-wide.
- `POST /api/v1/artifacts/{id}/checks` (`checkArtifact`, `x-armoury-role: analyst`, 202): one transaction inserts `Sbom { artifact_id, recheck: true }`, makes the artifact's open retryable/scheduled SBOM and scan jobs due now (River `jobs().retry`), and appends `artifact.check_requested` (subject `artifact:{id}`, actor `user:<id>`, payload with the user name). The SBOM worker skips a `done` SBOM only when `recheck` is false; a done recheck enqueues the scan as today.
- `POST /api/v1/connections/{id}/retries` (`retryConnection`, analyst, 202): inserts `Enumerate` and makes an open one due now.
- Migration `0017`: `inventory.sboms` and `sboms_history` gain `built_at timestamptz` (image config `created`, from Syft's base64 `source.metadata.config`) and `direct_count integer` (packages no other package depends on through `dependency-of`; NULL when the SBOM has no `dependency-of` relationship); `CREATE INDEX ledger_subject ON evidence.ledger (subject, recorded_at DESC)`. Rows made before it show Built "Unknown" and no split until checked again.
- List column: "Software", "N pieces of software.", the Checking band (posture, polled), posture gap rows (`Gaps here="software"`), the list rows, the pager, lime Add software (admin only). Row: name + version; line 2 = step text, else for a failing connection amber clock "As of HH:MM · host" (connection `last_success_at`), else the source host; right column "N issues", "No issues", or the state word (Not checked yet, Couldn't check, Can't check this type, Waiting for vulnerability data, No packages found when `package_count` is 0). The list polls with `pollInterval` while checking.
- Selection `?software=<id>` (first row when none or unknown, `aria-current`), tab `&tab=issues|packages|audit-trail`. Detail tabs Overview · Issues N · Packages N · Audit trail. Overview in UX-DR25 order: Info (Name, Fingerprint mono + Copy, Runs in "Unknown", Copies "Unknown", Built age or "Unknown", Last checked + "How we know: Syft v… · Grype DB v…", Data quality "Not measured yet", Signed "Not checked yet", Type, Source; grey Check again for analyst and admin) beside Packages ("214 packages · SBOM", Direct / Indirect when known) over Where it runs ("No cluster agent connected — where it runs is unknown"); Issues ("N open", the first 5 as rows, or the failure reason and retry status, or the zero-package gap sentence, never "0 issues"); Issues trend ("Issues in <name> · Last 30 days · from X to Y", sparkline); Latest in the audit trail (3 newest, "Entries are never edited or removed"). Issues, Packages and Audit trail tabs: standard rows with the shared pager.
- Check again: on 202 the artifact queries refetch and poll while a step shows; on failure the inline error with Try again beside the button. Palette action "Check again" with the selected software, minimum role analyst.
- Error band (one per failing connection, from `listConnections`): "We can't reach <host>", "Last reached <time>." (never reached: "Not reached since it was added <date>."), "The N pieces of software from it show what we knew then and won't update until it's back. Nothing has been removed.", the likely cause from `last_error.code` (connections words), lime Try again (`retryConnection`; analyst and admin) and grey Open connection settings (`/settings/connections`); Add software turns grey while it shows. A failed Try again shows the inline error.
- Shared `lib/design/Pager.svelte` ("1–25 of N · page 1 of M", Previous / Next, keeps the visited cursors); Settings → Connections uses it at 25 (DW-85).
- Copy in `web/src/lib/messages/software.ts`.

**Never:** No Deployed / Not deployed groups, copies or zones (Epic 3), no data-quality score (8.2), no signature check (4.10), no licence or end-of-life lines, no Review, Export or Audit report buttons, no fleet audit-trail surface (Open item 36), no J/K, no toast, spinner or modal, no second lime action, no write to ledger rows.

**Decisions (unattended, 2026-12-08; recorded in EXPERIENCE.md):**
- O4: Check again and Try again declare `analyst` (PRD FR18: "an analyst can ask for the artifact to be checked again"); absent for auditors.
- Open item 18: Add software opens Settings → Connections; admin only (only admins add connections).
- Open item 28: Epic 2 has no CI-submitted software; detail shows Type and Source for every kind ("Registry · ghcr.io", "Package feed · npm"); CI grouping waits for the CI scan epic.
- Open item 32: Data quality reads "Not measured yet" in `text-3` until Story 8.2.
- Open item 15: the Software Issues, Packages and Audit trail tabs are standard rows with the pager (issue rows as 2.10 with the review chip; package rows name + version, line 2 type · purl; trail rows plain words, actor, time).
- Steps: the pipeline has two jobs, so step text counts 2 steps, not the mock's 3.
- Row line 2: until Epic 3 knows where software runs, it shows the step, the amber "As of" or the source host.
- DW-108: the `unreachable` gap row heading becomes "Can't be updated right now N" with "They show what we knew when we last reached <host>." (mock summary wording).
- DW-110: below 1024 px with nothing open, Home's detail column stacks under the list.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Paging | 30 in scope, 2 removed, 1 orphan | total 30, 25 + 5 | bad cursor 400 |
| Mixed states | checked (2 issues), SBOM running, waiting, retryable scan | "2 issues"; step 1 of 2; Waiting its turn; failure with next attempt | N/A |
| Zero packages | done SBOM, 0 packages | row "No packages found"; Issues cell gap sentence | N/A |
| Recheck done SBOM | `done` artifact, analyst | 202, new SBOM run, scan, ledger entry with user | auditor 403; unknown id 404 |
| Retry open scan | retryable scan job | due now after Check again | N/A |
| Unreachable | connection `failing` | band, amber "As of" rows, Add software grey | Try again 5xx: inline error |
| Image built | Syft config `created` | `built_at` set; no config: NULL → "Unknown" | N/A |

</frozen-after-approval>

## Code Map

- `api/openapi.yaml` -- 6 operations above (tag `software`; copy `listFindings` L571 for cursor/limit/400, `Page` L927, `Provenance` L1282); schemas `Artifact`, `ArtifactDetail`, `ArtifactList`, `ArtifactState`, `ArtifactStep`, `ArtifactFailure`, `ArtifactPackage(List)`, `AuditEntry(List)`; then `mise run gen:api`.
- `control-plane/migrations/0017_software.sql` -- columns on `sboms` and `sboms_history` as 0014 L25-26; the ledger index (owner).
- `control-plane/src/inventory/sbom/{syft.rs,store.rs,mod.rs}` -- parse `source.metadata.config` and `artifactRelationships` in `Document` (syft.rs L38); store in `store::done` (L44); `recheck` arg, `#[serde(default)]`, and the done-skip at mod.rs L88.
- `control-plane/src/inventory/software/{mod.rs,store.rs,api.rs,check.rs,trail.rs}` -- new capability module: `Software { pool, queue }`, list/detail/packages SQL, step query, audit trail, `checkArtifact` and `retryConnection`. Reuse `posture::issues` cursor encode/decode style, `evidence::append` (mod.rs L42) as `inventory/store/mod.rs` L102-142 does, actor `format!("user:{}", claims.user_id)` (`inventory/api.rs` L28). Keep each file under 300 lines.
- `control-plane/src/posture/{trend.rs,issues/store.rs}` -- trend `read` takes `Option<Uuid>`; issues filter `artifact_id`.
- `control-plane/src/httpapi/mod.rs`, `src/main.rs` (321 lines: one line) -- wiring.
- `control-plane/tests/software.rs`, `tests/software_check.rs`, `tests/blackbox/software.rs` -- served tests; reuse `blackbox/{posture,findings,scan,sbom}.rs` helpers (`checked`, `finding`, `jobs`, `run_sbom_jobs_now`, `session_for("analyst")`).
- `web/src/lib/software/{software.ts,software.test.ts}` -- calls, query keys, word helpers (row line 2, right column, step, failure, built, trail words).
- `web/src/lib/design/{Pager,ErrorBand,CopyButton}.svelte` (+ tests); tab bar as `IssueOverview.svelte` L19-34.
- `web/src/routes/(app)/software/{+page.svelte,+page.ts,SoftwareList.svelte,SoftwareOverview.svelte,SoftwareInfo.svelte,SoftwareTabs.svelte,RegistryBand.svelte,CheckAgain.svelte}` + `software.test.ts`, `software-fixtures.ts`. Do not put "data quality" in a `*Row.svelte` or `<li>` file (grade guard).
- `web/src/lib/messages/software.ts` -- add to `copy-guard.ts` L11 `SKIPPED` and `catalogue.test.ts` L92. `catalogue.ts` (284) is not grown.
- `web/src/lib/command/registry.ts` (Action L12-18) + `(app)/+layout.svelte` L66-69 -- optional `role`, filtered by `data.user.role`; Save and next gets `analyst` (DW-62).
- `web/src/lib/design/Surface.svelte` L82,99 -- stack the detail under the list when nothing is open, opt-in prop used by Home (DW-110).
- `web/src/lib/posture/posture.ts` L84-105, `messages/home.ts` -- unreachable gap wording (DW-108).
- `web/src/routes/(app)/settings/connections/{+page.svelte,connections.ts}` -- the pager, 25 per page (DW-85).
- `web/src/routes/(app)/surfaces.test.ts` -- Software auditor/analyst/admin controls; one lime per view.
- `web/e2e/software.spec.ts` -- stubbed list, select, tabs, Check again, band; axe.
- `_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/EXPERIENCE.md` -- the Decisions (planning stage).

## Tasks & Acceptance

**Execution:**
- [ ] T1 `api/openapi.yaml`, generated code -- contracts -- AC 2-5
- [ ] T2 `migrations/0017_software.sql`, `inventory/sbom/*` -- built time, direct count, recheck -- AC 2, 5
- [ ] T3 `inventory/software/*`, `posture/{trend.rs,issues}`, wiring -- reads, Check again, retry -- AC 1-5
- [ ] T4 `control-plane/tests/software*.rs`, `tests/blackbox/software.rs`, unit tests in `sbom/tests.rs` -- matrix rows -- AC 1-5
- [ ] T5 `lib/software/*`, `lib/design/{Pager,ErrorBand,CopyButton}`, `messages/software.ts` -- AC 1-5
- [ ] T6 Software route and tests, `surfaces.test.ts` -- AC 1-5
- [ ] T7 DW-62 palette roles, DW-85 Connections pager, DW-108 gap words, DW-110 stacked Home -- tests
- [ ] T8 `web/e2e/software.spec.ts`, `AGENTS.md` layout line, `deferred-work.md`

**Deferred work this story owns or touches:** owns DW-62, DW-85, DW-108, DW-110 (resolved by T7), DW-96 (the display part: zero packages as a gap; the caveat-rule part moves on at close), DW-99 (needs per-connection counts of left-out versions; not this story, move at close). Touches DW-59 (shared test helpers), DW-109 (issue reads per request).

**Acceptance Criteria:**
- Given the Software surface, when it loads, then the list column shows "Software" and a summary line ("3,847 pieces of software."), standard rows (name + version; line 2 where it runs; right column the issue count "2 issues"; no data-quality grade), the "Not checked yet N" gap row in place, the pager "1–25 of N · page 1 of M" (25 per page, never infinite scroll) and the lime Add software (its destination is set by UX before Build, EXPERIENCE Open item 18); while backlog exists the Checking band shows, with per-row step text ("Reading packages · step 2 of 3", "Waiting its turn"); and until a cluster agent reports (Epic 3) the list is not split into Deployed / Not deployed; Story 3.5 adds the groups; and each piece of software keeps its type (`image`, `package`, `oci_artifact`, `filesystem`) and source (registry, package feed, CI scan, CI upload) in its detail; how CI-submitted software is grouped and labelled is EXPERIENCE Open item 28.
- Given an artifact, when its detail opens via `GET /api/v1/artifacts/{id}` (with `provenance`), then it shows tabs Overview · Issues · Packages · Audit trail; Overview, in the order of UX-DR25, holds **Info** — Name, Fingerprint (mono, Copy), Runs in, Copies, **Built** (the creation time the artifact records — for an image, the `created` time in its image config — or "Unknown"; copy to confirm), Last checked, Data quality (filled by Story 8.2; what it shows before a score exists is EXPERIENCE Open item 32) and **Signed** (filled by Story 4.10; until then it says the signature is not checked yet) — beside the Packages cell ("214 packages · SBOM", Direct / Indirect; the licence line arrives with Epic 7 and the end-of-life line with Story 4.9) over Where it runs; then Issues, the Issues trend and "Latest in the audit trail" ("Entries are never edited or removed"); provenance is inline ("Last checked", "How we know: Syft v… · Grype DB v…") instead of a freshness strip (FR18, FR8, UX-DR25); and the Where it runs cell reads "No cluster agent connected — where it runs is unknown" until Epic 3 provides data.
- Given an artifact whose SBOM or scan failed, when its detail opens, then the failure reason and retry status are shown in place of the Issues cell, never as zero issues.
- Given a connected registry that is unreachable, when Software renders, then an edge-to-edge error band names it ("We can't reach registry.acme.internal") with since when, what it affects, what still works and the likely cause; the lime **Try again** is the view's one lime action and Add software turns grey; the grey **Open connection settings** opens Settings → Connections; affected rows say "As of 14:02 · registry" in amber with a clock; nothing is removed (FR5, NFR8, UX-DR29).
- Given Software detail, when a user presses the grey **Check again**, then the SBOM and the scan of that one piece of software are queued again at once, through the same pipeline and fleet toolchain (NFR12); the row and the detail show step text until done ("Reading packages · step 2 of 3"); the request is appended to the evidence ledger with who and when; and a failure to start shows the inline error with Try again (FR18, UX-DR41, D10); and the operation declares its minimum role with `x-armoury-role` in `openapi.yaml` (the role is chosen when the story is planned — O4), and Check again is absent for roles below it (UX-DR31).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `control-plane/tests/software.rs::the_list_pages_states_steps_and_issue_counts`; `software.test.ts` (summary, row words, step, gap row, pager, Add software admin only, Checking band) | served + unit | |
| 2 | `tests/software.rs::the_detail_has_packages_built_trend_trail_and_provenance`; `sbom/tests.rs` (config `created`, direct count); `software.test.ts` (Overview order, Info words, tabs) | served + unit | |
| 3 | `tests/software.rs::a_failed_artifact_shows_its_reason_and_retry`; `software.test.ts` (failure in the Issues cell, zero packages) | served + unit | |
| 4 | `software.test.ts` (band words, lime Try again, grey Add software, amber rows); `tests/software_check.rs::try_again_makes_the_enumeration_due`; `web/e2e/software.spec.ts` (band) | unit + served + e2e | |
| 5 | `tests/software_check.rs::check_again_requeues_and_records_who` (recheck runs Syft on a done SBOM, scan follows, ledger entry, auditor 403); `surfaces.test.ts` (absent for auditor); `software.spec.ts` (step text, inline error) | served + unit + e2e | |

## Implementation Notes

- The Build session uses the running `mise run dev` (`localhost:8080`); after the migration run `mise run dev:migrate`. Use jj only, never git; do not push.

## Spec Change Log

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one user goal: the Software surface). The epic context was compiled again because planning artifacts were newer.
- 2026-12-08 -- Unattended: O4, Open items 15, 18, 28 and 32, the step count, row line 2, DW-108 and DW-110 took the recommended option (Decisions) and are recorded in `EXPERIENCE.md`.
- 2026-12-08 -- Unattended: kept the full spec (about 3,500 word-based and 4,700 character-based tokens, above the 4,000 target; one goal, and the verbatim ACs are about 1,100).
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no auth, crypto or tamper-evidence change: Check again uses the existing ledger append; `flow.json` does not list 2.11), so no ATDD stage.
- 2026-12-08 -- Linear: tasks T1-T8 published as INF-265 to INF-272 under INF-41 (Todo, Epic 2 milestone); INF-41 moved to In Progress; `plan --check` exit 0 before and after.

## Review Triage Log

## Verification

**Commands:**
- `mise run gen:api` -- generated code in sync
- `mise run check:test-rust`, `mise run check:web`, `mise run check:test-db` -- pass
- `mise run check` -- exit 0

**Manual checks:**
- Dev: `GET /api/v1/artifacts` total equals the posture in-scope count; Check again on one image gives a new `sbom.generated`, `scan.completed` and `artifact.check_requested` entry, and its Built time.
