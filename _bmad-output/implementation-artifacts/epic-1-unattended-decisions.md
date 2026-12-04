# Epic 1: unattended decisions and open deferred work

The BMAD loop wrote this report on 2026-12-04 (`/bmad-decisions 1` writes it again).
Daniel reviews it at the epic end (retro DD-2). Each decision is in the spec Change Log or review findings.

## Unattended decisions

### Story 1.3: Sign in with the bootstrap admin

Spec: `_bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md` (high risk)

- 2026-12-04 -- Unattended: kept the full spec (about 3,100 tokens, above the 1,600 target). Reason: the ACs come from `epics.md`, and a split changes story scope, which needs Correct Course. Risk: a long spec for the implementation agent; the Code Map keeps it navigable.
- 2026-12-04 -- Unattended: no Open Questions. The rate-limit store, the source-address key and the default username are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop"). Status `ready-for-dev`. High risk: the next step is `bmad-testarch-atdd` with this spec path; Build resumes after it.
- 2026-12-04 -- Unattended: a missing body field expects 422, not the 400 in the matrix. Reason: the generated rust-axum `Json` extractor (v7.27.0 template, checked) answers 422, and generated code must not change. An over-length field expects 400.
- 2026-12-04 -- Unattended: the tests are real failing tests, not the stock `test.skip()` scaffolds. Reason: the team ATDD override requires that every test can fail and shows a failing result.
- 2026-12-04 -- Unattended: review findings 6 (rotation) and 8 (IPv6 key) go to `deferred-work.md` with their recommended fixes, because each changes the captured intent.
- 2026-12-04 -- Unattended: the review ran on one diff of 3,491 lines, not in chunks. Reason: a chunked review needs follow-up runs, and the loop has none.
- 2026-12-04 -- Unattended: "Apply every patch" (the first option). The sign-out finding had two possible fixes; the recommended one is applied: only a 401 answer to `DELETE /api/v1/sessions/current` clears the cookie, so a short database failure does not end every browser session.
- 6 · A new bootstrap password does not end existing sessions (BH) · medium · defer · Real; rotation is outside the captured intent. Unattended: deferred with the recommended fix.
- 8 · IPv6 clients get one bucket per address; the maps have no hard cap (BH, ECH) · medium · defer · Real. The frozen intent keys on "the TCP peer address"; a /64 key needs Daniel. Unattended: deferred with the recommended fix.

### Story 1.4: Declarative OIDC sign-in and role-based access

Spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md` (high risk)

- 2026-12-04 -- Unattended: kept the full spec (about 4,000 tokens, above the 1,600 target). Reason: the ACs come from `epics.md`, and a split changes story scope, which needs Correct Course. Risk: a long spec for the implementation agent; the Code Map keeps it navigable.
- 2026-12-04 -- Unattended: no Open Questions. The OIDC crate, the `http` issuer rule, the role refresh at sign-in, the OIDC test level and the double session read are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop"). Status `ready-for-dev`. High risk: the next step is `bmad-testarch-atdd` with this spec path; Build resumes after it.
- 2026-12-04 -- Unattended: kept real failing tests, without `#[ignore]` or `test.skip`. The advisor suggested them; the team override and the Story 1.3 precedent require tests that fail. All Rust tests compile; only the new tests fail.
- 2026-12-04 -- Unattended: the fake IdP signs with `aws-lc-rs` (RSA key made at run time) and encodes with `base64 =0.22.1`. Both were already in the control plane's dependency graph, so `Cargo.lock` gains no new package and cargo deny is unchanged. The RBAC route test uses session rows that the test stores, so it needs no IdP. `Store` moved from `sessions.rs` to `blackbox/database.rs` (its third use).
- 2026-12-04 -- Unattended: findings 15-17 (address budget shared with SSO, unlimited callback, JSON 429 page) touch the frozen address-limit constraint, so they are deferred to `deferred-work.md` for Daniel instead of a loopback.
- 2026-12-04 -- Unattended: the diff has 8,673 lines (4,679 without generated code, `Cargo.lock` and planning files), above the 3,000-line limit, so the review used file groups (first option): the three hunters ran on each of three groups (RBAC and contract, OIDC, chart and web), and the acceptance auditor on the whole diff. All groups ran in this session.
- 2026-12-04 -- Unattended: checkpoint of step 1 confirmed; "Apply every patch" taken for the 23 patch findings (first option); verdict `code_review: 'passed'`. The story stays `review` in `sprint-status.yaml` until closure.
- 15 · SSO starts share the address budget, so an outage can lock out the bootstrap admin · medium · intent_gap -> defer · The frozen constraint makes `authorize` count against the sign-in address limit. Unattended: deferred to `deferred-work.md` for Daniel.
- 16 · The callback has no limit and its flow cookie is unauthenticated (outbound amplification) · medium · intent_gap -> defer · Confirmed by two layers. The fix (limit vs. MAC) is not settled by the spec and interacts with #15. Unattended: deferred.
- 17 · Raw JSON 429 page for a browser SSO start · medium · intent_gap -> defer · Fix changes the `startOidcSignIn` contract; tied to #15. Unattended: deferred.

