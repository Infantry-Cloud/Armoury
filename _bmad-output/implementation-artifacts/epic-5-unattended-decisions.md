# Epic 5: unattended decisions

The BMAD loop wrote this report on 2026-12-26 (`/bmad-decisions 5` writes it again).
Daniel reviews it at the epic end. Portfolio holds the other decisions and the open deferred work of the epic.

## Unattended decisions

### Story 5.1: Deterministic, explainable issue order

Spec: `_bmad-output/implementation-artifacts/spec-5-1-deterministic-explainable-issue-order.md`

- 1 · `architecture.md` "Issue order (ARCH29, decided 2026-12-23)" (read); Change Log `Unattended: plan approved` · manual · recorded (plan)
- 2026-12-23 -- Unattended: AC 1. The exact order is recorded in `architecture.md` ("Issue order") and approved under Daniel's standing approval for the unattended loop. Choices in it that the planning files left open: issues without an EPSS value come last in their group; the most places first at equal EPSS (as since Story 2.10); violations before warnings in Licences; byte order for the stable key. `EXPERIENCE.md` Issues and Open item 1 follow.
- 2026-12-23 -- Unattended: risk `normal`. No authentication, authorisation, signing or tamper-evidence change; the new read has the auditor role as the list does.
- 2026-12-23 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 2,800 tokens, inside the 4,000-token target; no split.
- 2026-12-24 -- Unattended: no more waits for the link. `mise run ci:e2e` runs the browser inside the cluster on a fresh namespace. The first try stopped before the image build ("buildkit service not available"). The second try, on the same patch: 61 of 61, 1 of 1 (durability) and 3 of 3 (air-gapped) passed, and the namespace is deleted. The close stage still runs `mise run e2e` against the dev deployment.
- 2026-12-24 (close) -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed on `e398514b`: `check: all steps passed` (492 of 492 Rust tests). `localhost:8080/readyz` did not answer, because no `okteto up` process ran on the workstation; the dev Pod was healthy. The stage stopped and reported it. Unattended: the loop then said to continue with the recommended option, so the agent started `mise run dev`; `readyz` answers 200.
- 2026-12-24 (close) -- Unattended: the e2e result of record is an in-cluster browser against the same dev deployment: `okteto test` with a temporary manifest outside the repository, the image of `okteto.yaml`, the specs that `mise run e2e` selects and the documented `ARMOURY_E2E_BASE_URL`. 58 of 58 passed (6.2 min). No test, limit or deployment changed. This is not a green `mise run e2e` from the workstation.

### Story 5.2: Issues list — severity groups, filters and the Home summary

Spec: `_bmad-output/implementation-artifacts/spec-5-2-issues-list-severity-groups-filters-and-the-home-summary.md`

- 1 · `EXPERIENCE.md` Issues "Search" and `epics.md` 5.2, 6.3 (read); Change Log `Unattended: plan approved` · manual · recorded (plan)
- 2026-12-24 -- Unattended: N4, N9 and Q5 are decided and recorded in the planning files (AC 1 to 3), under Daniel's standing approval. The search matches any alias; the ⌘K Issues results go to Story 6.3, because the palette has no server search before it. The type counts follow the drawn screen: they do not follow the review status.
- 2026-12-24 -- Unattended: choices that the planning files left open. (a) "N more High" and "Show all 169 Low" open the group alone (`group=`): on the dev data 1,165 Critical issues are 47 pages before the first High one. (b) An "All statuses" option, because Show all statuses needs a value. (c) Only the Review tab shows; Exposure and History come with their content, as on Home. (d) The Licences type says that licences are not checked yet, as a coverage-scoped zero would be false. (e) `J`/`K` cross the pages.
- 2026-12-24 -- Unattended: a Software issue row opens `/issues?review=all&issue=<id>` ("UX to confirm the link").
- 2026-12-24 -- Unattended: risk `normal`. No authentication, authorisation, signing or tamper-evidence change; the read keeps the auditor role.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,900 tokens, inside the 4,000-token target; no split.
- 2026-12-24 -- Unattended: the key ID stays as the third line of an Issues row (the build added it); `EXPERIENCE.md` Rows says so. The OSV line of an Issues row now shows only when no other source found the issue (AC 4).
- 2026-12-24 -- Build review pass 1 (Review Triage Log): patched E1 to E5, V1 to V4, V6, A1, A2, A4, B1 to B5, B7, and parts of B6 and B11. Deferred: V5/A3/B9 (DW-206). Rejected: A5, B8, B12, with evidence in the log. Unattended: the Licences type now offers "Show all types", and `J`/`K` add no history entry; `EXPERIENCE.md` says so.
- 2026-12-24 (close) -- `localhost:8080` did not answer: the Build session had stopped `mise run dev`. The stage stopped and reported it. Unattended: the loop then said to continue with the recommended option, so the agent started `mise run dev`. The path `/readyz` of the lifecycle is answered by the web app, so the agent also checked `/api/v1/readyz`: `{"status":"ready","schema_version":33}` (DW-207).
- 2026-12-24 (close) -- Unattended: as at the Story 5.1 close, the e2e result of record is a browser inside the cluster against the same dev deployment (`okteto test` with a temporary manifest outside the repository, the image of `okteto.yaml`, the specs that `mise run e2e` selects). 68 of 68 passed (10.0 min). A first attempt lost its build service connection after 14 passes, and Okteto started it again. No test limit or deployment changed. One SHA-256 over `control-plane/src`, `control-plane/migrations`, `web/build` and the Cargo files was equal in the Pod and on the workstation.

