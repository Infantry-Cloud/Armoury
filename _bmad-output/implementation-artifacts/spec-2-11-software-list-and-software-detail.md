---
title: 'Story 2.11: Software list and software detail'
type: 'feature'
created: '2026-12-08'
status: 'done'
baseline_commit: '1636c23784d362e29438f4f46a73b399e443fd62'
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
- [x] T1 `api/openapi.yaml`, generated code -- contracts -- AC 2-5
- [x] T2 `migrations/0017_software.sql`, `inventory/sbom/*` -- built time, direct count, recheck -- AC 2, 5
- [x] T3 `inventory/software/*`, `posture/{trend.rs,issues}`, wiring -- reads, Check again, retry -- AC 1-5
- [x] T4 `control-plane/tests/software*.rs`, `tests/blackbox/software.rs`, unit tests in `sbom/tests.rs` -- matrix rows -- AC 1-5
- [x] T5 `lib/software/*`, `lib/design/{Pager,ErrorBand,CopyButton}`, `messages/software.ts` -- AC 1-5
- [x] T6 Software route and tests, `surfaces.test.ts` -- AC 1-5
- [x] T7 DW-62 palette roles, DW-85 Connections pager, DW-108 gap words, DW-110 stacked Home -- tests
- [x] T8 `web/e2e/software.spec.ts`, `AGENTS.md` layout line, `deferred-work.md`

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
| 1 | `control-plane/tests/software.rs::the_list_pages_states_steps_and_issue_counts`; `software.test.ts` (summary, row words, step, gap row, pager, Add software admin only, Checking band) | served + unit | pass (test-db filtered run, Vitest) |
| 2 | `tests/software.rs::the_detail_has_packages_built_trend_trail_and_provenance`; `sbom/syft/tests.rs::the_image_config_gives_the_build_time_and_dependencies_the_direct_count`; `software.test.ts` (Overview order, Info words, tabs) | served + unit | pass |
| 3 | `tests/software.rs::a_failed_artifact_shows_its_reason_and_retry`; `software.test.ts` (failure in the Issues cell, zero packages) | served + unit | pass |
| 4 | `software.test.ts` (band words, lime Try again, grey Add software, amber rows); `tests/software_check.rs::try_again_makes_the_enumeration_due`; `web/e2e/software.spec.ts` (band) | unit + served + e2e | pass |
| 5 | `tests/software_check.rs::check_again_requeues_and_records_who` (recheck runs Syft on a done SBOM, scan follows, ledger entry, auditor 403); `surfaces.test.ts` (absent for auditor); `software.spec.ts` (step text, inline error) | served + unit + e2e | pass |

## Implementation Notes

- The Build session uses the running `mise run dev` (`localhost:8080`); after the migration run `mise run dev:migrate`. Use jj only, never git; do not push.

