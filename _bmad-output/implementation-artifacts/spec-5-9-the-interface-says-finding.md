---
title: 'Story 5.9: The interface says "Finding"'
type: 'feature'
created: '2026-12-24'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '6a81b569abf119684afb234e6c1216cf4083718e'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/web/README.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Armoury says "Issue" where the PRD, the API and Infra say "Finding". A person who uses both products must translate.

**Approach:** Keep the unreviewed draft of this story (jj change `mxwymtvv`, an ancestor of `@`), close its gaps, and review the full product range from its parent `okzryvvv` (`582d644eedd2`). Source: `sprint-change-proposal-2026-12-24.md`, approved by Daniel on 2026-12-24 (Portfolio decision 71).

## Acceptance Criteria (from epics.md, Story 5.9)

1. **Given** any page, in both themes, for each role **When** it renders **Then** the sidebar, page title, summary, filters, tabs, group and empty sentences, buttons, ⌘K palette, keyboard map, announcements and accessible names say "Finding" or "Findings" and never "Issue" for this thing; sentences use lower case ("3 findings") (UX-DR33, UX-DR47) **And** the sentences that the server writes for the screen say the same (caveats, order explanation, refusals) **And** "GitHub issue", the verb in "issues their tokens" and the OIDC "issuer" do not change.
2. **Given** the same data before and after the change **When** Home, Findings and Software render **Then** the rows, numbers, filters, order, groups and review flow are the same (UX-DR11, UX-DR16, UX-DR39).
3. **Given** an old link to `/issues` with any query **When** a signed-in person opens it **Then** the browser shows `/findings` with the same query, and Back does not return to `/issues` **And** the parameters keep their names (`review`, `type`, `q`, `group`, `issue`, and `tab=issues` in Software).
4. **Given** single-key shortcuts are on **When** the person presses `g` and then `f` **Then** Findings opens, and the nav letters and the keyboard map show `f` **And** `g` and then `i` does nothing (UX-DR7).
5. **Given** the glossary in the app, in EXPERIENCE.md and in the PRD **When** a person reads "Finding" **Then** it says: one vulnerability or licence in one package version, across all its places; the API calls this row a finding group, and there a finding is one match in one place.
6. **Given** the message catalogue **When** a string uses "Issue" or "Issues" as a label **Then** the copy test fails; it reads every catalogue file, including `policy.ts` and `review.ts`.
7. **Given** the API contract and the database **When** this story is done **Then** `api/openapi.yaml`, the generated code and the migrations are unchanged.

## Boundaries & Constraints

**Always:** Only words, one address and one key letter change. Sentences use lower case ("3 findings"). A count for each place says "places", never "findings". The copy test names each exception word for word.

**Never:** No rename of internal code (`lib/issues`, `Issue*.svelte`, `data-issue-*`, message keys, `row-y-issues`), of API fields, codes, URL parameters or `tab=issues`. No change to `api/openapi.yaml`, generated code or migrations. No change to look, focus or underlines (Story 5.10). No edit of stored evidence or of closed specs.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Old link, every parameter | `/issues?review=all&type=vulnerabilities&q=pkg&group=high&issue=i4` | `/findings` with the same query, byte for byte | N/A |
| Old link, no query | `/issues` | `/findings` | N/A |
| Back after an old link | Home, then an old link, then Back | Home; `/issues` is not in the history | N/A |
| Old shortcut | `g`, then `i` | Nothing: the page and the focus stay | N/A |
| Label in the catalogue | "Issues", "One Issue" | The copy test fails | N/A |
| Not the label | "GitHub issue", "issues their tokens", "OIDC issuer" | The copy test passes | N/A |

</frozen-after-approval>

## Code Map

Done in the draft, to review and not to redo:

- `web/src/lib/messages/*.ts` -- the visible words. `web/src/lib/design/nav.ts` -- address `/findings`, key `f`; the palette ID `go.findings` follows from it.
- `web/src/routes/(app)/findings/` -- the moved surface. `web/src/routes/(app)/issues/+page.ts` -- only the redirect (308, `url.search` kept).
- `control-plane/src/posture/caveats.rs`, `posture/issues/api.rs`, `ranking/mod.rs`, `triage/api.rs` -- the server sentences. `posture/mod.rs` "an issue rank" and two `tracing` lines go to the log only and stay.
- `prd.md`, `EXPERIENCE.md`, `DESIGN.md`, `architecture.md`, `epics.md`, `web/README.md` -- done by Correct Course and `xplkmqrk`.