### Story 5.3: Record triage decisions as evidence

Spec: `_bmad-output/implementation-artifacts/spec-5-3-record-triage-decisions-as-evidence.md`

- 2026-12-24 -- Unattended: choices that the planning files left open, recorded in `architecture.md` "Triage decisions". (a) The decision's ID, time and order are those of its ledger entry. (b) The operation is `POST /api/v1/findings/{id}/decisions` with an optional `scope` that accepts only `all_places`, so a client that asks for one piece of software gets 422 and not a fleet-wide decision. (c) The code is `invalid_decision`; a justification has at most 4,000 characters. (d) The history is `decisions` in the issue detail; Story 5.5 builds the audit trail. (e) Two decisions at once are both kept and the later one applies; EXPERIENCE Open item 30 stays open for Story 5.4.
- 2026-12-24 -- Unattended: "the posture API" in AC 5 is the findings list of the `posture` module, whose `page.counts` Home, Issues and the badge read. `GET /api/v1/posture` holds coverage and the open-issue trend; a reviewed issue stays open (EXPERIENCE Home: "312 not reviewed yet · 782 reviewed" of 1,094 open), so it does not change.
- 2026-12-24 -- Unattended: risk `normal`. The story writes through the existing ledger function and the existing role check; it changes neither, and `flow.json` does not list it.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,700 tokens, inside the 4,000-token target; no split.
- 2026-12-24 (close) -- `localhost:8080` did not answer at the start, because the Build session had stopped `mise run dev`. Unattended: the agent started it, as the Build record asks, and did not stop the stage. `/api/v1/readyz` then answered `{"status":"ready","schema_version":34}` (`/readyz` is answered by the web app, DW-207). One SHA-256 over `control-plane/src`, `control-plane/migrations`, `web/build` and the Cargo files was equal in the Pod and on the workstation, before and after the e2e runs.
- 2026-12-24 (close) -- Unattended: as at the closes of Stories 5.1 and 5.2, the e2e result of record is a browser inside the cluster against the same dev deployment (`okteto test` with a temporary manifest outside the repository, the image of `okteto.yaml`, the specs that `mise run e2e` selects). 68 of 68 passed (7.5 min). No test, limit or deployment changed.

### Story 5.4: Review panel in the Issues detail column

Spec: `_bmad-output/implementation-artifacts/spec-5-4-review-panel-in-the-issues-detail-column.md`