## Spec Change Log

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one user goal: the Software surface). The epic context was compiled again because planning artifacts were newer.
- 2026-12-08 -- Unattended: O4, Open items 15, 18, 28 and 32, the step count, row line 2, DW-108 and DW-110 took the recommended option (Decisions) and are recorded in `EXPERIENCE.md`.
- 2026-12-08 -- Unattended: kept the full spec (about 3,500 word-based and 4,700 character-based tokens, above the 4,000 target; one goal, and the verbatim ACs are about 1,100).
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no auth, crypto or tamper-evidence change: Check again uses the existing ledger append; `flow.json` does not list 2.11), so no ATDD stage.
- 2026-12-08 -- Linear: tasks T1-T8 published as INF-265 to INF-272 under INF-41 (Todo, Epic 2 milestone); INF-41 moved to In Progress; `plan --check` exit 0 before and after.
- 2026-12-08 -- Build: the build-time and direct-count unit test lives in `sbom/syft/tests.rs` (beside `parse`), not `sbom/tests.rs` (304 lines); `sbom/tests.rs` gained the recheck args test.
- 2026-12-08 -- Build: `retryConnection` is tagged `software` with the other five operations, so its handler sits in `inventory/software/api.rs`. `listArtifactPackages` lists distinct packages (name, version, type, purl), so a page boundary never splits twins; the tab count stays the SBOM's `package_count`.
- 2026-12-08 -- Build: the detail shows its step as a polite status in Info ("the row and the detail show step text"); the pager hides Previous and Next where there is no page instead of disabling them (roles rule: absent, not disabled). The artifact's `sbom_index` freshness uses its own connection's last enumeration. An image config `created` at or before the Unix epoch (reproducible builds) is stored as unknown.
- 2026-12-08 -- Build: DW-110's stacked Home showed the issue Overview at 320 px with a 19 px horizontal scroll (a11y reflow spec); the Home and Software `dl` grids now stack below `sm`.
- 2026-12-08 -- Dev (`mise run dev`, after `mise run dev:migrate`, schema 17): `GET /api/v1/artifacts` total 472 equals the posture `in_scope` 472. Check again on `stefanprodan/podinfo` 4.0.0: 202; step `reading_packages`, then `waiting`, `checking_issues`, then none; new `artifact.check_requested` (actor `admin`), `sbom.generated` and `scan.completed` (718 findings) in its audit trail; Built 2020-05-27T15:34:12Z, packages 103 (direct 10, indirect 93). `mise run e2e`-style run of the software, home, palette, a11y, connections and shell specs against the deployment: all pass after the 320 px fix.
- 2026-12-08 -- Build checks: `mise run check` exit 0 (gen:api in sync); `mise run check:test-db` 131 passed; Vitest 506 passed; Playwright software, home, palette, a11y, connections, shell and sign-in specs passed against the dev deployment. Build review layers not run yet (status stays `in-progress`).
- 2026-12-08 -- Review 1 patch: a checked artifact with a `retryable` SBOM or scan job gets the detail `failure` from River's last error (`river_job.errors`, its `at`, `attempt`, `next_attempt_at`) and the step `waiting` (`software/{store,row,detail}.rs`); served `software_check.rs::a_failed_recheck_shows_its_failure_and_waits` (row 1).
- 2026-12-08 -- Review 1 patch: `?software=` off the loaded page opens its detail (`selectedId`); a 404 falls back to the first row; `aria-current` only on a row on the page (row 2).
- 2026-12-08 -- Review 1 patch: `Pager.svelte` exports `keepPage` (`placeholderData` that keeps the same list's page while the next loads) for the Software list, the Issues, Packages and Audit trail tabs and Settings → Connections; Next shows only while `page < pages`; Playwright 26-row Next/Previous case (rows 3, 4, 14).
- 2026-12-08 -- Review 1 patch: Check again (button, inline Try again, palette) and the band's Try again ignore clicks while their write for that ID is pending (`pendingFor`), not `disabled` (row 5).
- 2026-12-08 -- Review 1 patch: when the detail's `step` goes from set to unset, the artifact's part queries are invalidated (row 6); `SoftwareTabs` resets its cursor on the derived `id`, not a refetch (row 18).
- 2026-12-08 -- Review 1 patch: `direct_count` counts the stored packages only; the unit test adds an over-long name (row 8). DW-109 progress line names the `args->>'artifact_id'` lookups (row 9).
- 2026-12-08 -- Review 1 patch: an audit-trail cursor whose `recorded_us` is outside the `jiff` range, or before the Unix epoch (Postgres refuses years before 4713 BC), is `BadCursor`; served 400 cases for `/packages` and `/audit-trail` (row 10).
- 2026-12-08 -- Review 1 patch: `surfaces.test.ts` regains the empty Software case and adds analyst controls (rows 14, 28); `canCheck` uses `permits` (row 15); "No packages found" only for `checked` (row 19).
- 2026-12-08 -- Review 1 patch: `tests/software.rs` adds artifact 5's finding before the detail read and asserts the `findings?artifact_id=` items; the e2e findings stub records `artifact_id` (rows 21, 22).
- 2026-12-08 -- Review 1 patch: Playwright auditor palette case without Check again (admin control first; `/api/v1/me` stubbed as auditor); Home with no issue open has no `max-lg:hidden` on its detail (rows 23, 24).
- 2026-12-08 -- Review 1 patch: the fake Syft's second run prints a new `created` and one `dependency-of`; `check_again_requeues_and_records_who` asserts `built_at` and `packages` after the recheck (row 25).
- 2026-12-08 -- Review 1 patch: with several failing connections only the first band's Try again is lime (row 26); `posture.test.ts` writes each gap sentence in full (row 27).
- 2026-12-08 -- Review 1: `anthropic/claude-fable-5-2` answered HTTP 429 on three launches over about 12 minutes, so the four layers ran on the session model (review-model rule). 28 findings: 21 patched by a second worker (the first cannot be re-engaged), 5 rejected, 2 false; none deferred (row 9 adds a DW-109 progress line).
- 2026-12-08 -- Review 1 patch worker: a trail cursor before the Unix epoch is refused too, since Postgres cannot read dates before 4713 BC.
- 2026-12-08 -- After the review patches: `mise run check` exit 0 (test-rust 206/206, Vitest 514/514, api in sync); `mise run check:test-db` 132/132 (604 s), including `software` and `software_check`.
- 2026-12-08 -- Dev (`localhost:8080/readyz` 200; served `index.html` equals `web/build/index.html`, which is newer than every web source): a forged audit-trail cursor with `recorded_us` `i64::MAX` gives 400 `invalid_request`, so the pod serves the patched binary. `GET /api/v1/artifacts` total 472 equals posture `in_scope` 472 (0.68 s for 3 rows). Check again on `stefanprodan/podinfo` 4.0.1 as the admin: 202; step `reading_packages`, then `checking_issues` (10 s), then none (about 70 s); its trail gained `artifact.check_requested` (admin), `sbom.generated` and `scan.completed`; Built 2020-05-28, packages 103 (direct 10, indirect 93), 524 issues. `/software?software=<podinfo 4.0.0>` (not on page 1) opened its detail: Info, Packages, Where it runs and its issue rows as the spec says. Playwright `software.spec.ts` and `home.spec.ts`: 9/9 passed.
- 2026-12-08 -- Build done: spec `done`, sprint status `review`. Linear: INF-41 and INF-265 to INF-272 to In Review with activity notes; `plan --check` exit 0. Not pushed: the loop's close stage runs `mise run e2e`, pushes `develop` and closes the story.
- 2026-12-08 -- Close stage: the dev loop was running (`/api/v1/readyz` 200, schema 17). The pod's `control-plane/src`, `migrations` and `web/build` equal the local files (sha256), the served `index.html` equals `web/build/index.html`, and the `armoury` process is the binary that `cargo watch` built after the last Rust source. So the deployment serves the final patch.
- 2026-12-08 -- Close checks on `srrmurxt` (`9144a302`): `mise run check` exit 0; `mise run e2e` 53/53 (8.6 min), including `software.spec.ts`.
- 2026-12-08 -- Close: the first `jj push --bookmark develop` stopped at `test-tasks` (not part of `mise run check`), so nothing was pushed. `api.test.mjs` "every answer-bearing operation declares the shared provenance block" (ARCH14): five operations tagged `software` returned no `provenance`. Fix in change `kznnwxts`: `getArtifact`, the one Software answer, keeps the `software` tag and its provenance; `listArtifacts`, `listArtifactPackages`, `listArtifactAuditTrail` and `checkArtifact` move to a new `artifacts` tag (as `listFindings` has `findings`); `retryConnection` moves to `connections`, with its handler in `inventory/api.rs`. Routes, roles and bodies do not change. This reverses the Build line that tagged `retryConnection` `software`.
- 2026-12-08 -- Close checks on the final code (`kznnwxts`, `b44a17272304`): `check:test-tasks` 77/77; `mise run check` exit 0 (test-rust 206/206, web 514/514, api in sync); the deployment serves the patch (sources equal, binary rebuilt at 05:25:50 UTC); `mise run e2e` 53/53 (8.3 min).
- 2026-12-08 -- Push: `jj push --bookmark develop` (fast checks, test-tasks 77/77) moved `develop` from `e5319c9a3e8f` to `b44a17272304`.
- 2026-12-08 -- CI run 47997024168 on `b44a17272304`, attempt 1: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. https://github.com/Infantry-Cloud/Armoury/actions/runs/47997024168
- 2026-12-08 -- Closed (closure record `rtkwrlkw`): `sprint-status.yaml` `done`; Linear INF-41 and INF-265 to INF-272 Done with activity notes (marker `done:b44a1727`). DW-96 (the caveat-rule part) and DW-99 move to new owners (Closure). Not pushed: the closure record goes out with the next push.

### Closure (2026-12-08)

Closed under `_bmad/custom/story-lifecycle.md` step 6 (plan `uvrmwxvo`, implementation `srrmurxt`, close fix `kznnwxts`, closure record `rtkwrlkw`).

- Review: Build review layers (four layers on the session model after `anthropic/claude-fable-5-2` answered HTTP 429; 28 findings: 21 patched, 5 rejected, 2 false, none deferred). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open. The close stage fixed one contract defect that the push checks found (ARCH14 tags).
- Local gate on the final code (`b44a17272304`): `mise run check` exit 0; `check:test-tasks` 77/77; `check:test-db` 132/132 (Build); `mise run e2e` 53/53 on the dev deployment (`/api/v1/readyz` 200).
- Push: `develop` moved from `e5319c9a3e8f` to `b44a17272304`.
- CI: run 47997024168 (`b44a17272304`) green on attempt 1, `ci-gate` with CodeQL. https://github.com/Infantry-Cloud/Armoury/actions/runs/47997024168
- Deferred work: DW-62, DW-85, DW-108 and DW-110 resolved (Build). DW-96: the display part is done; the caveat rule moves to `inventory/packages/` and `scan/` (low). DW-99 moves to `inventory/packages/{maven,go,measure}.rs` (low). Open from this story with other owners: DW-109 progress (medium, Story 2.13).

## Review Triage Log

Review 1 (2026-12-08, session model `anthropic/claude-opus-5-5`: `anthropic/claude-fable-5-2` answered HTTP 429 on three tries over about 12 minutes; Blind Hunter (BH), Edge Case Hunter (ECH), Verification Gap (VG), Acceptance Auditor (AA)) on `1636c237..@` (generated code left out of the diff file). No intent gap or bad spec, so no loopback. The implementation worker cannot be re-engaged, so a second worker applies the patch rows.

| # | Finding (layers) | Verdict | Route and evidence |
|---|---|---|---|
| 1 | A failed recheck is invisible: `sbom::store::failed` and `scan::store::not_done` never overwrite a `done` row, `row::step` drops `retryable` jobs and `detail::failure` needs state `failed`, so after Check again a failing Syft or Grype run shows no step and no failure (BH, ECH, AA) | medium | patch: a `retryable` SBOM or scan job of a checked artifact gives the detail `failure` (stage, River's last error, its time, `attempt`, `next_attempt_at`) and the row step `waiting`; served test with a recheck whose Syft fails. "Retries forever" is the existing no-limit retry policy, not a defect |
| 2 | `?software=<id>` not on the loaded page selects the first row; the URL and Back still name the other one (BH, ECH, AA) | medium | patch: the detail query uses `data.software` when set; a 404 falls back to the first row; `aria-current` only on a row that is on the page |
| 3 | The Pager sits inside `Loaded`; a new cursor key is pending, so `Loaded` shows the skeleton, the Pager remounts with no visited cursors and page 2 reads "page 1" with no Previous (VG) | medium | patch: keep the previous page while the next loads (`placeholderData: keepPreviousData` on the paged queries) or keep the visited cursors in the parent; Playwright Next/Previous case with 26 rows |
| 4 | A full last page gets `next_cursor`, so Next opens an empty page "26–25 of 25 · page 2 of 1" (BH, ECH) | low | patch: the Pager shows Next only while `page < pages` |
| 5 | Check again and Try again have no pending guard; a double click appends two `artifact.check_requested` entries that can never be removed (BH, ECH) | low | patch: ignore clicks while the mutation for that ID is pending (not `disabled`: the roles rule) |
| 6 | After a check finishes, the Overview issue rows and "Latest in the audit trail" keep the old data (BH) | low | patch: when the detail's `step` goes from set to unset, invalidate the artifact's part queries |
| 7 | "Direct" means packages that no other package depends on, not the software's own direct dependencies (BH) | low | reject: the spec's recorded rule (Boundaries, migration 0017); renaming it edits the spec |
| 8 | `direct_count` counts packages before `storable()` drops some, so indirect can be too low or negative (BH, ECH, AA) | low | patch: count over the stored packages |
| 9 | `args->>'artifact_id' = ANY($1)` on `river.river_job` uses no index and runs on each list poll (BH) | low | patch: DW-109 progress line (owner Story 2.13 measures it); no code change |
| 10 | A forged audit-trail cursor with an extreme `recorded_us` gives 500, not 400; bad cursors are tested on the list only (BH, ECH, AA) | low | patch: refuse `recorded_us` outside the `jiff` range as `BadCursor`; served 400 cases for `/packages` and `/audit-trail` |
| 11 | `packages.count` is 0 when no SBOM exists, which an API client can read as an empty SBOM (BH) | low | reject: `state` says the artifact is not checked; making `packages` optional changes the contract for no UI need |
| 12 | Check again can run Syft beside an open ordinary SBOM job, and a scan made due now can race the new SBOM (BH, ECH) | low | reject: the duplicate Syft run is harmless; the race needs the retried scan to still run when a minutes-long Syft finishes; the fix adds branches |
| 13 | Try again re-enumerates a healthy connection too and writes no ledger entry (BH) | low | reject: the spec sets Try again as an analyst write without a ledger entry; the band shows only for failing connections |
| 14 | No test runs the Pager navigation; the empty Software case left `surfaces.test.ts` (BH, VG) | low | patch: the Playwright case of row 3; restore `empty('Software', …)` with an empty list stub |
| 15 | `canCheck` repeats the role order that `permits` holds (BH) | low | patch: `canCheck = (role) => permits(role, 'analyst')` |
| 16 | Spec `in-review` against the Change Log line "status stays in-progress" (BH) | false | Build step 4 sets `in-review` when the review starts; step 5 sets the final status |
| 17 | The Packages tab counts SBOM rows while its list pages distinct packages, so the two numbers can differ (ECH) | low | reject: recorded Build decision (Change Log); `inventory.sbom_packages` has no row key to page duplicates stably |
| 18 | `SoftwareTabs` resets the tab cursor on every detail refetch because its effect reads `detail.id` through the prop object (ECH, AA) | low | patch: track the derived `id` |
| 19 | A failed artifact with a `done` SBOM of 0 packages reads "No packages found" instead of "Couldn't check" (ECH) | low | patch: "No packages found" only when the state is `checked` |
| 20 | A failed state with a NULL reason or time gives no failure (ECH) | false | `sboms_reason_check` (0016) and the scans CHECK require `failure_reason` and `failed_at` for the failed statuses |
| 21 | The per-artifact trend filter is untested: only artifact 1 has findings when the detail is read (VG) | low | patch: add the artifact 5 finding before the detail read; the last point stays 2 |
| 22 | `findings?artifact_id=` page rows are not asserted on the server or the client (VG) | low | patch: assert the items are CVE-1 and CVE-2 only; the e2e stub checks the URL has `artifact_id=` |
| 23 | The layout's role filter of palette actions and keys (DW-62) has no test (VG) | low | patch: an auditor case that the palette leaves out Check again |
| 24 | Home's `stacked` (DW-110) is not asserted (VG) | low | patch: Home with no issue open has no `max-lg:hidden` on its detail |
| 25 | The recheck's refresh of `built_at` and `direct_count` is not observed (VG) | low | patch: the fake Syft prints another `created` and a `dependency-of` on its second run; assert the detail |
| 26 | Two failing connections give two lime Try again buttons (AA) | low | patch: lime only in the first band, grey in the others; test with two failing connections |
| 27 | `posture.test.ts` works out its expected ending with the implementation's condition (AA) | low | patch: write each expected sentence in full |
| 28 | `surfaces.test.ts` has no analyst case for Software (AA) | low | patch: add the analyst controls for Software |

## Verification

**Commands:**
- `mise run gen:api` -- generated code in sync
- `mise run check:test-rust`, `mise run check:web`, `mise run check:test-db` -- pass
- `mise run check` -- exit 0

**Manual checks:**
- Dev: `GET /api/v1/artifacts` total equals the posture in-scope count; Check again on one image gives a new `sbom.generated`, `scan.completed` and `artifact.check_requested` entry, and its Built time.