### Story 1.5: Design tokens and the Light and Dark themes

Spec: `_bmad-output/implementation-artifacts/spec-1-5-design-tokens-and-the-light-and-dark-themes.md`

- 2026-12-04 -- Unattended: kept the full spec (about 3,600 tokens, above the 1,600 target). Reason: the ACs come from `epics.md`, and a split changes story scope, which needs Correct Course.
- 2026-12-04 -- Unattended: no Open Questions. The opacity rule, the global `tabular-nums` and the first-paint light canvas are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.

### Story 1.6: App shell, sidebar navigation and the empty Home page

Spec: `_bmad-output/implementation-artifacts/spec-1-6-app-shell-sidebar-navigation-and-the-empty-home-page.md`

- 2026-12-04 -- Unattended: kept the full spec (above the 1,600-token target). Reason: the ACs come from `epics.md`, and a split changes story scope, which needs Correct Course.
- 2026-12-04 -- Unattended: no Open Questions. The empty-surface copy, the auditor test scope, the inert search button, the shortcut list deferral and `/settings` without a redirect are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.

### Story 1.7: Accessibility, message catalogue and responsive baseline

Spec: `_bmad-output/implementation-artifacts/spec-1-7-accessibility-message-catalogue-and-responsive-baseline.md`

- 2026-12-04 -- Unattended: kept all goals at the multi-goal check and the full spec above the 1,600-token target (recommended). Reason: the ACs come from `epics.md` as one story, and a split changes story scope, which needs Correct Course.
- 2026-12-04 -- Unattended: no Open Questions. The rail width, the Back behaviour, the heuristic ceiling and the 200% text method are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.

### Story 1.8: Command palette and keyboard map

Spec: `_bmad-output/implementation-artifacts/spec-1-8-command-palette-and-keyboard-map.md`

- 2026-12-04 -- Unattended: EXPERIENCE Open item 13 settled in EXPERIENCE.md in this planning change (recommended values, marked for Daniel to confirm), because the AC requires it before Build. See Decisions.
- 2026-12-04 -- Unattended: no Open Questions remain; the open item, the letter caps and the shortcut default are under Decisions.
- 2026-12-04 -- Unattended: kept the full spec above the 1,600-token target (about 3,400 tokens; recommended, as in Story 1.7). Reason: the ACs come from `epics.md` as one story, and a split changes story scope, which needs Correct Course. Risk: a long spec for the implementation context.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.
- 2026-12-04 -- Unattended: `J` with no Settings panel open (`/settings`) opens the first panel; `K` there does nothing. Letters match in either case (`J` or `j`).
- 2026-12-04 -- Unattended: the no-match common actions sit under a "Common actions" heading with its count; "Switch theme…" has the keywords Light and Dark; the theme page marks the current theme with a check and "Current". The Keyboard shortcuts view keeps an empty, hidden list for the input's `aria-controls`, and its map is a focusable named region so the keyboard can scroll it (axe `scrollable-region-focusable`).

### Story 1.9: Banned-pattern guards

Spec: `_bmad-output/implementation-artifacts/spec-1-9-banned-pattern-guards.md`

- 2026-12-04 -- Unattended: the lime logo is kept and named as a sidebar job, marked for Daniel to confirm (see Decisions).
- 2026-12-04 -- Unattended: no Open Questions remain; the logo and the test approach are under Decisions.
- 2026-12-04 -- Unattended: kept the full spec above the 1,600-token target (about 2,800 tokens; recommended, as in Stories 1.7 and 1.8). Reason: the ACs come from `epics.md` as one story, and a split changes story scope, which needs Correct Course. Risk: a long spec for the implementation context.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", the first option). Status `ready-for-dev`.