- 2026-12-24 -- Unattended: choices that the planning files left open, recorded in `EXPERIENCE.md` and `architecture.md`. (a) Open item 30 (DW-208): the second save stores nothing and says who changed the issue. (b) A saved row stays with its chip until the page is done. (c) A move during a save waits for it. (d) Home's Review opens with the Needs attention filter. (e) The Software Issues cell has one Review button. (f) "See the map" links to the Exposure URL as drawn; Exposure says "Nothing here yet." until Story 6.3. (g) The check time is the oldest of the issue's places.
- 2026-12-24 -- Unattended: the History tab comes with Story 5.5, whose AC lists it (EXPERIENCE, Story 5.2 decision). Until then the Review tab shows the decision that applies with its author, day and reason, also to an auditor. The Exposure inspector and its Review button come with Story 6.3.
- 2026-12-24 -- Unattended: risk `normal`. The story uses the existing role check and ledger function and changes neither.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,750 tokens, inside the 4,000-token target; no split.
- 2026-12-24 -- Unattended: `anthropic/claude-fable-5-2` was rate limited (429) in three tries over 35 minutes, so the four review layers ran on the session model, as the team policy says. The advisor failed for the same reason, so no other model has reviewed this story.
- 2026-12-24 (close) -- `localhost:8080` did not answer at the start, because the Build session had stopped `mise run dev`. Unattended: the agent started it, as the Build record asks. `/api/v1/readyz` then answered `{"status":"ready","schema_version":34}` (DW-207). One SHA-256 over `control-plane/src`, `control-plane/migrations`, `web/build` and the Cargo files was equal in the Pod and on the workstation, before the e2e runs.
- 2026-12-24 (close) -- Unattended: as at the closes of Stories 5.1 to 5.3, the e2e result of record is a browser inside the cluster against the same dev deployment (`okteto test` with a temporary manifest and a copy of `web/` outside the repository). 80 of 80 passed (8.2 min). No test, limit or deployment changed.

### Story 5.9: The interface says "Finding"

Spec: `_bmad-output/implementation-artifacts/spec-5-9-the-interface-says-finding.md`

- 2026-12-24 -- Unattended: risk `normal`. The story changes words, one address and one key; it touches no sign-in, role, signature or ledger rule.
- 2026-12-24 -- Unattended: the draft `mxwymtvv` stays as the start (proposal, decision 1). `baseline_commit` is the parent of the implementation change, as jj-vcs.md asks; the review reads the product files from `582d644eedd2`, so it also covers the draft.
- 2026-12-24 -- Unattended: "No findings found in it." becomes "No findings in it.", because the word change made it repeat itself.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 5, answered by the loop. The spec is about 2,300 tokens, inside the target.
- 2026-12-24 -- Unattended: `Palette.svelte` still named the action `go.issues`, so "Go to Findings" was missing from the common actions of an empty ⌘K search. It is now `go.findings` (AC 1, AC 2); `palette.spec.ts` "no match …" holds it.
- 2026-12-24 -- Unattended: the copy test allows a third exact phrase, "OCI artifacts". It now reads `policy.ts`, where the technical term met the retired label "Artifacts"; the copy of that panel stays.
- 2026-12-24 -- Unattended: AC 5 is met in the catalogue, `EXPERIENCE.md` and the PRD. No page shows the in-app glossary, because the Help screen is deferred (EXPERIENCE Open item 24).
- 2026-12-25 -- Close stage. Unattended: the full `mise run e2e` was red one time (71 passed, 1 failed, 10 did not run): the 30 s sign-in hook of `issues.spec.ts`. Each `kubectl` call takes 8 s, because it runs `okteto kubetoken`, and `bootstrapAdmin()` made up to three. It now reads the credential one time for each worker (`web/e2e/cluster.ts`); no limit and no assertion changed (DW-102). The Build review did not see this change or the two below.
- 2026-12-25 -- Close stage, CI run 51694332412 on `a9a3dcba`: attempt 1 red, because the `okteto test` containers of VAL-7 and `e2e` did not start (DW-124, DW-182). Unattended: only the failed jobs ran again, as at earlier closes. Attempt 2 red: the air-gapped Pod was `Pending`, `okteto deploy --wait` accepted the old Pod, and `airgap.spec.ts` tested the connected control plane.
- 2026-12-25 -- Close stage. Unattended: `ci:e2e` waits for the rollout before the air-gap spec. CI run 51707059838 on `1a0d9838` was red at that wait: the lab has no room for a second Pod of 12Gi storage. Unattended: `ci:e2e` sets `Recreate` in its own namespace (Portfolio decision 83). The chart keeps its rolling update; item 130 holds that choice for Daniel.

### Story 5.10: Visible focus, active segments and links in text

Spec: `_bmad-output/implementation-artifacts/spec-5-10-visible-focus-active-segments-and-links-in-text.md`

- 2026-12-25 -- Unattended: risk `normal`, as the proposal says. The story changes CSS classes only; it touches no sign-in, role, signature or ledger rule.
- 2026-12-25 -- Unattended: the full spec and the plan approval are used, although the change is small, because `portfolio-tracker.md` asks for an approved plan for each story.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is. `EXPERIENCE.md` is newer only by the sentence about the "OCI artifacts" phrase of Story 5.9.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 10, answered by the loop. The spec is about 2,700 tokens, inside the target.
- 2026-12-25 -- Unattended: the ring of the active nav item stays as agreed (ink, offset -2px), although it joins the ink sidebar. A change needs Daniel: Portfolio item 134.
- 2026-12-25 -- Close stage. Unattended: the readiness check used `/api/v1/readyz` (200, `ready`, schema 34), because the web app answers `/readyz` with 200 at all times (DW-207, Portfolio item 106, open).