Gaps that are still open:

- `web/src/lib/messages/connections.ts:55` -- the draft wrote "creates their tokens"; the verb "issues" must come back.
- `web/src/lib/messages/catalogue.test.ts` `catalogueStrings()` -- a fixed list without `policy.ts` and `review.ts`; "Issues" is retired without exceptions, so the verb fails.
- `web/src/lib/messages/catalogue.ts` `GLOSSARY` -- "Findings / finding" does not name the finding group. The list has no screen yet (Help is not built), as before this story.
- `web/src/lib/messages/software.ts:147` -- "No findings found in it." repeats a word.
- `web/e2e/issues.spec.ts` "the old address /issues …" -- two of five parameters, and no Back. No test shows that `g` then `i` does nothing.
- `AGENTS.md:109` -- "the Issues badge".

## Tasks & Acceptance

**Execution:**
- [x] T1 `web/src/lib/messages/connections.ts` -- put "issues their tokens" back -- AC 1.
- [x] T2 `web/src/lib/messages/catalogue.test.ts` -- read every `.ts` file of the folder except tests and the guard, so a new file cannot be missed; allow the two exact phrases; add the cases of the matrix -- AC 6.
- [x] T3 `web/src/lib/messages/catalogue.ts` -- the glossary term says what AC 5 says; a test holds it -- AC 5.
- [x] T4 `web/src/lib/messages/software.ts` -- "No findings in it." -- AC 1.
- [x] T5 `web/e2e/issues.spec.ts`, `web/src/lib/command/keymap.test.ts` or `web/e2e/palette.spec.ts` -- the five parameters, Back, and `g` then `i` -- AC 3, AC 4.
- [x] T6 `AGENTS.md` -- the word at line 109 -- keeps the layout true.
- [x] T7 Search the web app, the server sentences and the rendered pages on the dev deployment for a visible "issue" that is left -- AC 1.
- [x] T8 Run the Rust tests of the changed sentences, which the draft never ran (`check:test-db`, filtered), and the browser tests -- AC 1, AC 2.

**Deferred work:** Portfolio has no open item that this story owns. Open items in files that it touches keep their owners: DW-109 (findings read speed, Daniel), DW-206 (5.8), DW-102 (slow first page load in e2e), DW-177 and DW-173 (`AGENTS.md` layout). None is changed here.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|---|---|---|---|
| 1 | `catalogue.test.ts` "no catalogue string holds a retired label …", "the copy test reads every catalogue file" (the verb); `surfaces.test.ts`, `home.test.ts`, `software-detail.test.ts`, `filters.test.ts` (empty sentences); caveats: `posture/caveats/tests.rs`, `feed_sources.rs`, `feed_updates.rs`, `enrichment_failures.rs`; order: `ranking/mod.rs` tests, `issue_detail.rs`; refusals: `issues.rs`, `issue_detail.rs`, `decision_refusals.rs`; T7 on the dev deployment, both themes, as admin (the auditor: `surfaces.test.ts`, `issues-list.test.ts`) | web unit; Rust unit; served binary + test DB; manual | passed |
| 2 | `needs-attention.test.ts`, `issues-list.test.ts`, `reviewed-issues.test.ts`, `software.test.ts`, `web/e2e/issues.spec.ts`, `web/e2e/review.spec.ts`: in the diff the data and the numbers stay, only words and addresses change | web unit; e2e (stub) | passed |
| 3 | `web/e2e/issues.spec.ts` "the old address /issues …" (five parameters, Back, no query); `layout.test.ts` "the old address /issues…" (encoded characters); Software `tab=issues`: `issues.spec.ts` "a Software finding row …" | e2e (stub); web unit | passed |
| 4 | `web/e2e/palette.spec.ts` "g then f …", "g then i …"; `keymap.test.ts` "g then i …" and the keyboard map; `nav.test.ts` (nav letters); `settings.test.ts` (`g f` in the map) | e2e; web unit | passed |
| 5 | `catalogue.test.ts` "the glossary says what a finding is …"; manual: `EXPERIENCE.md` Glossary, `prd.md` Glossary | web unit; doc | passed; no page shows the app glossary yet (Help, EXPERIENCE Open item 24) |
| 6 | `catalogue.test.ts` "the copy test fails …", "the copy test reads every catalogue file" | web unit | passed |
| 7 | `jj diff --from 582d644eedd2 --to @` of `api`, `proto`, `control-plane/migrations` and the generated folders; `check:api` | manual; gate | passed: no difference |