## Open deferred work from this epic

| ID | Severity | Owner | Summary |
| --- | --- | --- | --- |
| DW-01 | medium | retro AI-6 (ESLint `no-eval` rules) | CodeQL does not scan `.svelte` script blocks |
| DW-02 | low | retro AI-7 | `ci:e2e` deploys the PR preview from the branch tip, not the SHA |
| DW-03 | low | retro AI-8 (generated-code exemption) | Generated rust-axum crate outside the workspace lints |
| DW-07 | low | retro AI-7 | `ci.yml` has no `concurrency` group |
| DW-12 | low | retro AI-7 (lob gaps) | `check/lob` gaps (R2 `expect`, R8 path test, skipped folders) |
| DW-13 | low | `.pi/extensions/readiness-enforce.ts` | The readiness guard fails open |
| DW-14 | low | `mise-tasks/push` | `mise run push` checks the working copy, not the pushed revision |
| DW-16 | low | retro AI-8 | Stale CodeQL rows in the readiness doc; `SECURITY.md` fork wording |
| DW-18 | high | Story 2.1 (AC retro S1) | Bundled SeaweedFS ports without authentication |
| DW-19 | low | Story 10.4 | Default DNS egress rule proven by render only |
| DW-20 | low | Story 10.4 | Migration Job under the egress policy proven by render only |
| DW-22 | medium | retro AI-5 (Epic 2 chart story, P6) | The `pre-upgrade` migration hook deadlocks some upgrades |
| DW-24 | low | Story 10.3 | No `imagePullSecrets` for a private registry mirror |
| DW-25 | medium | Story 6.1 (first graph story) | The application login cannot create new AGE labels |
| DW-26 | medium | retro AI-5 (Epic 2 chart story, P5) | `lookup` under `helm template` makes new passwords on each sync |
| DW-27 | medium | Story 2.1 | Bucket creation does not retry an S3 5xx at start (unverified) |
| DW-28 | medium | retro AI-11 | Four HIGH test-quality findings in the Story 1.2 tests |
| DW-29 | medium | retro AI-5 (first ingress story, S8) | No trusted-proxy support for the sign-in address limit |
| DW-30 | medium | retro AI-5 (auth hardening, S6) | A new bootstrap credential does not end existing sessions |
| DW-31 | medium | retro AI-5 (auth hardening, S8) | IPv6 address limit per address and no key cap |
| DW-32 | low | retro AI-8 (P3) | `AGENTS.md` layout misses `auth/` and `lib/auth/` |
| DW-33 | low | retro AI-5 (Epic 2 chart story, P5) | No test that `helm upgrade` keeps the bootstrap admin password |
| DW-34 | low | retro AI-6 | No test for the insecure-origin warning and the sign-out alert |
| DW-35 | low | retro AI-8 (helm rule) | The chart test reads the NOTES template, not the rendered NOTES |
| DW-36 | medium | retro AI-5 (auth hardening, S3) | SSO starts share the bootstrap admin's address budget |
| DW-37 | medium | retro AI-5 (auth hardening, S4) | OIDC callback without a limit; flow cookie not signed |
| DW-38 | low | retro AI-5 (auth hardening, S5) | Raw JSON 429 page on an SSO start |
| DW-39 | low | retro AI-8 (C7) | `operations.json` is outside the generated-code guards |
| DW-40 | medium | Story 10.3 (S9) | OIDC cannot trust an IdP with a private CA |
| DW-41 | medium | retro AI-5 (auth hardening, S7) | An OIDC session keeps its role after a configuration change |
| DW-42 | low | Story 2.2 (first operation above `auditor`) | No served-router test for a 403 below a route's role |
| DW-44 | low | retro AI-8 (P4) | Undefined shadcn variables |
| DW-45 | medium | retro AI-7 (D3) | `mise run dev` does not migrate or rebuild the web app |
| DW-48 | low | retro AI-6 (F2, F5) | No test that sign-out clears the query cache |
| DW-50 | medium | retro AI-6 (E5) | `cn()` drops the Armoury type sizes |
| DW-52 | low | `control-plane/tests/sign_in.rs` | Flaky sign-in address-limit test (connection reset) |

Totals: 40 unattended decisions; 36 open deferred entries; 9 stories in the epic.