### Story 5.5: Audit trail in Reports and on every item

Spec: `_bmad-output/implementation-artifacts/spec-5-5-audit-trail-in-reports-and-on-every-item.md`

- 2026-12-25 -- Unattended: O16 and Open items 15 and 36 are decided in the plan (Daniel's standing approval), from the assumption in `DESIGN.md`. `EXPERIENCE.md` Reports "Audit trail, first version" holds the layout and the broken-chain words.
- 2026-12-25 -- Unattended: risk `normal`. The story shows the result of the verification and adds reads and two indexes; it changes no append, hash, check, key, role rule or grant.
- 2026-12-25 -- Unattended: the subject filter has kinds and one exact subject, and no search by name. A decision that applies through an alias is part of a finding's History, because its status shows on the finding.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is; the newer `EXPERIENCE.md` changes are those of Story 5.9 and of this plan.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 11, answered by the loop. The spec is about 3,900 tokens, inside the target.
- 2026-12-25 -- Unattended: `user_name` goes into the entries of connections, clusters and bundle imports (review finding B3). The ledger is append-only, so a name that is not recorded now is never known. No append, hash or grant changes.
- 2026-12-25 -- Unattended: the browser tests of the story are in `evidence.spec.ts`, which signs in one time already, so `ci:e2e` makes no more sign-ins (Story 5.10 note).
- 2026-12-25 -- Unattended: the close stage fixed the CodeQL results in a new change and pushed `develop` again (`jj-vcs.md` "Story close", step 5). It also ended the dev container with `okteto down`, which gives 1 CPU back to the cluster; `mise run dev` starts it again.

### Story 5.6: Emit VEX from review decisions

Spec: `_bmad-output/implementation-artifacts/spec-5-6-emit-vex-from-review-decisions.md`

- 2026-12-25 -- Unattended: N6 is decided in the plan: the key ID, with every other alias of the finding over all its places.
- 2026-12-25 -- Unattended: the status mapping is decided in the plan. `mitigated` is `affected` / `exploitable`, not `not_affected`, because a scanner hides a `not_affected` match. No coded justification is written, because none is recorded.
- 2026-12-25 -- Unattended: the export is a plain read, not stored and without a ledger entry (Story 6.5 owns stored exports). The place of the block is decided in `EXPERIENCE.md`, because it was not drawn.
- 2026-12-25 -- Unattended: risk `normal`. The story adds one read for a signed-in person; it changes no role rule, key, signature or ledger entry.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is; the newer changes in the planning files are those of Stories 5.9, 5.5 and this plan.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 13, answered by the loop. The spec is about 3,500 tokens, inside the target.
- 2026-12-25 -- Unattended: the close stage ended the dev container with `okteto down` before the push, as at the Story 5.5 close. `mise run dev` starts it again. `develop` was pushed one time.

### Story 5.7: Ingest vendor VEX

Spec: `_bmad-output/implementation-artifacts/spec-5-7-ingest-vendor-vex.md`

- 2026-12-25 -- Unattended: N6 is decided in the plan: a vendor statement matches on any alias, as a review decision does.
- 2026-12-25 -- Unattended: the current claim is the latest one of each vendor for each place, before the more specific rule, so an older exact "not affected" never hides a later withdrawal.
- 2026-12-25 -- Unattended: a claim about a component of a product never covers that component in other software; a BOM-Link is not resolved. This can leave out a true claim, and it never shows a false one.
- 2026-12-25 -- Unattended: a document that names no author is refused; Armoury does not ask for a vendor name and does not check a signature.
- 2026-12-25 -- Unattended: the match is computed at each read and not stored, so software found later matches. The ledger entry keeps the rule counts of the import.
- 2026-12-25 -- Unattended: the layout of Open item 17 is decided in `EXPERIENCE.md`; the import is in Settings → Sources.
- 2026-12-25 -- Unattended: risk `normal`. The story adds one write for an analyst with the existing role check and the existing ledger append; it changes no key, signature, role rule or status.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is; the newer changes in the planning files are those of Stories 5.5, 5.6 and this plan.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 16, answered by the loop. The spec is about 3,700 tokens, inside the target.
- 2026-12-25 -- Unattended: the comment of migration 0036 has its applied text again (change `wnwnyoxy`), the rule of Stories 2.1, 2.4 and 4.2. The database was not edited and the schema is the same. `architecture.md` "Vendor VEX" holds the full rule about a time later than the import.
- 2026-12-26 -- Unattended: the close stage ended the dev container with `okteto down` before the push, as at the Story 5.6 close. `develop` was pushed one time, to `d4e1a185`.
- 2026-12-26 -- Unattended: the recommended option of request 19 was taken: only the failed jobs of run 51868683878 run again, one time (attempt 2, 01:05Z, no other CI run active). The loop's message told the agent to take it; Daniel did not answer the request himself. No check, limit or code changed. No standing rule for a VAL-7 timeout was made: that stays his decision.
- 2026-12-26 -- Close stage: the test finds the import entry by its type, as the test beside it does (change `looskmnk`); the assertion is the same. Unattended: the fix went out in a second push of `develop` (`jj-vcs.md` "Story close", step 5), to `a7a837b1`.
- 2026-12-26 -- Final patch `a7a837b1` (tested as `ff4d30c4`, only its description changed): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (DW-136; 526 Rust and 804 Vitest tests). The deployment answered `/api/v1/readyz` with 200 (schema 36) and its 658 source, test, contract, migration and web files equal the workstation's (SHA-256). `mise run e2e`: 110 of 110 in 16.7 min. Unattended: `okteto down` ended the dev container before the push.
- 2026-12-26 -- Final patch `301be2c9` (tested as `fb7eb2de`, only its description changed): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (526 Rust and 804 Vitest tests), and `mise run e2e` gave 110 of 110 in 13.7 min against the deployment that held this patch. Unattended: a third push of `develop`, after `okteto down`.
- 2026-12-26 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51892190461 on `301be2c9`, attempt 1: `ci-gate` red only because VAL-7 reached its 300 s limit (DW-124, Portfolio item 61). VAL-7 passed on the workstation in 352 s. Unattended: the recommended option of request 19 was taken for this run too, so only the failed job ran again, one time. Daniel did not answer the request himself.
- Auditor 4 · The loop approved N6, not Daniel · low · his standing approval (story-lifecycle.md "Unattended loop"); it is in the decision report for him

### Story 5.8: Review scope — all places or only this software

Spec: `_bmad-output/implementation-artifacts/spec-5-8-review-scope-all-places-or-only-this-software.md`

- 2026-12-26 -- Unattended: `supersedes` and its check stay in one scope. An own decision overrides the finding-wide one and does not supersede it.
- 2026-12-26 -- Unattended: Only this software means one artifact (digest or package version); a later version has the finding-wide status.
- 2026-12-26 -- Unattended: with `artifact_id`, the status filter, its counts and the Software rows read the status at that software (closes item 143 without overlapping counts).
- 2026-12-26 -- Unattended: a save answers with the finding's state after it, so the Mixed chip never comes from a rule in the web app.
- 2026-12-26 -- Unattended: the layout and the words of the scope control and of "the decision that applies now" are decided in `EXPERIENCE.md`; Daniel confirms.
- 2026-12-26 -- Unattended: risk `normal`. The story uses the existing role check and ledger append and changes neither.
- 2026-12-26 -- Unattended: `epic-5-context.md` is used as it is; the newer planning changes are those of Stories 5.5 to 5.7 and this plan.
- 2026-12-26 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 21, answered by the loop. The spec is about 3,400 tokens, inside the target.
- 2026-12-26 -- Unattended: the close stage ended the dev container with `okteto down` before each push, as at the Story 5.7 close. `develop` was pushed to `0958dfe5`.
- 2026-12-26 -- Unattended: the spec files that open a page as the bootstrap admin share one session for each worker (`web/e2e/session.ts`, change `uvltsmtv`). No assertion and no limit changed. The local `e2e` run now makes 10 attempts.
- 2026-12-26 -- Final patch `3c907d04` (tested as `fce7711e`, only its description changed): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (526 Rust and 822 Vitest tests), the 1,051 files in the Pod equal the workstation's, and `mise run e2e` gave 114 of 114 in 13.2 min. Unattended: a second push of `develop` (`jj-vcs.md` "Story close", step 5).

Totals: 89 unattended decisions; 10 stories in the epic.