## Implementation Notes

## Spec Change Log

- 2026-12-24 -- Unattended: risk `normal`. The story changes words, one address and one key; it touches no sign-in, role, signature or ledger rule.
- 2026-12-24 -- Unattended: the draft `mxwymtvv` stays as the start (proposal, decision 1). `baseline_commit` is the parent of the implementation change, as jj-vcs.md asks; the review reads the product files from `582d644eedd2`, so it also covers the draft.
- 2026-12-24 -- Unattended: "No findings found in it." becomes "No findings in it.", because the word change made it repeat itself.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 5, answered by the loop. The spec is about 2,300 tokens, inside the target.
- 2026-12-24 -- Unattended: `Palette.svelte` still named the action `go.issues`, so "Go to Findings" was missing from the common actions of an empty ⌘K search. It is now `go.findings` (AC 1, AC 2); `palette.spec.ts` "no match …" holds it.
- 2026-12-24 -- Unattended: the copy test allows a third exact phrase, "OCI artifacts". It now reads `policy.ts`, where the technical term met the retired label "Artifacts"; the copy of that panel stays.
- 2026-12-24 -- Unattended: AC 5 is met in the catalogue, `EXPERIENCE.md` and the PRD. No page shows the in-app glossary, because the Help screen is deferred (EXPERIENCE Open item 24).
- 2026-12-24 -- Build review pass 1 (Review Triage Log): 17 rows. Patched: 10 rows. Rejected with evidence: the `COMMON` list, the file sizes, the open results, the glossary screen, the old history entry. Deferred: the word in the contract descriptions and the chart README (Portfolio item 127, Story 5.8). The implementation subagent could not be continued, so the Build session applied the patches.
- 2026-12-24 -- Dev deployment (`localhost:8080`, real data; the served `index.html` equals `web/build`): a scan of the text, titles and accessible names of 19 addresses, ⌘K and the keyboard map, in Light and Dark, as admin, found no "issue". `/issues?review=all&type=vulnerabilities&q=lib&group=high&issue=zz%20y` gave `/findings` with the same query, and Back gave Home. The 404 and the 400 of `/api/v1/findings` say "finding".
- 2026-12-24 -- Database tests (`check:test-db`, filtered): 33 of 33 passed on the changed sentences, then 8 of 8 on the refusal patches. Not the full step (DW-169).
- 2026-12-24 -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` after the review patches: all steps passed (DW-136).
- 2026-12-24 -- `mise run e2e` from the workstation: **red**, 38 passed, 4 failed, 40 did not run. Each failure is the 30 s limit of the sign-in hook, which reads the password with `kubectl` (one call took 8 s; DW-102). Run again by file: `issues` and `palette` 32 of 32, `a11y` 10 of 10, and `policy` 2 of 2 only with `--timeout 120000` (it failed two more times at 30 s; this story does not change that spec). So each spec passed on the final patch, but no single full run is green.
- 2026-12-24 -- Build ends: spec `done`, Portfolio `review`. The session stops its `mise run dev`, so the close stage must start it. No push.
- 2026-12-25 -- Close stage. Unattended: the full `mise run e2e` was red one time (71 passed, 1 failed, 10 did not run): the 30 s sign-in hook of `issues.spec.ts`. Each `kubectl` call takes 8 s, because it runs `okteto kubetoken`, and `bootstrapAdmin()` made up to three. It now reads the credential one time for each worker (`web/e2e/cluster.ts`); no limit and no assertion changed (DW-102). The Build review did not see this change or the two below.
- 2026-12-25 -- Close stage, CI run 51694332412 on `a9a3dcba`: attempt 1 red, because the `okteto test` containers of VAL-7 and `e2e` did not start (DW-124, DW-182). Unattended: only the failed jobs ran again, as at earlier closes. Attempt 2 red: the air-gapped Pod was `Pending`, `okteto deploy --wait` accepted the old Pod, and `airgap.spec.ts` tested the connected control plane.
- 2026-12-25 -- Close stage. Unattended: `ci:e2e` waits for the rollout before the air-gap spec. CI run 51707059838 on `1a0d9838` was red at that wait: the lab has no room for a second Pod of 12Gi storage. Unattended: `ci:e2e` sets `Recreate` in its own namespace (Portfolio decision 83). The chart keeps its rolling update; item 130 holds that choice for Daniel.
- 2026-12-25 -- Close stage, final patch `06c11e53`: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (DW-136). `mise run e2e` against `mise run dev`, which served the same `index.html` as `web/build`: 82 of 82 in 11.5 min.
- 2026-12-25 -- CI: https://github.com/Infantry-Cloud/Armoury/actions/runs/51716642802 on `06c11e53`, attempt 1: `ci-gate` green, with `fast`, `cluster` (database tests 324 of 324), `codeql` and `e2e` (85, durability 1, air-gap 3). The story has no open item in Portfolio. Story closed.

## Review Triage Log

Pass 1, 2026-12-24: four layers on `anthropic/claude-fable-5-2`, over the product files from `582d644eedd2`.

| Finding | Claim | Verdict | Evidence and route |
|---|---|---|---|
| Blind 1, Edge 1, Auditor 5 | `issues.ts` `none`: "No findings found." repeats itself | low | real at `/findings?review=all` with an empty list; the word change caused it. Patched: "No findings.", with a test for both forms |
| Blind 2 | The copy test lets "This issue’s places" pass | medium | real: the lookahead rejected an apostrophe after the word. Patched: the apostrophe left the lookahead, with a new case |
| Blind 3, Auditor 9 | `charts/armoury/README.md` and `values.yaml` say "issue" | low | real; operator documents are not pages, sentences of the screen or the catalogue. Deferred: Portfolio item for Story 5.8 |
| Blind 4, Gap 1, Auditor 2 | No test reads the words of the server refusals | medium | real: the tests read only the code, and the 400 sentence reaches the Findings list. Patched: `issues.rs`, `issue_detail.rs`, `decision_refusals.rs` |
| Blind 5, Auditor 7 | Only a browser test covers the redirect, with no encoded character | low | real for "any query". Patched: a case in `layout.test.ts`. The palette part: see Blind 6 |
| Blind 6 | `COMMON` in `Palette.svelte` repeats the action IDs | low | rejected: this form is older than the story, and `palette.spec.ts` expects "Go to Findings" in that list |
| Blind 7 | The redirect comment names the superseded proposal | low | real. Patched |
| Blind 8 | Two test files are near the 500-line limit | low | rejected: both are below it (497 and 490 lines) and `check/lob` passes; a split now has no reader. The next story that adds a case splits the file |
| Blind 9, Auditor 8 | T7, T8 and the results were open | false | the review ran before those steps; they are recorded below |
| Blind 10 | The contract descriptions say "issue" | low | real; AC 7 keeps the contract. Deferred: the same Portfolio item |
| Blind 11, Auditor 3 | No page shows the in-app glossary | low | true before this story too: the Help screen is deferred (UX-DR44, EXPERIENCE Open item 24), which already records it. No new item |
| Edge 2 | Back into an `/issues` history entry from before the upgrade keeps the old address in the bar | low | rejected: only in a tab that stayed open over the upgrade; the page is right, and the next move writes the address. The fix adds a guard |
| Edge 3, Auditor 4 | "OCI artifacts" is a third allowed phrase | low | real as a missing record: the Change Log had it, EXPERIENCE did not. Patched: one sentence at "Retired labels" |
| Gap 2 | No test sees the focus after a move that waited for a save (`save-gate.ts`) | medium | pre-verified; the route ID changed here. Patched: `review.spec.ts` checks that the clicked row keeps the focus |
| Gap 3 | `posture.ts:120` quotes the old sentence | low | real. Patched |
| Auditor 1 | No test holds the verb in `clusters.readOnly` | medium | real: the draft lost it and nothing failed. Patched: `catalogue.test.ts` names the sentence |
| Auditor 6 | The AC 4 row names the wrong test for the keyboard map | low | real, in the spec only. Corrected when the results were filled in |

## Verification

**Commands:**
- `mise run check` -- expected: all steps pass.
- `mise run check:test-db` filtered to the changed sentences -- expected: pass.
- `mise run e2e`, at least `issues`, `palette`, `review`, `home`, `shell`, `a11y` -- expected: pass.

**Manual checks:**
- On `localhost:8080`: Home, Findings, Software (each tab), Settings panels, ⌘K and the keyboard map, in Light and Dark, show no "Issue" for this thing.

**Who runs what:** the implementer does T1 to T6 and the source search of T7, with `mise run check:web` as the proof. The Build session owns `mise run dev`, the browser part of T7, T8 and `mise run check`: do not start or stop the deployment. Use jj read-only, never git. Never print a kubeconfig, a token or a password (DW-212).
