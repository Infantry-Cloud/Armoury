# Deferred work

> **Read-only history since 2026-12-24.** Open work is in Portfolio (project `armoury`, items); the rules are in
> `_bmad/custom/portfolio-tracker.md`. All 112 entries that say `open` below were moved there with their `DW` number.
> A status below is the status of that day. Do not add or change an entry here.

The ledger of deferred findings (`_bmad/custom/story-lifecycle.md` "Deferred work"). Each entry has an
ID, a status and an owner. Statuses: `open`, `resolved`, `superseded`, `duplicate`, `accepted`. The
owner is a story, a retro action item (`retro AI-<n>`) or a path. Never delete an entry: close it with
a status and a `Resolution` line. Converted from the free-text list on 2026-12-04 (retro AI-4).

## DW-01: CodeQL does not scan `.svelte` script blocks

- Status: open
- Owner: retro AI-6 (ESLint `no-eval` rules)
- Source: Story 1.1, Build (2026-11)
- Severity: medium
- Detail: CodeQL does not scan script blocks in `.svelte` components, so UI surfaces bypass the SAST gate. Evidence: An injected `eval(location.hash)` in a `.svelte` file produced no result (Decision 12); a compensating ESLint rule or a CodeQL workaround is needed before UI stories (1.5+).

## DW-02: `ci:e2e` deploys the PR preview from the branch tip, not the SHA

- Status: accepted
- Owner: retro AI-7
- Source: Story 1.1, Build (2026-11)
- Severity: low
- Resolution: Daniel (2026-12-04): the `ci.yml` `concurrency` group cancels the older run of a pull request, so no run reports on code that it did not test; `ci:e2e` keeps the branch deploy (retro AI-7 to AI-11 cleanup, 2026-12-04).
- Detail: `ci:e2e` deploys the PR preview from the branch tip, not the checked-out `GITHUB_SHA`, so a push during the run tests other code. Evidence: `mise-tasks/ci/e2e` passes `--branch "$GITHUB_HEAD_REF"`; AC-13 specifies the branch, so a SHA-pinned deploy needs a contract change.

## DW-03: Generated rust-axum crate outside the workspace lints

- Status: resolved
- Owner: retro AI-8 (generated-code exemption)
- Source: Story 1.1, Build (2026-11)
- Severity: low
- Resolution: `AGENTS.md` records the generated-code exemption from the `unwrap`/`expect` rule (R2) (retro AI-7 to AI-11 cleanup, 2026-12-04).
- Detail: The generated rust-axum server crate (`armoury-httpapi`) is outside the workspace lints and calls `.unwrap()` on the request path. Evidence: `control-plane/src/httpapi/server/generated/src/server/mod.rs:71,98,108`; generated code cannot be edited, so R2 needs a recorded generated-code exemption in AGENTS.md or a different generator template.

## DW-04: `check/codeql` may pass with a missing language database

- Status: resolved
- Owner: Story 1.1
- Source: Story 1.1, Build (2026-11-20)
- Severity: medium
- Resolution: retro AI-1 (change `ukqpknlw`): the step counts the databases per language.
- Detail: the step counts the analysed databases and fails below one per language (`codeql.test.mjs`). `check/codeql` may pass when a language database is missing, because it skips folders without `codeql-database.yml`. Evidence: Unverified (maybe-false, medium if true); settle it by forcing one extractor to fail under `--db-cluster` and checking whether the step still prints "no results".

## DW-05: Agent-readiness tables describe phase 3 items as current

- Status: superseded
- Owner: Story 1.1
- Source: Story 1.1, code review (2026-11-30)
- Severity: low
- Resolution: SD-18 and SD-21 rewrote the gate and CI tables (2026-12-03, 2026-12-04).
- Detail: `docs/agent-readiness.md` CI design and Aggregate gate tables state phase 3 items (`contracts` job, report uploads, gitleaks full history, `cargo deny`, `npm audit signatures`) as current. Owner: Vera, at the RV hand-over or in AR phase 3.

## DW-06: Database-test selector catches non-database integration tests

- Status: resolved
- Owner: Story 1.2
- Source: Story 1.1, code review (2026-11-30)
- Severity: low
- Resolution: Story 1.2 chose the database-test selector (`.config/nextest.toml`, task T10).
- Detail: The nextest database group is `package(armoury) & kind(test)`, so any non-database integration test in `control-plane/tests/` runs only in `test-db`. Story 1.2 chooses the database-test selector with its first database tests.

## DW-07: `ci.yml` has no `concurrency` group

- Status: resolved
- Owner: retro AI-7
- Source: Story 1.1, code review (2026-11-30)
- Severity: low
- Resolution: `ci.yml` has a `concurrency` group per pull request with `cancel-in-progress` for pull requests only; `workflows.test.mjs` allows the form (retro AI-7 to AI-11 cleanup, 2026-12-04).
- Detail: `ci.yml` has no `concurrency` group, so two runs can deploy and test the same `pr-<n>` preview. Correct Course r2 deferred it; the fix adds YAML logic that Boundaries limit to job `if:` conditions.

## DW-08: No test proves that a CodeQL result fails `check/codeql`

- Status: resolved
- Owner: Story 1.1
- Source: Story 1.1, code review (2026-11-30)
- Severity: medium
- Resolution: retro AI-1 (change `ukqpknlw`): `mise-tasks/check/codeql.test.mjs`.
- Detail: no automated test proves that a CodeQL result fails `check/codeql` (VAL-17 is manual). Add `mise-tasks/check/codeql.test.mjs` with a `codeql` shim that writes one SARIF result when the step next changes.

## DW-09: Agents may push bookmarks, against the Story 1.1 assumption

- Status: superseded
- Owner: Story 1.1
- Source: Story 1.1, code review (2026-11-30)
- Severity: low
- Resolution: Daniel's push rules of 2026-12-04 (`jj-vcs.md` "Pushing") replace the assumption.
- Detail: `AGENTS.md:74` and `project-context.md` let agents push non-`main` bookmarks (change `volrxxvv`), but the STORY-1.1 Assumption says "The user pushes; the agent never pushes." Needs a Correct Course or a recorded project decision.

## DW-10: Contract tasks have no tests

- Status: resolved
- Owner: Story 1.1
- Source: Story 1.1, code review (2026-12-02)
- Severity: low
- Resolution: Vera RV, change `lvxlnqov` (2026-12-02); the tasks were later removed (SD-18).
- Detail: `mise-tasks/ci/contracts` and `mise-tasks/check/contracts` have no tests. A masked validator exit or a removed missing-report check keeps every test green (R23, L13).

## DW-11: `check/workflows` reads YAML line by line

- Status: resolved
- Owner: Story 1.1
- Source: Story 1.1, code review (2026-12-02)
- Severity: medium
- Resolution: SD-14, change `zztozmxk` (2026-12-02).
- Detail: `mise-tasks/check/workflows` reads YAML line by line. A block-form `runs-on:`, 4-space indentation or a multi-line `if:` escapes the R13 fork-code check, and `workflow_run` is not banned.

## DW-12: `check/lob` gaps (R2 `expect`, R8 path test, skipped folders)

- Status: resolved
- Owner: retro AI-7 (lob gaps)
- Source: Story 1.1, code review (2026-12-02)
- Severity: low
- Resolution: `check/lob`: R2 also matches `#[expect(...)]` and a clippy lint after another lint; R8 matches a `control-plane/` path segment only; only `target` and `web/build` are skipped; a file of 2 MB or more gets a warning; rows in `lob.test.mjs` (retro AI-7 to AI-11 cleanup, 2026-12-04). The R2 multi-line and R8 transitive gaps move to DW-69.
- Detail: `mise-tasks/check/lob` misses `#[expect(clippy::unwrap_used)]` outside `main.rs` (R2). R8 checks only direct agent dependencies, without a separator in the path test. It skips any folder named `build` and files of 2 MB or more.

## DW-13: The readiness guard fails open

- Status: open
- Owner: `.pi/extensions/readiness-enforce.ts`
- Source: Story 1.1, code review (2026-12-02)
- Severity: low
- Detail: The Pi guards fail open. An unreadable `.pi/readiness.rules.json` gives no rules. `contract-guard.ts` allows an `apply_patch` whose paths it cannot read. A `file_path` input, a subdirectory cwd or a symlinked missing folder can skip a check. The guard tests (`_bmad/custom/scripts/tests/test_edit_guard.py`) do not run in this repository. `readiness-rules.test.mjs` does not cover the `*** Update File:` patch form.

## DW-14: `mise run push` checks the working copy, not the pushed revision

- Status: open
- Owner: `mise-tasks/push`
- Source: Story 1.1, code review (2026-12-02)
- Severity: low
- Detail: `--bookmark main`, patterns and non-forward moves are refused, and the comment names `push.test.mjs`. Still open: `mise-tasks/push` checks the working copy, not the pushed bookmark revision.

## DW-15: `ci:contracts` reads the wrong report variable

- Status: superseded
- Owner: Story 1.1
- Source: Story 1.1, code review (2026-12-02)
- Severity: low
- Resolution: `ci:contracts` was removed (SD-18).
- Detail: `mise-tasks/ci/contracts` reads `ARMOURY_JUNIT_DIR`, but the gate steps write to `ARMOURY_REPORT_DIR`.

## DW-16: Stale CodeQL rows in the readiness doc; `SECURITY.md` fork wording

- Status: resolved
- Owner: retro AI-8
- Source: Story 1.1, code review (2026-12-02)
- Severity: low
- Resolution: `docs/agent-readiness.md` tier table and rows name the `codeql` job (SD-21), the leftover phase 3 text is gone; `SECURITY.md` says which checks run before the push, in CI and for a fork pull request (retro AI-7 to AI-11 cleanup, 2026-12-04).
- Detail: `docs/agent-readiness.md` still says `cluster`/`ci:cluster` runs CodeQL (L17, R12, CI design) and keeps leftover instruction text after "Done". `SECURITY.md` says every change runs `mise run check`, but fork pull requests run only `fast`.

## DW-17: Tasks issue jj Git commands, against the Story 1.1 rule

- Status: superseded
- Owner: Story 1.1
- Source: Story 1.1, code review (2026-12-02)
- Severity: low
- Resolution: Daniel's push rules (2026-12-04) allow `jj git push` through `mise run push`; `ci:contracts` was removed (SD-18).
- Detail: `mise-tasks/push` (`jj git push`) and `mise-tasks/ci/contracts` (`jj git init --colocate`) issue jj Git commands. This conflicts with the STORY-1.1 Never rule "git commands issued by a task" and the Assumption "the agent never pushes". It extends the 2026-11-30 deferral and needs Correct Course or a recorded project decision.

## DW-18: Bundled SeaweedFS ports without authentication

- Status: resolved
- Owner: Story 2.1 (AC retro S1)
- Source: Story 1.2, TEA ATDD (2026-12-03)
- Severity: high
- Resolution: Story 2.1 (2026-12-05): `objectstore-networkpolicy.yaml` admits only the object store clients on 8333 in every mode, the unused `weed mini` ports are off or on loopback, and the chart README lists the open ports and the CNI need (AC 9). `web/e2e/object-store.spec.ts` passed in the `e2e` job of CI run 47473526159 on `develop` commit `5c95775cf828` (green `ci-gate`, 2026-12-05).
- Detail: Bundled SeaweedFS (`weed mini` 4.56) serves its filer (8888), WebDAV (7333), master, volume and admin ports without authentication on every interface. A probe Pod read a stored S3 object through ports 8888 and 7333 without keys, while the S3 port returned 403. The S3 keys therefore do not protect stored SBOMs or evidence from other Pods in the cluster. Daniel deferred the hardening (security.toml JWT, loopback binds or an ingress NetworkPolicy) to a later story. Owner: product (Daniel); decide before Story 2.1 stores evidence.
- Progress (Story 2.1 Build, 2026-12-04): `objectstore-networkpolicy.yaml` admits only the `armoury` binary Pods on 8333 in every mode; `weed mini` runs with WebDAV, Iceberg, Lance, the admin UI and the legacy admin port off; the chart README lists the ports that stay open and the CNI need. `web/e2e/object-store.spec.ts` (`ci:e2e`) is the proof. Close sets `resolved` after a green `ci:e2e`.

## DW-19: Default DNS egress rule proven by render only

- Status: open
- Owner: Story 10.4
- Source: Story 1.2, TEA ATDD (2026-12-03)
- Severity: low
- Detail: The default DNS egress rule (`k8s-app=kube-dns` in `kube-system`, port 53) is proven by render only (STORY-1.2 VAL-16). The dev vCluster serves DNS on backend port 1053 from Pods that the rule does not select, so `ci:e2e` uses `networkPolicy.extraEgress`. Prove the default rule on a standard cluster in the air-gap journey (Stories 10.3 and 10.4).

## DW-20: Migration Job under the egress policy proven by render only

- Status: open
- Owner: Story 10.4
- Source: Story 1.2, TEA ATDD (2026-12-03)
- Severity: low
- Detail: The migration Job under the egress policy is proven by render only (selector and rules, VAL-16). `ci:e2e` upgrades to `airGapped: true`, and a `pre-upgrade` hook runs before the policy exists. A fresh air-gapped install must prove it (Stories 10.3 and 10.4).

## DW-21: Story 1.2 AC-2 order has no direct oracle

- Status: accepted
- Owner: Story 1.2
- Source: Story 1.2, TEA ATDD (2026-12-03)
- Severity: low
- Resolution: Daniel declined order evidence (2026-12-03); Code Review checked the order by inspection.
- Detail: STORY-1.2 AC-2 "in that order" has no direct oracle: Daniel declined order evidence for VAL-2. Code Review checks the order by inspection.

## DW-22: The `pre-upgrade` migration hook deadlocks some upgrades

- Status: open
- Owner: retro AI-5 (Epic 2 chart story, P6)
- Source: Story 1.2, Build (2026-12-03)
- Severity: medium
- Detail: The migration Job is a `pre-upgrade` hook, so it runs before the upgrade creates new objects. An upgrade that adds a Secret or the database the Job needs deadlocks until `helm` times out. This happened in `danielboothcloud` when the Story 1.1 release was upgraded (`evidence/1-2/dev-loop-upgrade-from-1-1.log`, removed 2026-12-04; in jj history at `7f9f3aa4910a`); Daniel reset the namespace once. Daniel deferred a switch to `post-install,post-upgrade` (with `readyz` holding the rollout). Owner: product (Daniel); decide before a story adds a Secret or other object that the Job reads.

## DW-23: The `pre-upgrade` migration hook deadlocks some upgrades (Build review)

- Status: duplicate
- Owner: retro AI-5
- Source: Story 1.2, Build (2026-12-03)
- Severity: medium
- Resolution: Duplicate of DW-22.
- Detail: The `pre-upgrade` migration hook deadlocks an upgrade that adds a Secret or the database that the Job reads (Build review R20, Edge Case Hunter). Evidence: `charts/armoury/templates/migrate-job.yaml` runs before the upgrade creates objects; seen in `evidence/1-2/dev-loop-upgrade-from-1-1.log`. Same item as the B2 entry above, which Daniel deferred.

## DW-24: No `imagePullSecrets` for a private registry mirror

- Status: open
- Owner: Story 10.3
- Source: Story 1.2, code review (2026-12-03)
- Severity: low
- Detail: Air-gapped installs from a private registry: the chart has no `imagePullSecrets`, and the README does not list the bundled image values (`postgres-age.image`, `seaweedfs.image`) for a mirror. New public surface; decide in the air-gap journey (Epic 10).
- Progress (Epic 3 trace, 2026-12-10): the agent subchart has no `imagePullSecrets` value either (`charts/armoury/charts/agent/templates/deployment.yaml`), so the agent cannot pull from a mirror that needs credentials (Story 3.2 AC 1 weak spot).

## DW-25: The application login cannot create new AGE labels

- Status: open
- Owner: Story 6.1 (first graph story)
- Source: Story 1.2, code review (2026-12-03)
- Severity: medium
- Detail: The application login cannot create new AGE labels: a Cypher `CREATE` with a new label needs `CREATE` on schema `armoury` and writes to `ag_catalog.ag_label`. Decide in the first story that stores graph data (labels created by migrations, with a test as the application login).

## DW-26: `lookup` under `helm template` makes new passwords on each sync

- Status: open
- Owner: retro AI-5 (Epic 2 chart story, P5)
- Source: Story 1.2, code review (2026-12-03)
- Severity: medium
- Detail: `lookup` returns nothing under `helm template` (Argo CD, Flux post-render), so each sync generates new passwords that the kept volume rejects. Needs `existingSecret` values for the bundled credentials and a README note.

## DW-27: Bucket creation does not retry an S3 5xx at start (unverified)

- Status: resolved
- Owner: Story 2.1
- Source: Story 1.2, code review (2026-12-03)
- Severity: medium
- Resolution: Story 2.1 (2026-12-05): `ensure_bucket_until` retries a 5xx answer until its deadline, and a 4xx fails at once (`blob/tests.rs::retries_the_bucket_step_while_the_store_answers_5xx`); CI run 47473526159 on `develop` commit `5c95775cf828` (green `ci-gate`, 2026-12-05).
- Detail: Unverified, medium if true: `ensure_bucket_until` retries only connection errors. If `weed mini` answers 5xx while it starts, the migration Job (`backoffLimit: 0`) fails and the install needs a second command. Settle by probing the S3 port during a SeaweedFS start; AWS also documents 500/503 as retryable.
- Progress (Story 2.1 Build, 2026-12-04): `ensure_bucket_until` retries a 5xx answer until its deadline as it retries no answer; a 4xx still fails at once (`blob/tests.rs` `retries_the_bucket_step_while_the_store_answers_5xx`). Close sets `resolved`.

## DW-28: Four HIGH test-quality findings in the Story 1.2 tests

- Status: resolved
- Owner: Story 2.1
- Source: Story 1.2, code review (2026-12-03)
- Severity: medium
- Resolution: Story 2.1 (2026-12-05): the four tests are fixed (see Progress) and passed in CI run 47473526159 on `develop` commit `5c95775cf828` (green `ci-gate`, 2026-12-05).
- Detail: TEA Test Review of STORY-1.2 (score 70, Request Changes): 4 HIGH findings in locked tests: the VAL-16 external loop runs zero times (`mise-tasks/check/chart.test.mjs:302`), VAL-9 checks messages in loops over empty lists (`control-plane/tests/migrate.rs:265`), VAL-8 selects the Ingress result with `if`/`continue` (`chart.test.mjs:245`), VAL-5 waits a blind 5 s (`control-plane/tests/queue.rs:92`). Daniel chose recorded test debt at Code Review (2026-12-03): all tests pass, and `chart-external.test.mjs` closes the VAL-16 external gap. Owner: TEA; fix at the next Correct Course that touches these files. Re-owned by retro AI-11 (2026-12-04): the test debt needs an owner story, and Story 2.1 is next; fix the four tests when it touches these files, or move the entry with a reason.
- Progress (Story 2.1 Build, 2026-12-04): all four fixed. The external egress test asserts the DNS rule only for host names and the two `ipBlock` rules for IPv4 addresses; the agent-port test counts the Ingresses per mode and checks the one Ingress after the loop; every `migrate.rs` precondition case names at least one word; the queue test waits for the completion of a job committed after the rollback instead of 5 s. Close sets `resolved`.

## DW-29: No trusted-proxy support for the sign-in address limit

- Status: open
- Owner: retro AI-5 (first ingress story, S8)
- Source: Story 1.3, planning (2026-12-04)
- Severity: medium
- Detail: Trusted-proxy support for the sign-in address limit: behind an ingress, a proxy or SNAT, all clients share one address bucket (20 tries per 15 min). Evidence: The plan keys the limit on the TCP peer address and ignores `X-Forwarded-For`, because a client can spoof that header. A `trustedProxies` CIDR value is new public surface; decide when the chart exposes the web app through an ingress.

## DW-30: A new bootstrap credential does not end existing sessions

- Status: open
- Owner: retro AI-5 (auth hardening, S6)
- Source: Story 1.3, Build review (2026-12-04)
- Severity: medium
- Detail: A new bootstrap admin password or username does not end the sessions that already exist; they stay valid up to the maximum lifetime (24 h). Evidence: `session::touch` checks only the ID hash and the times. The control plane reads the Secret only at start. Recommended fix: store a credential fingerprint in each row and match it in `touch`, or document "restart, then delete the rows". The intent does not cover rotation, so Daniel decides.

## DW-31: IPv6 address limit per address and no key cap

- Status: open
- Owner: retro AI-5 (auth hardening, S8)
- Source: Story 1.3, Build review (2026-12-04)
- Severity: medium
- Detail: The address limit keys on the full IPv6 address, so one client with a /64 range can spread its attempts, and the limiter maps can grow inside a window. Evidence: `httpapi::limit_sign_in_by_address` uses `peer.ip().to_canonical()`; `Limiter::prune_if_large` drops only expired keys. Recommended fix: key IPv6 by its /64 prefix and cap the number of keys. The frozen intent says "the TCP peer address", so the key change needs Daniel.

## DW-32: `AGENTS.md` layout misses `auth/` and `lib/auth/`

- Status: resolved
- Owner: retro AI-8 (P3)
- Source: Story 1.3, Build review (2026-12-04)
- Severity: low
- Resolution: `AGENTS.md` layout lists `auth/`, `preferences/`, `web/src/lib/auth/`, `web/src/lib/messages/` and `web/README.md` (retro P3; retro AI-7 to AI-11 cleanup, 2026-12-04).
- Detail: `AGENTS.md` "Layout" does not list the new `control-plane/src/auth/` capability or `web/src/lib/auth/`. Evidence: `AGENTS.md` lists `src/{postgres,blob,health,instance}/` and `src/lib/{command,design,theme}/`. Agent-context files change only with Daniel's agreement.

## DW-33: No test that `helm upgrade` keeps the bootstrap admin password

- Status: open
- Owner: retro AI-5 (Epic 2 chart story, P5)
- Source: Story 1.3, Build review (2026-12-04)
- Severity: low
- Detail: No test shows that `helm upgrade` keeps the generated bootstrap admin password. Evidence: `chart.test.mjs` uses `helm template`, where `lookup` is empty; e2e signs in before the air-gapped upgrade and not after it. The test needs state across the two `okteto test` containers; the `keepOrGenerate` helper predates this story.

## DW-34: No test for the insecure-origin warning and the sign-out alert

- Status: open
- Owner: retro AI-6
- Source: Story 1.3, code review (2026-12-04)
- Severity: low
- Detail: The insecure-origin warning on the sign-in page and the sign-out failure alert on the home page have no test. Evidence: No test names `isSecureContext` or "Sign-out did not work"; the e2e run is always a secure context and Vitest has no component tests. Both pages are placeholders that Story 1.6 replaces. Fix there: `page.route('**/api/v1/sessions/current', …)` with a 500 for the sign-out alert.

## DW-35: The chart test reads the NOTES template, not the rendered NOTES

- Status: open
- Owner: Daniel (helm rule)
- Source: Story 1.3, code review (2026-12-04)
- Severity: low
- Detail: The chart test reads the NOTES template text, not the rendered NOTES. Evidence: Helm 4.3.1 `helm template` prints no NOTES. `KUBECONFIG=/dev/null helm install … --dry-run=client` prints them without a cluster, but `AGENTS.md` allows only `lint`, `template` and `package`. The test now requires the `armoury.bootstrapAdmin.secret` helper in the command, and the rendered value of that helper is tested through the control-plane env. Daniel decides on the helm rule. Retro AI-11 (2026-12-04): stays open; Daniel decides whether `helm install --dry-run=client` joins the allowed local helm commands.

## DW-36: SSO starts share the bootstrap admin's address budget

- Status: open
- Owner: retro AI-5 (auth hardening, S3)
- Source: Story 1.4, Build review (2026-12-04)
- Severity: medium
- Detail: With OIDC on behind an ingress, SSO starts share the 20-per-15-minute address budget with the bootstrap admin, so an IdP outage with many retries can lock the bootstrap admin out (medium). Evidence: The frozen constraint says `authorize` "counts against the sign-in address limit", and `track_peer_address` keys on the TCP peer (one address behind a proxy). This conflicts with AC 3 (bootstrap sign-in during an outage). Recommended fix: give OIDC starts their own bucket, or add trusted-proxy support (the Story 1.3 deferral). Daniel decides, because the frozen intent changes.

## DW-37: OIDC callback without a limit; flow cookie not signed

- Status: open
- Owner: retro AI-5 (auth hardening, S4)
- Source: Story 1.4, Build review (2026-12-04)
- Severity: medium
- Detail: The OIDC callback has no rate limit, and its flow cookie is not authenticated, so an anonymous client can make the control plane call discovery, JWKS and the token endpoint for each request (medium). Evidence: A forged `__Host-armoury-oidc=s.n.v` with `state=s` and any `code` passes the pre-checks in `Oidc::finish`; two review layers confirmed IdP requests after `authorize` answered 429. Options: count the callback against the address limit (makes the deferral above worse), or MAC the flow cookie with a key (needs a shared key for several replicas). The spec limits only `authorize`, so Daniel decides.

## DW-38: Raw JSON 429 page on an SSO start

- Status: open
- Owner: retro AI-5 (auth hardening, S5)
- Source: Story 1.4, Build review (2026-12-04)
- Severity: low
- Detail: A browser that starts SSO over the address limit gets the raw JSON 429 page, not the sign-in page with a message (low to medium). Evidence: `track_peer_address` answers 429 with the envelope before the handler; `startOidcSignIn` documents the 429. Recommended fix: a 303 to `/sign-in?error=too_many_attempts` and a message in `OIDC_ERRORS`. This changes the contract of `startOidcSignIn`, so it goes with the address-limit decision above.

## DW-39: `operations.json` is outside the generated-code guards

- Status: resolved
- Owner: retro AI-8 (C7)
- Source: Story 1.4, Build review (2026-12-04)
- Severity: low
- Resolution: `operations.json` is in readiness rule R20, lob `GENERATED` and the `AGENTS.md` generated paths; test rows in `readiness-rules.test.mjs` and `lob.test.mjs` (retro C7; retro AI-7 to AI-11 cleanup, 2026-12-04).
- Detail: The generated policy table `control-plane/src/auth/generated/operations.json` is not in the generated-code guards (readiness rule R20, `GENERATED` in `mise-tasks/check/lob`), and `AGENTS.md` "Layout" does not list it. Evidence: `check:api` regenerates and compares the file, so CI catches a hand edit, but the write-time guard does not. The guards and `AGENTS.md` are agent-context and mechanism files that change only with Daniel's agreement.

## DW-40: OIDC cannot trust an IdP with a private CA

- Status: open
- Owner: Story 10.3 (S9)
- Source: Story 1.4, code review (2026-12-04)
- Severity: medium
- Detail: OIDC sign-in cannot use an IdP whose certificate comes from a private CA, which is the usual IdP of an air-gapped install (medium). Evidence: The IdP client trusts only the public CA roots, and the chart has no CA bundle value (`charts/armoury/README.md`, issuer row). The object store and `sslMode: verify-full` have the same limit. Recommended fix: one `global.tls.caBundle` value (an existing ConfigMap or Secret) that the control plane adds to its trust roots for the IdP, the object store and the database. New public surface, so Daniel decides; the air-gap journey (Epic 10) is the natural place.
- Progress (Story 2.3, Build review, 2026-12-05): Syft runs with a cleared environment, so a future CA bundle or proxy setting (`HTTPS_PROXY`, `SSL_CERT_FILE`) must also be passed to it (`control-plane/src/inventory/sbom/syft.rs::syft_call`), or enumeration succeeds while every SBOM fails.
- Progress (Story 2.4, Build review, 2026-12-06): Grype also runs with a cleared environment: `grype db update` reaches `grype.anchore.io` directly with the image's CA certificates and gets no proxy setting (chart README "Vulnerability scanning" says so). A proxy or CA bundle setting must also reach Grype (`feeds/mod.rs::db_env`, `scan/grype.rs::grype_call`).

## DW-41: An OIDC session keeps its role after a configuration change

- Status: open
- Owner: retro AI-5 (auth hardening, S7)
- Source: Story 1.4, code review (2026-12-04)
- Severity: medium
- Detail: An OIDC session keeps its role after `global.auth.oidc.roles` changes, the issuer changes or OIDC is turned off, up to the maximum session lifetime (24 h) (medium). Evidence: `session::touch` checks only the ID hash and the times; the frozen intent fixes the role at sign-in. The README now states this. Same class as the Story 1.3 item about a new bootstrap password. Recommended fix for both: store a configuration fingerprint in each row and match it in `touch`, or document "delete the rows of `public.sessions` after the change".

## DW-42: No served-router test for a 403 below a route's role

- Status: resolved
- Owner: Story 2.2 (first operation above `auditor`)
- Source: Story 1.4, code review (2026-12-04)
- Severity: low
- Detail: No test sends a real session below a route's role through the served router and expects 403, because every operation declares `auditor` (low). Evidence: The unit test of `caller_of` pins the role and the Bearer rule, and the `#[cfg(test)]` routes pin the 403 with an injected caller. `control-plane/tests/roles.rs` is table-driven and asserts 403 for `rank(role) < rank(operation.role)`, so the first operation above `auditor` closes the gap with no new test. Check this in the review of that story.
- Resolution: Story 2.2 (2026-12-05): `createConnection`, `testConnection`, `updateConnection` and `deleteConnection` are `admin`, so `tests/roles.rs::every_route_admits_its_role_and_above_and_refuses_every_other_caller` now sends real auditor and analyst sessions through the served router and expects 403 on them; the five IDs are in its list.

## DW-43: CodeQL red on `develop` with 25 results (Story 1.4 closure)

- Status: resolved
- Owner: Story 1.4
- Source: Story 1.4, closure (2026-12-04)
- Severity: high
- Resolution: retro AI-1 (change `ukqpknlw`); CodeQL green in run of `788468f2`.
- Detail: CodeQL is red on `develop` with 25 results, so the Epic 1 end (green `codeql`) is blocked. Fix them in the next change (story-lifecycle.md "Gate and CI") (high). Evidence: Run 47274170333 (`528e5d45`) and run 47256716795 (`1d20f5b8`, Story 1.3) fail in `mise run ci:codeql`. Results: `rust/hard-coded-cryptographic-value` at `control-plane/src/auth/api.rs:160`, `auth/mod.rs:355,373-377,382,384-387` and `httpapi/tests.rs:39`; `rust/cleartext-logging` at `auth/mod.rs:390`, `tests/blackbox/mod.rs:320`, `tests/blackbox/auth.rs:98,99` and `tests/oidc_sessions.rs:69,72,83,91,98,128,159`; `rust/weak-sensitive-data-hashing` at `auth/mod.rs:167`. Fix each real result, or dismiss a false result with a reasoned `query-filters` entry in `.github/codeql/codeql-config.yml`.

## DW-44: Undefined shadcn variables

- Status: resolved
- Owner: retro AI-8 (P4)
- Source: Story 1.5, code review (2026-12-04)
- Severity: low
- Resolution: DESIGN.md maps `--destructive-foreground` to canvas, `--chart-4` to sage, `--chart-5` to text-3 and `--sidebar-accent-foreground` to on-ink; `theme.css` defines them in both themes and `@theme inline` (`tokens.test.ts`; retro P4; retro AI-7 to AI-11 cleanup, 2026-12-04).
- Detail: The shadcn variables outside the DESIGN.md mapping table (`--sidebar-accent-foreground`, `--destructive-foreground`, `--chart-4`, `--chart-5`) are undefined, so stock shadcn-svelte primitives that use them get no colour; decide their roles when Story 1.6 installs the sidebar (low). Evidence: `web/src/lib/theme/theme.css` resets `--color-*` and maps only the table rows; DESIGN.md says unlisted shadcn tokens "inherit", which no longer has a value to inherit.

## DW-45: `mise run dev` does not migrate or rebuild the web app

- Status: resolved
- Owner: retro AI-7 (D3)
- Source: Story 1.5, code review (2026-12-04)
- Severity: medium
- Resolution: `mise run dev` builds `web/build` and rebuilds it on each change in `web/src` or `web/static`; `okteto.yaml` points `ARMOURY_WEB_ROOT` at the synced build. `mise run dev:migrate` runs `okteto deploy`, which fires the chart migration hook (retro AI-7 to AI-11 cleanup, 2026-12-04). Seen: the web rebuild on `localhost:8080` and the hook re-run at version 3; no new migration existed, so the first story that adds one records that it applies.
- Detail: The `mise run dev` container runs `cargo watch` without `armoury migrate` and serves the web build baked into the image, so a new migration or a web change needs a manual step until the next `okteto up --deploy` (medium). Evidence: Story 1.5 verification needed `armoury migrate` and a copy of `web/build` into the dev container (spec Change Log); `okteto.yaml` `dev.control-plane.command` runs only `cargo run`.

## DW-46: `AGENTS.md` layout misses `preferences/`

- Status: duplicate
- Owner: retro AI-8 (P3)
- Source: Story 1.5, code review (2026-12-04)
- Severity: low
- Resolution: Duplicate of DW-32 (one `AGENTS.md` layout edit).
- Detail: The AGENTS.md layout lists `control-plane/src/{postgres,blob,health,instance}/` and not the new `preferences/` capability (low). Evidence: Story 1.5 adds `control-plane/src/preferences/mod.rs`; agent-context files change only with Daniel's agreement.

## DW-47: CodeQL red on `develop` (Story 1.5 closure)

- Status: resolved
- Owner: Story 1.5
- Source: Story 1.5, closure (2026-12-04)
- Severity: high
- Resolution: retro AI-1 (change `ukqpknlw`) and change `pnsnvzzn`.
- Detail: CodeQL is still red on `develop` (26 results), so the Epic 1 end stays blocked. The 25 Story 1.3/1.4 results are open (see the Story 1.4 closure entry); the new Story 1.5 result is fixed locally in change `pnsnvzzn` and needs CodeQL confirmation at the next push (high). Evidence: Run 47284668567 (`9364fac9`) fails in `mise run ci:codeql`. New result: `js/identity-replacement` at `web/src/lib/theme/tokens.test.ts:13` (a `.replace` of `0.` with itself). The 25 Rust results moved by a few lines in `auth/api.rs` (172) and `auth/mod.rs` (356-391); the rules and files are unchanged.

## DW-48: No test that sign-out clears the query cache

- Status: open
- Owner: retro AI-6 (F2, F5)
- Source: Story 1.6, Build review (2026-12-04)
- Severity: low
- Detail: No test proves that sign-out clears the svelte-query cache (`queryClient.clear()` in `web/src/routes/(app)/+layout.svelte`), so the first later query with role- or user-scoped data and a key without the username could show the previous user's answer (low). Evidence: Deleting the `clear()` call fails no test. Nothing leaks in Story 1.6: preferences are keyed by username and `auth/config` is the same for every role. A proof needs a second sign-in in `shell.spec.ts` (sign in again without a page load, hold `auth/config`, expect the skeleton), which counts against the address limit of 20 attempts in 15 minutes.

## DW-49: CodeQL red on `develop` (Story 1.6 closure)

- Status: resolved
- Owner: Story 1.6
- Source: Story 1.6, closure (2026-12-04)
- Severity: high
- Resolution: retro AI-1 (change `ukqpknlw`) and change `ttzomkrw`.
- Detail: CodeQL is still red on `develop` (26 results), so the Epic 1 end stays blocked. The 25 Story 1.3/1.4 results are open (see the Story 1.4 closure entry); the Story 1.5 result is confirmed fixed; the new Story 1.6 result is fixed locally in change `mrowspol` and needs CodeQL confirmation at the next push (high). Evidence: Run 47295008515 (`ee35fec0`) fails in `mise run ci:codeql`. New result: `js/incomplete-multi-character-sanitization` at `web/src/routes/(app)/surfaces.test.ts:122` (a separate `<!--` replace in the test `text` helper). The 25 Rust results are at the same lines as in run 47284668567.

## DW-50: `cn()` drops the Armoury type sizes

- Status: open
- Owner: retro AI-6 (E5)
- Source: Story 1.7, Build review (2026-12-04)
- Severity: medium
- Detail: The shadcn `cn()` merge drops an Armoury type size beside a colour role (`text-13 text-text-2` becomes `text-text-2`), so the Story 1.6 dropdown label and content may render at the body size instead of 13px and 14px (medium). Evidence: The Story 1.7 tooltip skips `cn()` for this reason (`tooltip-content.svelte`); running `cn` on the `dropdown-menu-label.svelte` and `dropdown-menu-content.svelte` base strings shows the size class removed. The fix teaches the tailwind-merge configuration the nine size tokens and adds a unit test; it touches Story 1.6 primitives.

## DW-51: Svelte transition directives bypass reduced motion

- Status: resolved
- Owner: Story 1.9
- Source: Story 1.7, Build review (2026-12-04)
- Severity: low
- Resolution: Story 1.9, change `yxyznkmm`: the guard bans the directives.
- Detail: Svelte `transition:`, `in:`, `out:` and `animate:` directives run through the Web Animations API, which the global reduced-motion rule in `theme.css` does not stop (low). The `celebratory animation` guard in `web/src/lib/theme/guards.ts` now bans the directives, `svelte/transition`, `svelte/animate` and `svelte/motion` imports, `element.animate()` and the CSS `animation` property. Evidence: No component uses them today. `animation: none !important` affects CSS animations only. Story 1.9 (banned-pattern guards) is the natural home for a rule that bans the directives or routes them through one shared setting.

## DW-52: Flaky sign-in address-limit test (connection reset)

- Status: resolved
- Owner: `control-plane/tests/sign_in.rs`
- Source: Story 1.7, Build review (2026-12-04)
- Severity: low
- Detail: The Rust test `armoury::sign_in the_address_limit_counts_the_peer_address_and_ignores_forwarded_headers` failed once with `Connection reset by peer` (os error 54) in `mise run check:test-rust`, then passed on the next run with no change (low). Evidence: Observed during the Story 1.7 Build verification on macOS; Story 1.7 changes no Rust code. A repeat run of `mise run check:test-rust` in a loop would show the flake rate; the likely cause is the test client reading after the server closes a refused connection.
- Progress (Story 2.5 close, 2026-12-06): seen again in `check:test-db` (`tests/blackbox/mod.rs::Server::send`): `roles::every_route_admits_its_role_and_above_and_refuses_every_other_caller` failed with os error 54 after 186 s, 1 of 4 full runs; the server log shows it answered every request up to `listConnections` (CI token, `forbidden`) and did not stop. The next request has a body, so a refusal that closes before the body is read can reset the connection. Settle: drain the request body on refusal, or retry a refused call in the test client on a reset.
- Progress (Story 2.7 close, 2026-12-07): seen again. A local `check:test-db` on `604eb31c80d0` failed only this `roles` test with os error 54 (139 s, 119/120); the same test then passed alone (103 s, filtered copy of the task). Story 2.7 does not change `roles.rs` or the refusal path.
- Progress (Story 2.7 close, 2026-12-07): fixed on the server, in change `rxkopmyq` (review fixes in `xrqurlmr`). `auth/middleware.rs::refuse` reads up to 64 KiB of a refused request's body for at most 2 s before the answer, in `rbac::authorize` (401, 403, 405) and the sign-in address limit (429); a request with `Expect` gets the answer at once. Tests: `httpapi::route_test::a_refusal_waits_for_the_request_body` (fails without the drain), `a_refusal_waits_for_a_missing_body_only_up_to_its_bound`, `a_refusal_answers_an_expect_continue_request_at_once` (fails without the `Expect` guard). A refused body over 64 KiB can still reset; no API operation takes one. Resolve when `ci-gate` is green.
- Resolution (Story 2.7 close, 2026-12-07): the server-side drain (change `rxkopmyq`, review fixes `xrqurlmr`). CI run 47845062946 on `7a97b0830819` passed `cluster` (`check:test-db` 120/120, `roles` included) and `ci-gate`. A refused body over 64 KiB can still reset; no API operation takes one.

## DW-53: CodeQL red on `develop` (Story 1.7 closure)

- Status: resolved
- Owner: Story 1.7
- Source: Story 1.7, closure (2026-12-04)
- Severity: high
- Resolution: retro AI-1 (change `ukqpknlw`).
- Detail: CodeQL is still red on `develop` (26 results), so the Epic 1 end stays blocked. The 25 Story 1.3/1.4 results are open (see the Story 1.4 closure entry). The Story 1.6 test-helper result survived its fix `mrowspol`; change `ttzomkrw` fixes it locally and needs CodeQL confirmation at the next push (high). Evidence: Run 47310444816 (`f4e2ccd4`) fails in `mise run ci:codeql`. `js/incomplete-multi-character-sanitization` at `web/src/routes/(app)/surfaces.test.ts:124` (the one-pass `<[^>]*>` replace). A local JavaScript CodeQL analysis of `ttzomkrw` gives no result. The 25 Rust results are at the same lines as in run 47295008515.

## DW-54: CodeQL red on `develop` (Story 1.8 closure)

- Status: resolved
- Owner: Story 1.8
- Source: Story 1.8, closure (2026-12-04)
- Severity: high
- Resolution: retro AI-1 (change `ukqpknlw`).
- Detail: CodeQL is still red on `develop` (25 results), so the Epic 1 end stays blocked. All 25 are the known Story 1.3/1.4 Rust results (see the Story 1.4 closure entry). The Story 1.6 test-helper result is gone, so the Story 1.7 closure item for `ttzomkrw` is resolved. Story 1.8 adds no result (high). Evidence: Run 47325460005 (`bdb632e4`) fails in `mise run ci:codeql` with `codeql: 25 result(s)`: `rust/hard-coded-cryptographic-value`, `rust/cleartext-logging` and `rust/weak-sensitive-data-hashing` in `control-plane/src/auth`, `control-plane/src/httpapi/tests.rs` and `control-plane/tests`. No JavaScript result.

## DW-55: `AGENTS.md` layout misses `web/README.md`

- Status: duplicate
- Owner: retro AI-8 (P3)
- Source: Story 1.9, Build review (2026-12-04)
- Severity: low
- Resolution: Duplicate of DW-32 (one `AGENTS.md` layout edit).
- Detail: The repository layout block in `AGENTS.md` does not name the new frontend guide `web/README.md`, so an agent may miss the banned-pattern list (low). Evidence: Build review finding (Story 1.9); the fix edits an agent-context file, which the Build triage rules defer.

## DW-56: CodeQL red on `develop` (Story 1.9 closure)

- Status: resolved
- Owner: Story 1.9
- Source: Story 1.9, closure (2026-12-04)
- Severity: high
- Resolution: retro AI-1 (change `ukqpknlw`).
- Detail: CodeQL is still red on `develop` (25 results), so the Epic 1 end (the `main` move) is blocked. All 25 are the known Story 1.3/1.4 Rust results (see the Story 1.4 closure entry). Story 1.9 adds no result. Fix them, or dismiss each with a reasoned `query-filters` entry, before `main` moves (high). Evidence: Run 47335848050 (`a94d510f`) fails in `mise run ci:codeql` with `codeql: 25 result(s)`: `rust/hard-coded-cryptographic-value` at `auth/api.rs:172`, `auth/mod.rs:356,374-378,383,385-388` and `httpapi/tests.rs:39`; `rust/cleartext-logging` at `auth/mod.rs:391`, `tests/blackbox/mod.rs:320`, `tests/blackbox/auth.rs:98,99` and `tests/oidc_sessions.rs`; `rust/weak-sensitive-data-hashing` at `auth/mod.rs:167`. No JavaScript result.

## DW-57: Auth middleware and paths live in `httpapi`, so `auth` and `httpapi` depend on each other

- Status: resolved
- Owner: Story 2.2
- Source: Epic 1 retrospective, finding C3 (2026-12-04)
- Severity: medium
- Detail: `httpapi/mod.rs` holds three auth middlewares and the auth path constants (`httpapi/mod.rs:33-40,174-224`), and `auth/` imports the error envelope back from `httpapi` (`auth/rbac.rs:22`, `auth/api.rs:20`). Move the middlewares and paths into `auth/` in the first Epic 2 story that touches auth or the router.
- Resolution: Story 2.2 (2026-12-05): the path constants and the three middlewares moved to `control-plane/src/auth/middleware.rs`; `httpapi/mod.rs` only mounts them. `auth/api.rs` and `auth/rbac.rs` still use `httpapi::error_body` (the envelope is the router's).

## DW-58: `surfaces.test.ts` tests every surface in one file

- Status: resolved
- Owner: Story 2.9
- Source: Epic 1 retrospective, finding C4 (2026-12-04)
- Severity: medium
- Detail: `web/src/routes/(app)/surfaces.test.ts` (397 lines, 27 imports) tests every surface plus the `Sidebar`, `Surface` and `Loaded` components, and every UI story appended to it. Split it by surface before the first Epic 2 surface adds to it.
- Resolution: Story 2.9 (2026-12-07): `surfaces.test.ts` keeps only the counted-cases table; Home tests moved to `routes/(app)/home.test.ts`, Settings tests to `settings/settings.test.ts`, and the `Loaded`, `Surface` and `Sidebar` tests to `lib/design/*.test.ts`, with the HTML helpers in `lib/design/rendered.ts`.

## DW-59: Test helpers copied instead of shared

- Status: open
- Owner: `mise-tasks/check/chart-external.test.mjs`, `control-plane/tests/`, `control-plane/src/blob/mod.rs`, `mise-tasks/**/*.test.mjs` (the next change that touches each)
- Source: Epic 1 retrospective, finding C5 (2026-12-04)
- Severity: medium
- Detail: 11 chart test helpers (`chart-external.test.mjs:12-38`); Rust `plane`, `not_ready_message` and three hand-written HTTP request parsers (`tests/oidc.rs:25`, `tests/oidc_callback.rs:22`, `tests/blackbox/idp.rs:320`, `s3_stub.rs:70`, `blob/mod.rs:243`); mise-tasks `fixture`, `shimBin`, `escapeRegExp`. Each has passed its third use: give it a named home when a change next touches it.
- Progress (Story 2.1 Build, 2026-12-04): the chart render helpers live in `mise-tasks/check/chart-render.mjs`, which `chart.test.mjs`, `chart-external.test.mjs` and `chart-evidence.test.mjs` import; `blob/tests.rs` shares its `listen` stub with `blob/content.rs`. Still open: the Rust HTTP request parsers (`tests/oidc.rs`, `tests/oidc_callback.rs`, `tests/blackbox/idp.rs`, `s3_stub.rs`) and the mise-tasks `fixture`, `shimBin` and `escapeRegExp` helpers.
- Progress (Story 2.1 code review, 2026-12-04): the SQLSTATE helper of the database tests has one home (`tests/blackbox/database.rs::sqlstate`). Still open, found by the review: `chart-external.test.mjs:8-22` keeps its own `armoury`, `controlPlane`, `migrationJob` and `environment`, which differ from the shared ones, and `egressPolicies` is written in `chart.test.mjs`, `chart-external.test.mjs` and inline in `chart-evidence.test.mjs`; the "recent time" window is written in three evidence tests.
- Progress (Story 2.3 Build, 2026-12-05): no change to the listed parsers. `tests/blackbox/registry_stub.rs` gained manifests and blobs of a real image (`registry_image.rs`) and keeps its own request parser; `database.rs` only made `Store::object_store` public; the SBOM test helpers have one home (`tests/blackbox/sbom.rs`).
- Progress (Story 2.4 Build, 2026-12-06): no listed parser changed. The scan test helpers (fake Grype, waits, rescan) have one home (`tests/blackbox/scan.rs`), and the Syft and Grype run folders and the stderr clean-up have one (`src/tools/folder.rs`).
- Progress (Story 2.5 Build, 2026-12-06): no listed parser changed. `tests/blackbox/registry_stub.rs` gained `untag` and `remove_repository` and keeps its own request parser (405 lines, above the 300-line warning); the onboarding waits have one home (`tests/blackbox/onboarding.rs`).
- Progress (Story 2.6 Build, 2026-12-06): no listed parser changed, and no new one was written: the feed stub (`tests/blackbox/feed_stub.rs`) is an axum router on its own thread and runtime, since the black-box tests make blocking HTTP calls; its archives are in `feed_archives.rs` and the feed test setup in `tests/blackbox/feeds.rs`.
- Progress (Story 2.7, Build, 2026-12-07): the file feed stub (`tests/blackbox/file_feed.rs`) serves with `feed_stub.rs::serve` instead of a copy, and the feed test helpers `artifact` and `sbom_of` moved from `tests/feeds.rs` to `tests/blackbox/feeds.rs` at their second user. `real_binary` finds Syft and Grype with one function.
- Progress (Story 2.8 Build, 2026-12-07): no listed parser changed. `registry_image.rs` gained the OCI artifact builders (Helm chart, cosign signature, referrers index, GGUF model) and serves any added manifest by digest with its own content type; `registry_stub.rs` keeps its own request parser.

- Progress (Story 2.9 Build review, 2026-12-07): the posture row helpers have one home (`tests/blackbox/posture.rs`) and the e2e sign-in has one (`web/e2e/session.ts`, used by `palette.spec.ts` and `home.spec.ts`; `a11y`, `theme`, `sign-in` and `evidence` keep their own copy). Still open, found by the review: the lazy-pool `feeds::Feeds` test constructor is written three times (`src/feeds/tests.rs`, `src/posture/tests.rs`, `src/httpapi/tests.rs`), and the last two leave their temporary feeds folders behind; give it one constructor that removes its folder.
- Progress (Story 2.10 Build, 2026-12-07): the wait for the leader's start tick of re-enumeration was written in `tests/posture.rs` and `tests/onboarding_runs.rs`, and Story 2.10 needed it a third time. It now has one home, `tests/blackbox/onboarding.rs::reenumerated_at_start`. The issues tests share their served store and row helpers through `tests/blackbox/findings.rs`.
- Progress (Story 2.11 Build, 2026-12-08): the Software row helpers (artifact IDs, River jobs of one artifact, ledger entries, SBOM packages) have one home, `tests/blackbox/software.rs`; `tests/software.rs` reuses the `findings` and `posture` helpers. No listed parser changed.

## DW-60: Six hand-written files between 400 and 500 lines

- Status: open
- Owner: `mise-tasks/check/chart.test.mjs`, `control-plane/tests/blackbox/idp.rs`, `web/e2e/palette.spec.ts`, `control-plane/src/auth/rbac.rs`, `mise-tasks/cluster-context.test.mjs`, `control-plane/src/auth/mod.rs` (the next change that touches each)
- Source: Epic 1 retrospective, finding C6 (2026-12-04)
- Severity: low
- Detail: `chart.test.mjs` 491, `idp.rs` 472, `palette.spec.ts` 470, `rbac.rs` 450, `cluster-context.test.mjs` 417, `auth/mod.rs` 411 (lob R7 warnings); `api/openapi.yaml` (542) is outside the lob size check. Split each at a natural boundary when a change next touches it (`AGENTS.md`).
- Progress (Story 2.1 Build, 2026-12-04): `chart.test.mjs` is 431 lines after the move of its helpers (was 491); `blob/mod.rs` moved its tests to `blob/tests.rs`. The other five files are unchanged.

## DW-61: Smaller divergences across the Epic 1 code

- Status: open
- Owner: `control-plane/src/auth/oidc/mod.rs`, the files with `VAL-n` names (`tests/{instance,readiness,readiness_store,val_3_age}.rs`, `web/src/routes/val-4.test.ts`, `web/e2e/{airgap,durability,install,smoke}.spec.ts`, five `mise-tasks` tests), `control-plane/src/auth/{session.rs,oidc/mod.rs}` (cookie names), `web/src/lib/theme/guards.ts` and `web/src/lib/messages/copy-guard.ts` (file walker), the first settings capability (`optional()`) (the next change that touches each)
- Source: Epic 1 retrospective, finding C8 (2026-12-04)
- Severity: low
- Detail: three error-handling exceptions (`health/mod.rs:41` returns `String`, `auth/oidc/mod.rs:172` returns `&'static str`, a second plain enum in `postgres/mod.rs:131`); VAL-n test names in 18 files (`tests/val_3_age.rs`); two cookie naming conventions (`auth/session.rs:9`, `auth/oidc/mod.rs:21`); the two web guard scanners copy their file walker (`guards.ts:224-236`, `copy-guard.ts:199-211`).
- Progress (Story 2.1 Build, 2026-12-04): `health` has its `thiserror` enum (`readyz` messages unchanged); `SchemaVersionError` is now `postgres::Error::{NotMigrated, Unavailable}`; the VAL names are gone from `tests/migrate.rs`, `tests/queue.rs` and `chart.test.mjs`. Still open: `auth/oidc/mod.rs:172` (`&'static str`), VAL names in the files that this story did not touch, the two cookie naming conventions and the copied web file walker; the spec moves the last two to another owner at close.
- Progress (Story 2.1 code review, 2026-12-04): the `val` database labels are gone from `tests/migrate.rs`. New, found by the review: the environment reader `optional()` has a third copy (`blob/mod.rs:216`, `postgres/mod.rs:153`, `health/storage.rs:236`); its named home needs a decision, because the project has no settings capability.
- Re-owned (Story 2.1 close, 2026-12-05): Story 2.1 fixed the `health` and `postgres` errors and the VAL names in the files that it touched. The rest is in files that the story did not change, and each item is low; it moves to the next change that touches each file, as DW-59 and DW-60 do. The `optional()` copy waits for a settings capability, because no named home exists yet.

## DW-62: The palette and keymap are role-blind

- Status: resolved
- Owner: Story 2.11
- Source: Epic 1 retrospective, finding F5 (2026-12-04)
- Severity: low
- Detail: `web/src/lib/command/registry.ts:12-18` offers every command to every role, so an auditor sees actions such as "Save and next". Filter commands by the caller's role with the first role-gated action.
- Resolution (Story 2.11 Build, 2026-12-08): `Action` and `Binding` take an optional `role` (`lib/command/registry.ts` `permits`); the `(app)` layout leaves actions above the user's role out of the palette and their keys do nothing, and the keyboard map lists Save and next for analysts and up. Software's palette action Check again declares `analyst`.

## DW-63: The one-lime count never runs on the palette

- Status: resolved
- Owner: Story 2.9
- Source: Epic 1 retrospective, finding F5 (2026-12-04)
- Severity: low
- Detail: `web/src/lib/theme/lime.ts:12` counts lime fills per view, but no test runs the count with the palette open. Add it with the first surface whose primary action can show beside the palette.
- Resolution: Story 2.9 (2026-12-07): `web/e2e/palette.spec.ts` counts the lime fills outside the sidebar with the palette open on Home (at most 1).

## DW-64: Server envelope messages are copy outside the catalogue

- Status: resolved
- Owner: Story 2.2
- Source: Epic 1 retrospective, finding F5 (2026-12-04)
- Severity: low
- Detail: `httpapi/mod.rs:139-163` writes user-visible envelope messages that the message catalogue and its copy guard do not see. Decide with the first new API error that the UI shows.
- Resolution: Story 2.2 (2026-12-05), decided: server envelope messages stay plain English for logs and API clients; the UI shows its own words for every code it acts on. The connection failure codes map to `CONNECTION_FAILURES` in `web/src/lib/messages/connections.ts`, which the copy test reads.

## DW-65: `airGapped: true` with an OIDC issuer reports air-gapped while calling the IdP

- Status: open
- Owner: Story 10.3
- Source: Epic 1 retrospective, finding F5 (2026-12-04)
- Severity: low
- Detail: `instance/mod.rs:41` reports air-gapped mode while OIDC calls the configured IdP. Retro S10 (DD-5): air-gapped means the database, the object store and the configured IdP only; report that in the air-gap journey.

## DW-66: OIDC error codes are not tied across Rust, OpenAPI and the catalogue

- Status: open
- Owner: retro AI-5 (auth hardening story)
- Source: Epic 1 retrospective, finding F5 (2026-12-04)
- Severity: low
- Detail: `auth/oidc/mod.rs:25-28` defines the OIDC error codes as strings; `api/openapi.yaml` and the web catalogue (`OIDC_ERRORS`) repeat them with no shared enum or test. Tie them in the auth-hardening story, which also adds `too_many_attempts` (DW-38).

## DW-67: `epics.md` wording drift (retro D1, D2, D4)

- Status: open
- Owner: retro AI-5
- Source: Epic 1 retrospective, findings D1, D2, D4 (2026-12-04)
- Severity: medium
- Detail: Daniel (2026-12-04) moved these `epics.md` fixes to the Correct Course for the rest of AI-5: Story 1.1 gate wording after SD-17, SD-18 and SD-21 (`epics.md:352-355,376-380`), with a `spec-1-1` Change Log line (D1); the epic intro "one `helm install`" holds only with image refs set until Epic 10 publishes digests (`epics.md:290,335`, D2); Home setup actions moved to 2.2/3.2, the dropped tabbed detail column, contrast floor 4.9 vs 4.86, "Back link" is a button, "users/roles view" is the auth configuration only (`epics.md:290,532,538,548,592-594`, D4).
- Also (Story 2.1 code review, 2026-12-04): Story 2.1 AC 4 says that the history coverage test runs "in `mise run check`" (`epics.md:681`). Since SD-18 the database tests run in `mise run check:test-db` and in CI `ci-gate`. The Story 2.1 spec cites SD-21 for this; the decision is SD-18.
- Also (Story 3.2 plan, 2026-12-09, unattended): two Story 3.2 ACs cannot hold as worded. AC 7 asks for the integration test "with the agent's own read-only ClusterRole", but an Okteto namespace cannot create a cluster-scoped object (server dry run of a ClusterRole and a ClusterRoleBinding on 2026-12-09: `forbidden ... at the cluster scope`); the test runs the same rules as a Role (`agent.watch.scope: namespace`), and the chart test proves the ClusterRole form. AC 6 asks for a registry one-liner on the empty Home; no non-browser registry connection exists (DW-107). Correct Course: reword both, or add a way to run them.

## DW-68: No check fails when the `ci.yml` `concurrency` group changes

- Status: open
- Owner: Daniel (mechanism change)
- Source: Epic 1 retro AI-7 to AI-11 cleanup, Build review (2026-12-04)
- Severity: medium
- Detail: `check/workflows` has no rule that reads `concurrency`, so removing the group from `ci.yml`, or keying it on `github.ref` with `cancel-in-progress: true` (which cancels `develop` push runs), keeps every check green; a review mutation run showed both pass. The `workflows.test.mjs` row only shows that the form is allowed. Fix: a `check/workflows` rule on the parsed YAML (a `push` workflow never cancels by ref) with DEFECTS rows; a new mechanism needs Daniel's decision.

## DW-69: `check/lob` R2 reads one line; R8 checks direct agent dependencies only

- Status: open
- Owner: `mise-tasks/check/lob`
- Source: Epic 1 retro AI-7 to AI-11 cleanup, Build review (2026-12-04); the rest of DW-12
- Severity: low
- Detail: R2 matches one line, so a rustfmt-wrapped `#[allow(\n clippy::unwrap_used,\n reason = ...)]` and the group `#[allow(clippy::restriction)]` outside `main.rs` pass (review fixture, exit 0). R8 reads `cargo metadata --no-deps` direct dependencies of `agent`, so a dependency on the control plane through another workspace crate passes. Fix: match R2 on the whole file text; walk workspace dependencies for R8.
- Progress (Story 3.1, Build, 2026-12-08): the agent gained `agent-proto`, `rustls`, `reqwest`, `rcgen`, `x509-parser`, `sha2`, `base64`, `hex` and `prost`; none reaches the control-plane crate, so R8 still holds. The R2 and R8 gaps are unchanged.

## DW-70: A cancelled pull request run may leave its `pr-<n>` preview deploy running

- Status: open
- Owner: `mise-tasks/ci/e2e`
- Source: Epic 1 retro AI-7 to AI-11 cleanup, Build review (2026-12-04)
- Severity: medium (unverified)
- Detail: The new `ci.yml` `concurrency` group cancels an older pull request run. `ci:e2e` cleans up only on INT/TERM of the runner-side CLI, so a remote `okteto preview deploy` or test in `pr-<n>` may still run when the next run deploys the same preview. Not observed. Settle it by reading the first superseded pull request run (for example a Renovate pull request) and the `pr-<n>` pipeline state; if the deploys collide, wait for or stop the earlier pipeline before `okteto preview deploy`.

## DW-71: Six Story 1.1 task blocks in Linear differ from their baseline

- Status: open
- Owner: `_bmad/linear/projects/armoury.json` (next Linear Reconcile)
- Source: Epic 1 retro AI-7 to AI-11 cleanup, Linear Reconcile (2026-12-04)
- Severity: low
- Detail: The full remote plan reports `restore-block` for `task:story:1:1.1:t1`, `t3`, `t4`, `t7`, `t9` and `t10` (INF-101 and five others). The remote blocks show Linear's `<issue>` mention form, so the cause is probably a rendering change since the 2026-11-08 baseline, not a person's edit. The helper has no BMAD text to restore for a task. Daniel parked them (2026-12-04): Linear is unchanged and the items keep their old baseline. The local `plan --check` exits 0; a `--remote` plan still lists them.

## DW-72: Ledger verification after the archive of old partitions

- Status: open
- Owner: Story 9.7 (the anchor after an archive; Story 4.11 resolved the removed tail and the chain head)
- Source: Story 2.1 Build (2026-12-04)
- Severity: medium
- Detail: `GET /api/v1/evidence/verification` expects the chain to start at `seq` 1 with 32 zero bytes. When Story 9.7 drops archived ledger partitions, the first remaining entry no longer verifies. Story 9.7 needs an anchor (the `seq` and hash of the last archived entry, kept outside the dropped partitions) from which the verification starts. Also (Story 2.1, Build review, 2026-12-04): the verification has no stored head, so removing the newest entries, or every entry, still reports `intact` with fewer `entries`. The same anchor store should also keep the head `seq` and hash, so that the verification can check the end of the chain.
- Also (Story 2.1, third test review, 2026-12-05): the page test `a_ledger_longer_than_one_page_verifies_and_a_stray_seq_breaks_it` shows the link across a page boundary only because `check(None)` requires `seq` 1 and the genesis hash. When the anchor changes that rule, a verification that starts each page again from the anchor passes every test. Story 9.7 adds a case that removes the first entry of the second page (`seq` 1001) and expects `first_broken.seq` 1002 (DW-80, item 1).
- Progress (Epic 2 end, 2026-12-08): Daniel read this entry and accepts the wait until Epic 9. The reason: every PostgreSQL has a superuser, so the ledger cannot stop a superuser; it can only make the change visible, and that needs a proof held outside the rows (the signed checkpoints of Story 9.6 and the Rekor anchor of Story 9.9). Until then a superuser can remove the newest entries, or rewrite entries and recompute the hashes, and the verification reports `intact`. When Story 9.6 is planned, give it a criterion for the removed-tail case; its ACs name only the rewrite case.
- Progress (Epic 2 end, 2026-12-08, later): Daniel asks that the ledger also detects a superuser's change before Epic 9. Not decided yet; the options put to him: (A) keep the plan (Stories 9.6 and 9.9); (B) move Story 9.6 to directly after Story 4.5, which brings the `signing` module, and add the removed-tail criterion; (C) a new small story now: the control plane seals the chain head (`seq`, hash, entry count) at an interval with a keyed hash whose key comes from the Kubernetes Secret, keeps the seal outside the database, and the verification checks the chain against the newest seal; Story 9.6 then replaces the keyed hash with the signature. Each option changes scope on a high-risk capability, so it goes through Correct Course, then ATDD and Code Review.
- Progress (Epic 2 end, 2026-12-08, decision): Daniel chose option B and approved `_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-08-ledger-checkpoints.md`. Story 9.6 is now Story 4.11 in Epic 4, built directly after Story 4.5 as a high-risk story. It keeps each signed checkpoint also outside the database, trusts only keys from outside the database, and has three superuser tests (a full recompute, a removed tail, a checkpoint signed with another key). The earlier line "accepts the wait until Epic 9" no longer holds. The archive anchor and the page test case of this entry stay with Story 9.7.
- Progress (Story 4.11 Build, 2026-12-14): signed checkpoints seal the chain head; verification checks each checkpoint against keys from outside the database and requires the ledger to hold the head of the newest checkpoint in the object store (`ledger_checkpoint_tamper.rs`: a full recompute, a removed tail, another key). The archive anchor and the page test case stay with Story 9.7.

## DW-73: History tables have no index for point-in-time reads

- Status: open
- Owner: Story 9.1
- Source: Story 2.1 Build (2026-12-04)
- Severity: low
- Detail: `evidence.enable_history` makes `<table>_history` without an index, because the key columns of each table differ. Point-in-time queries (Story 9.1) need an index on the table's key and `valid_from`/`valid_to`; a table that later gains a column also needs the same column in its history table (the trigger copies by column name; since migration 0007 a missing column fails the write loudly).
- Progress (Story 2.10 Build, 2026-12-07): the first point-in-time read is the posture's 30-day open-issue trend (`control-plane/src/posture/trend.rs`). It reads `scan.findings_history` and `inventory.artifacts_history` in full on every posture call, then folds each issue's covered days into a 31-bit mask, so it sorts no keys. On the `mise run dev` database (38,005 findings, no history yet) the trend query took about 0.75 s with JIT off and 1.1 s with it on; that Postgres is slow (a sequential scan of `scan.findings` takes about 0.19 s there). The indexes stay with Story 9.1; Story 2.13 measures the posture p95 (DW-109).

## DW-74: The credential test of AC 6 uses only a fixture connection type

- Status: resolved
- Owner: Story 2.2
- Source: Story 2.1, Build review (2026-12-04)
- Severity: low
- Detail: `control-plane/tests/evidence_coverage.rs::no_credential_reaches_ledger_or_history` builds its own fixture table, because no product connection type exists yet. It proves that `evidence.append` and the history trigger store only what they get, not that a real connection type keeps its secret out. Story 2.2 adds its first real connection type to this test and checks its ledger entries and history for the secret.
- Also (Story 2.1 code review, 2026-12-04): the acceptance auditor confirmed that the test cannot fail from a product change yet. The Story 2.2 ACs in `epics.md` do not carry this proof, so this entry is its only tracker: make it a named task in the Story 2.2 plan.
- Resolution: Story 2.2 (2026-12-05): `tests/evidence_coverage.rs::no_credential_reaches_ledger_or_history` now creates, enumerates, edits with new credentials and deletes a real registry connection through the served binary, then searches the ledger and every history table (`inventory.connections_history`, `inventory.artifacts_history`) for both passwords; its control plants a secret in `inventory.connections` and the ledger.

## DW-75: AGENTS.md does not list object-store.spec.ts as a destructive e2e spec

- Status: resolved
- Owner: AGENTS.md (Story 2.1 close)
- Source: Story 2.1, Build review (2026-12-04)
- Severity: low
- Resolution: Story 2.1 close (2026-12-05): the `web/e2e/` line in `AGENTS.md` names `object-store.spec.ts` with durability and airgap as destructive, `ci:e2e` only (change `qrytsvrw`).
- Detail: The `web/e2e/` line in `AGENTS.md` says that durability and airgap are destructive and run in `ci:e2e` only. `object-store.spec.ts` (Story 2.1) also creates a probe Pod and runs in `ci:e2e` only. Agent-context edits go through this ledger, so the line changes at the story close.
- Also (Story 2.1 code review, 2026-12-04): two reviewers reported the same line; no change in the review, because the entry already owns it.

## DW-76: Ledger verification reads the ledger three times and queues its callers

- Status: resolved
- Owner: Story 4.8 (the next scale-anchor run, on a fully evaluated fleet)
- Source: Story 2.1, code review (2026-12-04)
- Severity: low
- Resolution: Story 4.8 close (2026-12-19): measured on fully evaluated scale-anchor fleets, 378 ms for 12,358 entries and 682 ms for 9,689 entries while rescans ran (`perf/reeval/record.md`). The three reads cost far less than any read bound at this size, so the one-pass rewrite and the `try_acquire` limit are not needed; a later scale test that times the verification again can reopen it.
- Detail: `control-plane/src/evidence/verify.rs` reads every entry in pages, then runs a window count over the whole ledger for stray `seq` values (a full sort) and a `count(*)`. Each call holds one pooled connection and a `REPEATABLE READ` snapshot. A semaphore runs one verification at a time, but the waiters have no limit, and every signed-in user may call the endpoint. A page key of `(seq, id)` from the lowest `seq` would find the stray rows and the count in the one pass; `try_acquire` with a "busy" answer would limit the queue. Story 2.13 (scale anchor) measures the verification on a large ledger and decides.
- Progress (Story 2.13 Build, 2026-12-08): the full scale-anchor run (`perf/scale-anchor/record.md` row 2026-12-08T11:10Z) verified 3,866 ledger entries in 146 ms (intact), one call at the end. The run stopped at 1.2 h (DW-111), so the ledger of a fully evaluated fleet (about 6,000+ entries) was not measured. Not settled.
- Progress (Story 2.13 close, 2026-12-08): owner moved from Story 2.13 to Story 4.8. Story 4.8 reuses the scale-anchor fixtures on a fully evaluated fleet, so it can time the verification on the full ledger and decide.
- Progress (Story 4.8 Build, 2026-12-19): on fully evaluated scale-anchor fleets the one verification at the end took 378 ms for 12,358 entries (`perf/reeval/record.md` row 2026-12-19T06:22Z (online)) and 682 ms for 9,689 entries (row 2026-12-19T06:54Z (bundle)), both intact, while re-evaluation rescans ran. The cost is far below any read bound at this size; the close stage decides whether this settles the entry.

## DW-77: Limits of `evidence.enable_history` for later evidence tables

- Status: resolved
- Owner: Story 2.2
- Source: Story 2.1, code review (2026-12-04)
- Severity: low
- Detail: Three limits of the history pattern (`migrations/0007_evidence_hardening.sql:18-47,82-109`), none met by a table today. (1) A stored generated column: `NEW` holds no value for it in a `BEFORE` trigger, so `NEW::text` never equals `OLD::text` and every write that changes nothing makes a new version (against rule 1). (2) A partitioned target: the row trigger runs with the partition's name and looks for `<partition>_history`, so the first change fails. (3) Cost: the trigger reads `pg_attribute` and plans one dynamic `INSERT` for each changed row; measure a bulk update before a hot table (findings, Story 2.4) uses it, and consider a statement trigger with a transition table. The first story that calls `enable_history` checks its table against (1) and (2), or adds a refusal to `enable_history`. The missing index is DW-73.
- Resolution: Story 2.2 (2026-12-05): `inventory.connections` and `inventory.artifacts` have no generated column and are not partitioned (comment in `migrations/0009_inventory.sql`). Limit (3), the cost of the trigger on a hot table, stays with Story 2.4 (findings), as the entry says.
- Measurement (Story 2.4 Build, 2026-12-06), limit (3): `scan.findings`, `scan.scans` and `feeds.grype_databases` have no generated column and are not partitioned. On a migrated test database (the `test-db` AGE Pod, reached through `kubectl port-forward`, because the `mise run dev` deployment was not running), 1,000 findings with 300-byte descriptions: insert in one `jsonb_to_recordset` statement about 1.3 s, including sending the 0.4 MB parameter; an update of all 1,000 rows with the history trigger about 530 ms; the same update without the trigger about 130 ms. So a changed finding costs about 0.4 ms more for its history version. A first scan only inserts, and an unchanged rescan writes no row (`scan/store.rs`, `IS DISTINCT FROM`). The cost matters only when a re-evaluation changes many findings (Story 4.2). Re-measure there, and consider a statement trigger with a transition table if a run changes more than about 10^5 rows.

## DW-78: Evidence migrations 0004 to 0008 keep replaced definitions

- Status: resolved
- Owner: Daniel (decision before `main` moves at the end of Epic 2)
- Source: Story 2.1, code review (2026-12-04)
- Severity: low
- Detail: Decision needed, deferred by the unattended rule (the reviewer gave no recommended fix). Migration 0007 replaces `write_history`, `refuse_truncate`, `ensure_partitions` and `enable_history` of 0005, and 0008 replaces `ensure_partitions` again. The NOTE in `0004_evidence_ledger.sql:12` says that the per-schema default revoke keeps later functions closed; 0007 says that it has no effect. No release holds these migrations yet (`main` is at Epic 1). Option A: keep the forward-only files (the Build decision; no reset). Option B: fold 0007 and 0008 into 0004 and 0005 before `main` moves; this needs a reset of each database that applied them (the `mise run dev` namespace), because sqlx refuses a changed applied migration.
- Resolution: Daniel (2026-12-08, Epic 2 end): Option A. The forward-only migrations 0004 to 0008 stay as they are; no fold and no database reset. The final schema is the same in both options.

## DW-79: Story 1.2 tests with several subjects in one test, and two unexplained floors

- Status: open
- Owner: `mise-tasks/check/chart.test.mjs`, `control-plane/tests/migrate.rs`, `mise-tasks/check/api.test.mjs`, `mise-tasks/check/chart-external.test.mjs` (the next change that touches each)
- Source: Story 2.1, TEA test review (2026-12-05), `_bmad-output/test-artifacts/test-reviews/test-review-2-1-tamper-evident-evidence-ledger.md`
- Severity: medium
- Detail: Findings in Story 1.2 tests, where Story 2.1 removed the `VAL-n` prefix only. (1) Registry row M3, medium: `chart.test.mjs:79` (`bundled install separates the logins and pins every image`) asserts image pins, Secrets, hook annotations, probe paths, a SeaweedFS flag and claim sizes; `tests/migrate.rs:53` (`migrate_prepares_the_database_once`) asserts the catalogue, the bucket, the rights of the application login, the output and the second run. A failure does not name its subject. Fix: split each test by subject. For `migrate.rs` each new test costs one more `armoury migrate` run (10 s to 40 s in `check:test-db`), so weigh the split against the run time. (2) Registry row L6, low: the floors `9` (`api.test.mjs:68`) and `4` (`chart-external.test.mjs:89`) have no name and no comment; the contract now has more than nine operations.

## DW-80: Story 2.1 tests: five low gaps from the third test review

- Status: open
- Owner: `control-plane/tests/evidence_verification.rs` (Story 9.7, with DW-72), `mise-tasks/check/chart-evidence.test.mjs`, `control-plane/tests/blackbox/mod.rs` (the next change that touches each)
- Source: Story 2.1, TEA test review 3 (2026-12-05), `_bmad-output/test-artifacts/test-reviews/test-review-2-1-tamper-evident-evidence-ledger.md`
- Severity: low
- Detail: Found by reading; no mutation was run. (1) AC 7: a verification that checks each page alone passes the page test (`evidence_verification.rs:237-254`); fix: remove `seq` 1001, expect `first_broken.seq` 1002, put it back. (2) AC 7: no case has a stray row and a chain break together, so the condition `seq <= broken.seq` (`src/evidence/verify.rs:148-152`) has no assertion; fix: in the stray loop (`:266`) also change the subject of `seq` 3 and expect the lower `seq`. (3) AC 9: `ports()` (`mise-tasks/check/chart-render.mjs:83`) drops `endPort`, and the ingress test (`chart-evidence.test.mjs:48-54`) does not pin the list of sources; fix: `assert.deepEqual(rule.ports, [{ protocol: 'TCP', port: 8333 }])` and `only(rule.from, ...)`. (4) AC 3: a CronJob with `suspend: true` passes (`chart-evidence.test.mjs:84-88`); fix: one assertion on `cron.spec.suspend`. (5) `serve()` takes its port by bind and release (`tests/blackbox/mod.rs:143`, `:363`), and nextest runs each test in its own process, so another test can take the port before the child binds it; the chance is small and was not measured; partial fix: after the connect succeeds, fail when the child has exited. Story 2.2 (2026-12-05) applied this partial fix in `serve()`; items (1) to (4) stay open. Story 2.3 (2026-12-05) touched `tests/blackbox/mod.rs` (module list only) and left items (1) to (5) as they were. Story 2.4 (2026-12-06) touched it as well (the module list and a per-server `ARMOURY_FEEDS_DIR`) and left items (1) to (5) as they were.
- Accepted, no fix: a partition warning limit below one month (`src/health/storage.rs:25-26`) passes `warns_when_less_than_one_month_of_partitions_remains` on the last days of a month, because the query reads `now()` in an application session and the test clock is for a superuser only. A longer limit fails on every date.
- Progress (Story 3.1, Build, 2026-12-08): `tests/blackbox/mod.rs` gained the agent port address and its readiness wait (ATDD); the five gaps are not in that file's changed lines and stay open.
- Progress (Story 3.4 TEA test review, 2026-12-10): one more low item in `control-plane/tests/blackbox/mod.rs`, from the registry row H1: `Settings::serve` waits a fixed 100 ms after its readiness loop (line 215) and then checks that the child still runs, to see another process on the released port. A child that needs more than 100 ms to fail its bind is not seen. Fix with the next change of that helper: let the binary bind port 0 and report its address, as the agent port does. Story 3.4 changed 3 other lines of the file.
- Progress (Story 3.4 TEA test review, second run, 2026-12-10): one more low item in the harness, from the isolation worker: temporary folder names without the process ID in `control-plane/tests/blackbox/mod.rs:147` and `:183` (`armoury-serve-feeds-<nanos>`, `armoury-serve-tmp-<nanos>`), `blackbox/sbom.rs:44` and `blackbox/scan.rs:40`. Two test processes that start in the same clock tick share one folder, and `Server::drop` removes it. Story 3.4 fixed the same class in `blackbox/agent_operator.rs:77` (TR13). Fix with the next change of these helpers: add `std::process::id()`. The H1 row of line 215 is unchanged.
- Progress (Story 4.5, Build review of the second test review fixes, 2026-12-13): Story 4.5 hit the same class in `log_path` (two parallel `bundle_verify_tar` tests shared one stdout file in 7 of 9 runs, macOS clock in microseconds) and added a random part there. `armoury-serve-feeds-<nanos>` and `armoury-serve-tmp-<nanos>` (`blackbox/mod.rs:156`, `:211`), `Workspace::create` (`blackbox/bundle/mod.rs:29`), `blackbox/sbom.rs:44` and `blackbox/scan.rs:48` still use the clock only. Fix with the next change of these helpers: one named unique-suffix helper for every site.

## DW-81: Provider APIs are proven against stubs only

- Status: open
- Owner: Daniel (read-only ECR, Artifact Registry and Docker Hub credentials, before `main` moves at the end of Epic 2)
- Source: Story 2.2, Build (2026-12-05)
- Severity: medium
- Detail: ECR (`GetAuthorizationToken`, `DescribeRepositories`, SigV4 by hand), Artifact Registry (RS256 JWT grant, `packages.list`) and Docker Hub (`/v2/auth/token`, `namespaces/{ns}/repositories`) are tested against local stubs (`control-plane/src/inventory/providers/tests.rs`), and the SigV4 signature against a Python computation of the same canonical request, not an AWS test vector. No test reaches a real provider. Run each provider once against a real account (read-only credentials) before the epic closes, and pin an AWS SigV4 vector if one fits the `ecr` JSON call.
- Progress (Story 2.3, Build review, 2026-12-05): the SBOM job redacts the session's exchanged tokens (ECR registry password, Google access token) from Syft's stderr (`sbom/mod.rs`, `session.secrets()`), but only a Basic connection is tested end to end; a served test needs the ECR or Google token-exchange stub in the blackbox.
- Progress (Story 2.12 close, 2026-12-08): re-owned from Story 2.12 to Daniel. The minute-29 run connects an anonymous in-namespace registry (spec D1), and the dev cluster has no read-only provider credentials, so no provider API was reached. The Epic 2 decision report lists this entry.


## DW-82: River stores at most 32767 attempts

- Status: accepted
- Owner: `control-plane/src/inventory/enumerate.rs`
- Source: Story 2.2, Build (2026-12-05)
- Severity: low
- Detail: The spec asked for `max_attempts` `i32::MAX`; River's `max_attempts` column is `smallint`, and `riverqueue` 0.5.0 clamps an insert to 32767. The worker snoozes instead of failing on the last attempt, so the job is never discarded (AC 4); at 1 h per retry the clamp is reached after about 3.7 years. River also appends one error per failed attempt to `river_job.errors`, so a job that fails hourly for a year carries about 8,760 entries in its row. The two `Snooze` outcomes of the worker (the 5-minute budget and the last attempt) have no executed test: one needs an injected clock, the other `attempt = max_attempts` set by SQL. Story 2.3 (2026-12-05): the SBOM job (`inventory/sbom/mod.rs`, kind `inventory.sbom`) copies the pattern: `max_attempts` 32767, the last attempt snoozes, and its last-attempt `Snooze` has no executed test either. Story 2.4 (2026-12-06): the scan job (`scan/mod.rs`, kind `scan.artifact`) copies it too: `max_attempts` 32767, the last attempt snoozes (untested, as above). It also snoozes with `backoff(attempt)` while a connected start has no DB; a snooze keeps the attempt count, so that wait stays 1 min until the download ends.

## DW-83: An edit while an enumeration runs

- Status: resolved
- Owner: Story 2.5 (continuous onboarding)
- Source: Story 2.2, Build (2026-12-05)
- Severity: low
- Detail: `jobs().retry` returns a running job unchanged, so a running attempt keeps the old URL, mode and credentials and can still record its result (status `ok` or `failing`) after the edit; the edited settings run only at the next attempt or enumeration. Story 2.5's schedule makes the next run certain; cancel the running attempt on an edit if that is not soon enough.
- Resolution: Story 2.2, Build review (2026-12-05): a running attempt reads a digest of the connection settings at start and compares it in each write (row locked); after an edit it writes nothing and snoozes, so the next run starts from the first page with the new settings (`tests/enumeration_failures.rs::an_edit_during_an_attempt_restarts_it_with_the_new_settings`). A waiting job is cancelled and replaced by a fresh one on an edit.

## DW-84: Enumeration reads one digest at a time

- Status: open
- Owner: `control-plane/src/inventory/registry/` (the next change that touches it)
- Source: Story 2.2, Build (2026-12-05)
- Severity: medium
- Detail: `Registry::images` sends one manifest `HEAD` per tag, one after another, and a page of 100 repositories commits only when all of their tags are read. A repository with thousands of tags can make one page outlast the 5-minute budget and approach the 15-minute job timeout. Measure at the scale anchor; bounded concurrency per page, or a smaller page for large repositories, are the upgrade paths (`ponytail:` note in `registry/mod.rs`). Since the Story 2.2 review, progress commits after each repository (`Cursor.skip`; image-less repositories at most once a second) and the budget is checked after each, so a page no longer restarts from its start; but one repository with thousands of tags can still reach the in-job deadline (14 min), and the attempt then fails visibly with `unreachable` and resumes at that repository.
- Progress (Story 2.8 Build, 2026-12-07): enumeration also sends one manifest `GET` per digest that the repository does not have with a media type yet, one at a time (on Docker Hub a `GET` counts as a pull); a known digest costs nothing more. A digest whose manifest stays unreadable is read again in every run. Measure with the `HEAD`s at the scale anchor.
- Progress (Story 2.8 Build review, 2026-12-07, medium): a `GET` that fails with a code other than `not_found` or `invalid_response` (429, 5xx, a timeout) fails the run, as a `HEAD` does (spec rule), and media types commit only with their repository. The first run after migration 16 reads every present registry digest once, and a new connection reads each digest besides Syft's pull; so a Docker Hub repository with more unread digests than the pull quota (or than the 14-minute deadline allows) restarts from its first digest in every attempt and its connection stays `failing`. Settle at the scale anchor: commit media types inside a repository, cap the `GET`s per run, or record a throttled digest as unread (read next run).
- Progress (Story 2.13 Build, 2026-12-08): the in-cluster fleet registry (330 repositories, 3,030 tags, catalog mode) was fully in scope 1m 20s after connect (`perf/scale-anchor/record.md` row 2026-12-08T11:10Z). The one-digest-at-a-time path is not a bottleneck at the scale anchor on a near registry; a slow remote registry is not measured.
- Progress (Story 2.13 close, 2026-12-08): the scale-anchor part is settled: enumeration is not a bottleneck there. Owner moved from Story 2.13 to the registry code, because the open part (Docker Hub pull quota, a slow remote registry, `GET`s per run) needs a change in `inventory/registry/`, which no remaining Epic 2 story changes.

## DW-85: Settings → Connections shows the first 100 connections

- Status: resolved
- Owner: Story 2.11 (Software list, the shared pager)
- Source: Story 2.2, Build (2026-12-05)
- Severity: low
- Detail: `loadConnections` asks for one page of 100 (`ponytail:` note in `settings/connections/connections.ts`); the API pages with a cursor and a total. Add the pager "1–25 of N" when the shared list pager exists.
- Resolution (Story 2.11 Build, 2026-12-08): Settings → Connections pages 25 at a time with the shared `lib/design/Pager.svelte` ("1–25 of N · page 1 of M", the visited cursors kept); Software's error band reads the first 100 connections (`ponytail:` note in `lib/software/software.ts`).

## DW-86: One SBOM run holds the whole SBOM in memory, per connection

- Status: open
- Owner: `charts/armoury/charts/control-plane/` (the next chart change: `ephemeral-storage` requests for the `/tmp` and `feeds` emptyDirs, or a volume for the feeds)
- Source: Story 2.3, Build (2026-12-05)
- Severity: low
- Detail: `tools::run` reads Syft's whole stdout into memory, and the worker parses it and uploads it in one PUT, so each worker holds up to about twice the SBOM size besides Syft itself (default limit 2 workers, `2Gi`). An image digest under two connections gets two Syft runs (spec decision, `ponytail:`); reusing a `done` SBOM of the same digest is the upgrade path. Each job also opens its own registry session (an ECR or Google token exchange per artifact). Measure memory and provider call rates at the scale anchor.
- Progress (Story 2.3, Build review, 2026-12-05): the default memory limit is now `3Gi`. Also open (medium, not reproduced): Syft's layer downloads use the `/tmp` emptyDir (`control-plane.sbom.scratchSizeLimit`, default `20Gi`); an image, or two concurrent images, above it makes the kubelet evict the whole Pod, and the job runs again after the restart. Settle at the scale anchor: measure the scratch use of the largest images, and either check layer sizes before Syft runs or set an `ephemeral-storage` request.
- Progress (Story 2.4, Build, 2026-12-06): the scan job also holds data in memory. It reads the SBOM whole from the object store, writes it to the run folder, and holds Grype's whole JSON output (about 1 MB for 400 matches) while it parses, uploads and stores it; two scan workers. The findings go to Postgres as one JSON parameter. Grype opens the 3.5 GB DB from the `feeds` emptyDir; its page cache counts toward the container's memory cgroup but can be reclaimed. Measure at the scale anchor with the SBOM figures.
- Progress (Story 2.4, Build review, 2026-12-06): each connected Pod start downloads the Grype DB again (190 MB, 3.5 GB unpacked) into the `feeds` emptyDir (`10Gi`), also in `ci:e2e` and previews; neither emptyDir has an `ephemeral-storage` request, so the scheduler does not count them. The peak memory of `grype db update` beside two Syft runs is not measured. Measure both at the scale anchor; upgrade paths: a volume claim (Stories 4.1, 4.6) and `ephemeral-storage` requests.
- Progress (Story 2.6, Build, 2026-12-06): a package SBOM is held in memory the same way. Its archive (at most 1 GiB) and the unpacked source (at most 4 GiB, 200 000 entries) also sit in the run folder under `/tmp` while Syft runs, beside any image layers; every SBOM job of a feed reads the package's listing again to find its archive. Measure the scratch use with the image figures.
- Progress (Story 2.13 Build, 2026-12-08): during the full run (`perf/scale-anchor/record.md` row 2026-12-08T11:10Z) the control plane had 0 restarts and 0 OOM kills; `kubectl top` read 1,993m CPU (the 2-CPU limit) and 373 Mi working set at 37 min. Memory is not the limit at default values; CPU is (DW-111).
- Progress (Story 2.13 close, 2026-12-08): the memory part is settled at default values. Owner moved from Story 2.13 to Story 4.1, because the open part (the scratch use of the largest images, the peak of a Grype DB download, `ephemeral-storage` requests or a volume claim) belongs with the DB download and staging that Story 4.1 changes.
- Progress (Story 4.1, Build, 2026-12-10): the control plane now downloads the Grype DB archive itself (208 MB) on a schedule, checks its SHA-256 and imports it; the `feeds` emptyDir keeps the current and previous versions, so `control-plane.feeds.sizeLimit` is `14Gi` (7 GB for two versions plus a 3.7 GB staging import). A Pod restart still empties it. The volume claim part moves to Story 4.6 at the 4.1 close: an air-gapped import must survive a restart.
- Progress (Story 4.1 close, 2026-12-10): owner moved from Story 4.1 to Story 4.6. Story 4.1 settled the download, staging and the two-version size (`14Gi`); the open part (a volume claim or `ephemeral-storage` requests, the scratch use of the largest images, the peak of an import beside two Syft runs) belongs with the bundle import, whose DB must survive a Pod restart. Severity stays low.
- Progress (Story 4.6 close, 2026-12-17): owner moved from Story 4.6 to Story 4.8. Story 4.6 kept the emptyDir (plan decision, unattended, recommended option): after a Pod restart the same bundle imports again, because its Grype DB counts as newer than the missing folder (`bundle_import.rs::after_the_grype_folder_is_gone_the_same_bundle_imports_again_but_an_older_one_does_not`), and the chart README says so. The upload and its unpacked files also use `/tmp` (`control-plane.sbom.scratchSizeLimit`, about twice the bundle). Still open, all measurements: the scratch use of the largest images, the peak of an import or a DB update beside two Syft runs, and then `ephemeral-storage` requests or a volume claim. Story 4.8 runs the scale anchor, where these figures come from. Severity stays low.
- Progress (Story 4.8 Build, 2026-12-19): the two full `perf:reeval` runs had 0 control-plane restarts and 0 OOM kills (`perf/reeval/record.md` row 2026-12-19T06:22Z (online), row 2026-12-19T06:54Z (bundle)). The lab workers have 26 GB root disks; with two Grype DBs (7.6 GB), the DW-179 copy (3.8 GB) and the 1.1 GB fleet registry, worker 2 had 5.3 GB free during the online diff (the kubelet evicts at about 3.9 GB), and the two 50-image online smoke runs on that node were evicted for ephemeral storage. So `ephemeral-storage` requests (or a volume for the feeds) matter: the scheduler counts no emptyDir use today.
- Moved (Story 4.8 close, 2026-12-19): the measurements are done (no restart or OOM kill at the scale anchor; the online smoke runs were evicted for node ephemeral storage). The fix is a chart change, which the Story 4.8 Never list forbids (measure, do not tune), so the entry moves to the control-plane chart. Severity stays low.
- Progress (Story 4.14 close, 2026-12-23): `control-plane.resources.requests.ephemeral-storage` is `12Gi` (DW-202). It covers the `feeds` emptyDir (two DBs and a staging import), not the peak of `/tmp` (image layers, the copy of the feed-delta diff, a bundle import). A cluster whose nodes cannot allocate 12Gi leaves the Pod `Pending`; the chart README says so. Still open: the `/tmp` peak, and a volume for the feeds.
- Progress (Story 4.15 Build, 2026-12-23): the `12Gi` request also counts during a rollout, when the old and the new Pod exist together. A lab node can allocate 24,788,231,741 bytes, so it holds one control-plane Pod, not two. With the dev Pod and two parallel `perf:reeval` runs, no node had a place, and both rollouts ended at the 10 min progress deadline (rows 2026-12-23T16:28Z). One run at a time rolls out. An operator with one node that fits only one such Pod cannot do a rolling upgrade: decide on the `Recreate` strategy or a smaller request.

## DW-87: Signatures and attestations are enumerated as images and fail their SBOM for ever

- Status: resolved
- Owner: Story 2.8 (OCI artifacts beyond container images)
- Source: Story 2.3, Build dev check (2026-12-05)
- Severity: medium
- Detail: Enumeration (Story 2.2) records every tag's digest as an `image`, including cosign signatures (`sha256-<hex>.sig`) and attestation manifests (`sha256-<hex>` tags). Syft refuses them ("unsupported layer media type(s): … application/vnd.dev.cosign.simplesigning.v1+json", "missing architecture or OS from image config"), so they stay `sbom_failed` and retry hourly without end. Evidence: on the dev deployment, of the 143 `ghcr.io/stefanprodan/podinfo` artifacts, 43 failed as cosign signatures and 25 as attestation manifests, while the other 75 got SBOMs. Story 2.8 classifies OCI artifacts by media type (`oci_artifact`); until then these rows count as coverage gaps. Fix there: classify by manifest and config media type at enumeration, and enqueue SBOM jobs for images only.
- Progress (Story 2.5 Build, 2026-12-06): `scan.backlog()` counts these jobs in the `sbom` stage's `failed` (state `retryable`); the dev deployment showed `failed` 66 with no completion. They are not remaining work, so they do not hold back the estimate.
- Progress (Story 2.8 Build, 2026-12-07): enumeration reads each new digest's manifest once (`registry/media.rs`) and records signatures, attestations, referrers indexes and charts as `oci_artifact` with their media type; a pre-2.8 row is read once and reclassified in place. Their SBOM job writes `unsupported` (reason with the media type) without Syft and completes, and enumeration enqueues no job for a `done` or `unsupported` SBOM, so nothing retries. Served tests: `tests/oci_artifacts.rs`. Resolve at the story close after the dev check on podinfo.
- Progress (Story 2.8 Build review, 2026-12-07): two shapes still go to Syft as images and retry: an index with `"manifests": []` and no `artifactType` (classified by the index type, as the spec rule says), and an unreadable manifest (no media type, read again in every run). Low and not seen on the dev registries.
- Resolution (Story 2.8 close, 2026-12-07): media-type classification and the `unsupported` SBOM state (change `sppoqrxq`, `d644dd736d42`; CI run 47910273391 green). On the dev deployment after the close-stage restart: 76 podinfo images with SBOM `done`, 192 OCI artifacts with SBOM `unsupported`, no registry row without a media type, and no failed or retryable SBOM job. The two low residual shapes moved to DW-106.

## DW-88: The ARC runner cache volume fills up and nothing prunes it

- Status: open
- Owner: Daniel (GitOps devops/arc, the ARC shared cache volume)
- Source: Story 2.3, close stage (2026-12-05)
- Severity: medium
- Detail: CI run 47510768867 (`f76497c7b71b`) failed `cluster` with "Disk quota exceeded" in `/cache/armoury/cargo-target` while it linked the test binaries. CI run 47512902105 (`9d45fc43d3b7`) then failed `cluster`, `codeql` and `e2e` in the `mise-action` step: "Failed to install core:rust@1.100.0: Disk quota exceeded (os error 122)" under `/cache/armoury/xdg/mise/`. No repository task ran, so a repository change cannot fix it, and every ARC job fails until space is freed. Likely cause: Cargo never deletes an old build unit (the local reason for `mise run clean`), and Story 2.3's `tokio` features (`process`, `io-util`) gave new unit hashes for most crates. Fix: free the volume (for example remove `/cache/armoury/cargo-target`), then rerun the run; add a prune of old units on the runners (a CI design change for Daniel to decide).
- Progress (Story 2.3 close, 2026-12-06): Daniel grew `arc-runners-cache` to 60Gi in GitOps `devops/arc/values.yaml` (`cacheSize`, in place on `cephfs-rwx`); Argo CD `arc-ops-microcloud-k8s` Synced and Healthy; `/cache` 60G, 21G used. Still open: nothing removes old Cargo build units sooner than the fortnightly 7-day atime prune, so the volume fills again over time.
- Progress (Story 2.3 close, 2026-12-06): on the larger volume, CI run 47595080138 (`94d6fc4bc4fa`) passed every job, `ci-gate` included, so the blocker is gone. The pruning item stays open with Daniel.
- Progress (Story 4.4 close, 2026-12-12): the volume is full again and blocks the Story 4.4 close. Renovate run 48950566646 failed `cluster` at 08:17 UTC with "Disk quota exceeded" in `/cache/armoury/cargo-target`. The rerun (attempt 2) of the `develop` run 48950209286 (`7725ed6b`) failed `cluster`, `e2e` and `codeql` in `jdx/mise-action` with "Disk quota exceeded (os error 122)" under `/cache/armoury/xdg/mise/`. Attempt 1 of that run lost every test-DB connection from 08:24 UTC (`WouldBlock`, then `PoolTimedOut`, 52 tests), probably from the same cause. Needed from Daniel: free the volume, then rerun run 48950209286. Attempt 3 (09:10 UTC, failed jobs only) failed the same way, so the volume did not free itself.
- Progress (Story 4.4 close, 2026-12-12, at Daniel's request): `/cache` was 60G of 60G; `/cache/armoury/cargo-target` held 50G, `xdg` 4.2G, `mise` 4.0G, `/cache/mise` 2.1G. After attempt 4 of run 48950209286 ended (no armoury runner Pod left), `rm -rf /cache/armoury/cargo-target` ran from `arc-runners-runner-td2cb` (context `omni-ops-microcloud-k8s`, namespace `arc-runners`) at 10:24 UTC: 11G used, 50G free. The next CI run builds from the start once. Still open: nothing prunes old Cargo units sooner than the fortnightly 7-day atime prune, so the volume fills again in about 10 days at this rate.
- Progress (Story 4.4 close, 2026-12-12): after the cleanup, every ARC job installed its tools again; CI run 48999384455 (`0c37fa17`) passed `ci-gate`. `/cache` held 13G at 11:21 UTC. The owner stays Daniel: the volume needs a prune of old Cargo units.

## DW-89: Grype's coverage alerts are not kept

- Status: open
- Owner: Story 8.1 (data-quality scoring model: scan coverage and record quality are its inputs)
- Source: Story 2.4, Build review (2026-12-06)
- Severity: low
- Detail: Grype's JSON output has a top-level `alertsByPackage` (the podinfo probe: 110 packages "from EOL distro alpine 3.18.3 - vulnerability data may be incomplete"), and its stderr warns when Go matching falls back to module granularity. `scan/grype.rs::parse` reads neither, and `tools::run` drops stderr on success, so such an artifact is a plain `done` scan. The whole output is kept in the object store (`scan.scans.output_key`), so the alerts can be read later. Fix with Story 4.9 (end-of-life) or Story 2.9 (coverage): store an alert count or an end-of-life flag on `scan.scans`.
- Progress (Story 4.9 close, 2026-12-20): owner moved from Story 4.9. Its decision D3 (`architecture.md` "End-of-life data") leaves OS releases out: endoflife.date names them without a package purl, and the SBOM's distro is not stored. So Story 4.9 judges packages only and does not read Grype's alerts. An EOL-distro or incomplete-data alert is a data-quality input (scan coverage, record quality), so Story 8.1 owns it. Severity stays low.

## DW-90: The control plane's 5-connection pool times out at start under the parallel served tests

- Status: resolved
- Owner: `control-plane/src/postgres/mod.rs` (`lazy_pool`), the next change that touches it
- Source: Story 2.4, Build verification (2026-12-06)
- Severity: medium
- Detail: `mise run check:test-db` failed once with `tests/connections.rs::credentials_never_reach_responses_logs_or_plaintext_columns` (a 500 on the connection create, 55 s), then passed 90 of 90 on an unchanged tree. Served-test logs show "pool timed out while waiting for an open connection" in the first seconds after a start: River's notifier and leader election, and Story 2.4's scan backfill, wait for one of the 5 pool connections (3 s acquire timeout) while many test servers connect through one `kubectl port-forward`. A log from 2026-12-04 shows the same error, so it predates Story 2.4, but the third queue (`scan`) and the start backfill add load. Settle: count the connections River holds per queue, then raise `max_connections` or delay the backfill; check that `ci:cluster` stays green on the next pushes.
- Progress (Story 2.5 Build, 2026-12-06): seen again. The periodic re-enumeration adds one insert and one `inventory.reenumerate` job at each leader start (`run_on_start`). One full `check:test-db`, run while an `okteto deploy` ran, failed 3 of 97 tests with a 401 or 500 in the first seconds of a served test; subsets of `connections`, `enumeration` and `enumeration_failures` (with `onboarding`) then failed one test in two of three runs, and the serve logs showed `River job fetch failed; retrying: pool timed out while waiting for an open connection`. The baseline commit `1e71ae0c` (no Story 2.5 code) failed the same subset the same way (`credentials_never_reach_responses_logs_or_plaintext_columns`, 401), so the flake predates the story; the next full run passed 97 of 97. The pool size is unchanged.
- Progress (Story 2.5 Build verification, 2026-12-06): after the review patches the full `check:test-db` ran 103 of 104; `connections.rs::stored_credentials_go_only_to_their_registry` got a create 500. Its run started 16 served tests at once, and their logs show River's leader election and notifier failing with "pool timed out while waiting for an open connection" in the first 4 s, before any Story 2.5 job ran. A run of the `connections`, `onboarding`, `onboarding_runs`, `backlog` and `keyring_rotation` binaries passed 19 of 19 on the same tree. The flake now shows on most full runs (three of four this day), so it can turn `ci:cluster` red: settle it before Story 2.6 adds more served tests.
- Progress (Story 2.5 close, 2026-12-06): it turned `ci:cluster` red. CI run 47677948698 (`c18a50b6ff32`) failed 2 of 104 onboarding tests (a 401 and a missed discovery). Locally, with every served log kept, three full runs failed 3, 0 and 2 tests; each 500 or 401 logged "pool timed out while waiting for an open connection" (for example `listing connections failed`). sqlx logged acquire waits of 2.0 to 3.0 s at start and later, so the 3 s `ACQUIRE_TIMEOUT` is the edge. The test Postgres used about 0.25 of its 2 CPUs and the local port-forward about 1 % CPU, so the wait is in the port-forward path, not Postgres CPU. Story 2.5's 2 s test interval ran ticks back to back; the fix change `wtwswxmk` (10 s, not pushed) removed that, and its run failed 1 of 104: a create 500 from a pool timeout 7.4 s after a server start. Settle here, then close Story 2.5: size the pool from the worker counts (inventory 2, SBOM up to the CPU count, scan 2, plus River and HTTP) or raise the acquire timeout with a separate 3 s bound for `readyz`, and give the test Pod `max_connections` room for the larger pools.
- Progress (Story 2.5 close, unattended, 2026-12-06): fixed in change `wtwswxmk`. The pool has one connection per job worker plus 8 shared (`postgres::pool_size`; 20 for 8 SBOM workers), the acquire timeout is 10 s, and `readyz` bounds its database check at 3 s itself (`health::DATABASE_TIMEOUT`). The `test-db` Pod allows `max_connections=400` (2Gi memory limit). Two full `check:test-db` runs after the pool change logged no "pool timed out" in any served test started by them; their failures were the timing of two tests, fixed in the same change (`tests/backlog.rs` bounds the estimate by the measured delay; `tests/blackbox/sbom.rs::sbom_job_waits` measures the backoff from when the job is seen waiting, not from the attempt's start).
- Resolution: Story 2.5 close (2026-12-06), change `wtwswxmk` (`4fb56f42`): pool sized from the worker counts, 10 s acquire timeout, 3 s `readyz` bound, test Pod `max_connections=400`. Five full `check:test-db` runs logged no pool timeout in 421 served tests; CI run 47700674848 on `4fb56f42` passed `cluster` and `ci-gate`.

## DW-91: An e2e test fails when the CI test container cannot resolve the cluster API host

- Status: open
- Owner: `web/e2e/cluster.ts` (`kubectl`), the next change that touches it
- Source: Story 2.4, close stage (2026-12-06)
- Severity: low
- Detail: CI run 47652201851 (`1b2f6ea248dc`), job `e2e` 146090580394: `a11y.spec.ts:297` ("at 900px an open panel shows alone with Back") failed in its first `kubectl` call (`get secret armoury-bootstrap-admin`, from `bootstrapAdmin`) with "Unable to connect to the server: dial tcp: lookup dev-vcluster-k8s.curlew-vibes.ts.net on 10.109.150.106:53: read udp ...: i/o timeout". The other 41 tests and `e2e-airgap` passed, and the same test passed in `mise run e2e` and in run 47595080138. So the cluster DNS of the test container failed for a short time, not the product. `kubectl` in `cluster.ts` has no retry. Settle if it repeats: retry a read-only `kubectl` call on "Unable to connect to the server", or read the bootstrap admin Secret once per run.
- Progress (Story 2.4 close, 2026-12-06): the next run, 47655876152 on `2837faaef5df`, passed `e2e` with no change to the tests, so the failure did not repeat.

## DW-92: A deleted connection's artifacts are never marked no longer present

- Status: resolved
- Owner: Story 2.9 (Home summary: which artifacts count as in scope)
- Source: Story 2.5, Build review (2026-12-06), finding B4
- Severity: medium
- Detail: `inventory.artifacts.connection_id` is `ON DELETE SET NULL` (Story 2.2, `migrations/0009_inventory.sql`; `tests/evidence_coverage.rs` asserts the artifact stays), so no enumeration reaches those rows again: they keep `removed_at` NULL and get no `artifact.removed`. Posture counts that read "present" as `removed_at IS NULL` would count them. Settle in Story 2.9: count only artifacts with a connection, or mark a deleted connection's artifacts in the delete transaction.
- Resolution: Story 2.9 (2026-12-07): posture counts only artifacts with a connection and `removed_at` NULL (`control-plane/src/posture/store.rs` `SCOPE`); `tests/posture.rs` deletes a connection and checks that its artifact counts nowhere. The rows keep `removed_at` NULL; nothing else reads them as present yet.

## DW-93: A job left running by a hard kill still delays its connection's re-enumeration

- Status: open
- Owner: `control-plane/src/main.rs` (`RESCUE_AFTER`), the next change that touches it
- Source: Story 2.5, Build review (2026-12-06), finding A1
- Severity: low
- Detail: After an OOM kill or a node loss (not a SIGTERM, which cancels jobs and makes them available again), an `inventory.enumerate` job stays `running`, and its per-connection uniqueness skips every tick until River's rescuer frees it. Story 2.5 set `rescue_after` to 26 min (above the SBOM job's 25 min timeout), down from River's 1 h default; the dev deployment saw the 1 h case. So after a hard kill, discovery for that connection can take about 26 min plus one backoff, more than the 15 min of FR9. A shorter rescue age would rescue SBOM jobs that still run. Settle: per-queue rescue, or shorter SBOM jobs.
- Progress (Story 2.12 close, 2026-12-08): Story 2.12 removed from the owners. The minute-29 run has no hard kill (each run is a fresh namespace that ends in under 3 min), so it cannot show the delay; the path owner stays.
- Progress (Story 3.1, Build, 2026-12-08): `main.rs` gained the agent port wiring only; `RESCUE_AFTER` is unchanged, so the path owner stays.
- Progress (Story 4.5, Build, 2026-12-12): `main.rs` gained the `bundle` command wiring and the log writer choice only; `RESCUE_AFTER` is unchanged, so the path owner stays. The file is 495 lines.

## DW-94: A listed repository that answers 404 keeps its artifacts present

- Status: open
- Owner: Daniel (decision on Story 2.5 AC 3, through Correct Course, at the end of Epic 2)
- Source: Story 2.5, Build review (2026-12-06), findings E14 and A2
- Severity: low
- Detail: In repository-list mode a listed name that answers 404 (or 401, as GHCR does for a name it lacks) ends the run as `Missing`: the connection shows `failing` with `not_found` and names the repository, and by the spec rule nothing is marked removed (`enumerate/record.rs`, `removal::forget`). So the artifacts of a deleted listed repository stay present while the connection fails. This keeps a permission change from writing false `artifact.removed` evidence. Daniel decides whether AC 3 needs these marked; then a second-miss rule or a 404-only rule would do it.
- Progress (Story 2.5 close, 2026-12-06): re-owned from "Story 2.12 or a Correct Course on Story 2.5 AC 3" to Story 2.12 alone, because Story 2.5 closes with the spec rule unchanged. Story 2.12 runs a real registry end to end and can show whether the rule matters; a change to AC 3 still needs a Correct Course.
- Progress (Story 2.12 close, 2026-12-08): re-owned from Story 2.12 to Daniel. The minute-29 run connects its registry in `catalog` mode (spec D1), with no listed repository and no deletion, so it shows nothing about the rule. Only a change to AC 3 settles it.

## DW-95: Package feeds that need a bearer token cannot be connected

- Status: open
- Owner: `control-plane/src/inventory/packages/mod.rs` (the next change to feed auth)
- Source: Story 2.6, plan (2026-12-06), Decisions
- Severity: medium
- Detail: A feed connection takes `anonymous` or `basic` only (`inventory/packages/mod.rs::check`). npmjs.com private packages and GitHub Packages (npm) ask for a bearer token (`Authorization: Bearer`, `_authToken`), so they cannot be connected yet; a mirror that accepts Basic (Nexus, Artifactory, Verdaccio) can. Add a `token` auth type with the same origin rule (credentials only to the connection URL's origin) and redaction.
- Progress (Story 2.7, Build, 2026-12-07): not in scope (spec Decisions: the 2.7 ACs ask for the npm/PyPI auth set); the owner moved from Story 2.7 to `inventory/packages/mod.rs`. Also needs a token: a Cargo sparse registry whose `config.json` has `"auth-required": true` (crates.io alternatives such as Cloudsmith, Artifactory, Kellnr) sends `Authorization: <token>` without a scheme, so it answers `unauthorized` to Basic.

## DW-96: An sdist-only PyPI version without `egg-info` gets an SBOM with no package

- Status: open
- Owner: `control-plane/src/inventory/packages/` (`archive::LOCK_FILES`, the `go` below 1.17 caveat) and `control-plane/src/scan/` (a model's scan), the next change that touches them
- Source: Story 2.6, Build (2026-12-06)
- Severity: low
- Detail: Syft 1.57.2 reads a Python sdist's `<name>.egg-info/PKG-INFO` (setuptools) but not the root `PKG-INFO` alone (observed with `dir:` on an unpacked sdist: 0 packages; with `egg-info`: `pkg:pypi/six@1.15.0`). A version published only as an sdist by flit, hatch or poetry therefore gets a `done` SBOM with no package and no finding. Wheels, which PyPI prefers and the connector chooses first, are unaffected. Settle: show a zero-package package SBOM as a coverage gap, or add a caveat.
- Detail (Story 2.8 Build review, 2026-12-07): the same holds for a Docker AI model: its SBOM has one package of type `model` (no purl), which no Grype matcher covers, so its scan is `done` with no finding. Show a model's scan as "no vulnerability data for this type", not as clean.
- Progress (Story 2.7, Build, 2026-12-07): the same holds for a `.crate` without `Cargo.lock` (most library crates, for example `time-0.1.43.crate`): 0 packages, caveat `no_lock_file` (`tests/feed_kinds.rs::cargo_versions_are_fetched_checked_and_scanned` asserts it). A Go module zip lists its `go.mod` requirements but not the module's own version.
- Progress (Story 2.7, Build review, 2026-12-07): two lock-file caveat limits. `go.mod` counts as a lock file (spec), but a module with a `go` directive below 1.17 does not list its indirect requirements, so its SBOM misses them without the `no_lock_file` caveat. `archive::LOCK_FILES` is one list for all ecosystems, so a PyPI sdist built by maturin (a `Cargo.lock` in its root) loses the caveat although its Python requirements are not pinned. Settle with the caveat rule: keep the caveat for `go` below 1.17, and check only the ecosystem's own lock files.
- Progress (Story 2.11 Build, 2026-12-08): the display part is done: a `done` SBOM with 0 packages shows "No packages found" in its Software row and the gap sentence "We found no packages in it … Its issues are unknown, not absent." in its Issues cell, never "No issues". Still open: the caveat rule (a model's scan, `go` below 1.17, ecosystem lock files); move it at the Story 2.11 close.
- Progress (Story 2.11 close, 2026-12-08): owner moved from Story 2.11 to the connector and scan code. The display part is done; the caveat rule changes `inventory/packages/` and `scan/`, which no remaining Epic 2 story changes (2.12 and 2.13 prove the pipeline). Low severity, so a path owner is enough.

## DW-97: npm scope paging over search may miss reordered names

- Status: open
- Owner: `control-plane/src/inventory/packages/npm.rs` (a check of a large scope on `registry.npmjs.org`), for Daniel's decision at the Epic 2 end
- Source: Story 2.6, Build review (2026-12-06), finding B11
- Severity: medium (unverified)
- Detail: `inventory/packages/npm.rs` lists a scope (`@team/`) through `/-/v1/search` with `from` offsets. If the registry reorders results between pages, a name can be skipped; it is then not visited and the run's end marks its versions removed (false `artifact.removed`). The stub's list is stable, so no test can show it. Settle: enumerate a large scope on `registry.npmjs.org` twice and compare the names; if they differ, confirm a scope-found package with its packument before removal, or page by a stable sort.
- Progress (Story 2.12 close, 2026-12-08): re-owned from Story 2.12. The minute-29 run connects only an OCI registry (spec D1) and no package feed, so it did not exercise npm scope paging. The severity stays medium; the Epic 2 decision report lists this entry.

## DW-98: Two served tests have thin timing margins on a loaded CI runner

- Status: resolved
- Owner: `control-plane/tests/blackbox/mod.rs` (`logged_line`) and `tests/blackbox/onboarding.rs` (`NOTICED_WITHIN`), the next change that touches them
- Source: Story 2.6, close stage (2026-12-07)
- Severity: medium
- Detail: CI run 47726001814 (`d1f4b9d508d0`), job `cluster` 146324327874, failed 2 of 112 `check:test-db` tests: `onboarding::a_pushed_image_is_found_sbomd_and_scanned_without_a_trigger` ("fewer than 3 more inventory.enumerate jobs within 60s", 240.6 s) and `scan_feeds::a_start_enqueues_one_scan_for_an_sbom_without_one` (`tests/scan_feeds.rs:175`: no "scans enqueued" line within the 5 s of `logged_line`; the server log shows 1.0 to 1.6 s River statements, 2.1 to 2.3 s pool acquires and "River leader election timed out" in its first 5 s). The whole run was slow: the test step took 1521 s (78 slow tests) against 848 s (42 slow) in run 47700674848 for 104 tests; most tests that the story did not change took 1.5 to 2.5 times longer. The `e2e` (32 min, was 19) and `codeql` (25 min, was 18) jobs ran at the same time with a cold Cargo cache (new crates), and the test build itself took 8.5 min (was 2.5). Locally, `check:test-db` on the same commit passed 112/112 in 1083 s (104 tests took 950 to 990 s before the story), with these tests at 140 s and 87 s. Settle: give start-up log waits a bound that is measured from the server's "listening" line, or a larger fixed bound, and make the 60 s tick count wait from the first completed enumeration, without a weaker assertion.
- Progress (Story 2.6 close, 2026-12-07): the next run, 47734025293 on `3660cc8fbfef` (a docs-only change on top), passed `cluster` with `check:test-db` 112/112 in 976 s (48 slow), so both tests pass when the runner is not loaded. The margins stay thin.
- Progress (Story 2.7, Build, 2026-12-07): a third test has the same thin margin. A local `check:test-db` (120 tests, 98 slow, 1307 s; the story adds 9 served tests with real Syft, 1 with real Grype) failed `sbom_failures::a_failing_syft_marks_sbom_failed_and_retries`: "1 min, then 2 min: [51.707437, 119.172264]" (`tests/sbom_failures.rs:101`, bound 55 to 65 s). `tests/blackbox/sbom.rs::sbom_job_waits` measures `scheduled_at - now()`, so a late read under load shortens the first wait. The same test passed alone (58 s). Settle as above: measure the wait from the failed attempt, not from the read.
- Progress (Story 2.7 close, 2026-12-07): CI run 47813050011 (`604eb31c80d0`), job `cluster` 146608145537, failed 4 of 120 `check:test-db` tests in a 1968 s test step (84 slow; run 47734025293 took 976 s for 112): `readiness_store::readyz_is_not_ready_while_the_object_store_does_not_answer` (`tests/readiness_store.rs:51`, the message named the database, not the object store), `sbom_failures::a_failing_syft_marks_sbom_failed_and_retries` ("[54.431394, 118.41489]", `tests/sbom_failures.rs:101`), `sbom_runs::syft_on_path_makes_the_sbom` ("`armoury migrate` did not exit within 120s") and `scan::a_key_change_keeps_the_old_key_as_an_alias` (133 to 180 s each). The test database ran slow: plain `GRANT` and `REVOKE` statements took 1.0 to 2.5 s. The `armoury-arc` runner shares the cluster with the dev namespace, and the run overlapped an Okteto image build and two `mise run e2e` runs of the close stage. Locally, on a quiet cluster, `check:test-db` passed all four (65 s, 88 s, 81 s, 85 s). Do not run cluster work during a CI run; the margins stay thin.
- Progress (Story 2.7 close, 2026-12-07): fixed in change `rxkopmyq`. Cause: the test database Pod requested 250m CPU, and the namespace LimitRange gave it a default limit of 2 CPUs, so under CI load each statement took 1 to 2.5 s. `mise-tasks/check/test-db.yaml` now requests 1 CPU (limit 4). Test changes, none weaker on what each test proves: `blackbox::database::MIGRATE_LIMIT` (300 s kill limit of `armoury migrate`, was 120 s in six places); `sbom_job_waits` measures from the failed attempt's start (River's stored error `at`) to `scheduled_at`, so the lower bound is now the exact backoff (was 5 s under) and the upper bound allows the attempt's run time (`ATTEMPT_RUNS_WITHIN`, 30 s); `logged_line` waits up to 60 s (every caller expects the line); `more_completed` needs each further run within 60 s of the last; the readyz object-store test polls until the 3 s database check passes, then asserts the same message. Reviewed in a fresh session (nothing blocking). Run 47826114114 on `5a3cae08`, with the cluster quiet, passed `cluster` (`test-db` green) before these changes. Resolve when `ci-gate` is green.
- Resolution (Story 2.7 close, 2026-12-07): the test database CPU and served-test timing fixes (change `rxkopmyq`). CI run 47845062946 on `7a97b0830819`, attempt 2, passed `cluster` (`check:test-db` 120/120) on a runner that ran beside a cluster recovery; attempt 3 passed `ci-gate`. The ARC lab outage of 2026-12-07 (a Ceph OSD stopped by host memory pressure) failed attempt 1; that cause is in the IaC repository runbook `docs/microceph-host.md`, not in these tests.
- Also (Story 4.2 Build, 2026-12-11): a local `check:test-db` run of 210 tests that took 1,211 s (the one before took 981 s) failed three served tests on timing: `onboarding_runs::a_cursor_without_a_run_restarts_from_the_first_page` (a fresh session answered 401), `onboarding::a_deleted_repository_is_marked_at_the_end_of_the_run` (the connection still `pending`) and `onboarding::the_sbom_job_of_a_removed_artifact_ends_without_syft` (no removal within the window). The next run passed 210 of 210 on the same code. None of them touches re-evaluation.
## DW-99: A Maven or Go version without a measurable digest is left out with only a warning

- Status: open
- Owner: `control-plane/src/inventory/packages/{maven,go,measure}.rs` (the next change that touches them)
- Source: Story 2.7, Build (2026-12-07)
- Severity: low
- Detail: `inventory/packages/{maven,go}.rs` record a version only with a digest. A Maven version with neither `.jar.sha1` nor `.pom.sha1`, a Go version whose zip answers 404 or 410, and versions not measured within the 60 s budget per package and run (`packages/measure.rs::BUDGET`; they come in the next run) are absent with a `warn` or `info` log line, not a coverage gap. Known versions keep their recorded digest (spec Decisions), so a Maven version whose `.sha1` changes after it was recorded keeps the old digest, and its next SBOM attempt fails `not_found` ("no longer has ... with this checksum") until the artifact is removed. Settle: count the left-out versions per connection and show them with the feed's status, and re-measure a known version whose SBOM fails `not_found`.
- Progress (Story 2.7, Build review, 2026-12-07): a started measurement now finishes (bounded by the download timeout), so one slow zip no longer blocks its package; a Maven `.sha1` that holds no SHA-1 and a Go zip over the 1 GiB limit now leave out the version (`warn`), not the package. More left-out cases with no coverage gap: a Go module whose `@v/list` is empty (only pseudo-versions, for example `golang.org/x/exp`) connects `ok` with 0 versions; a Maven `war`, `ear` or `aar` version is recorded by its POM, so its bundled libraries are not in its SBOM; a Go zip URL that answers 200 with a page that is no zip records the page's digest, and its SBOM then fails on every retry; a Maven or Go connection whose URL changes keeps the old feed's recorded digests (`record::known`), so a different file under the same name and version fails its SBOM with `not_found` or a checksum mismatch until the artifact is removed.
- Progress (Story 2.11 close, 2026-12-08): owner moved from Story 2.11. Software lists only recorded artifacts, so it cannot show versions that were never recorded; the fix needs a per-connection count of left-out versions in the connection status and a re-measure in the Maven and Go connectors. No remaining Epic 2 story changes them. Low severity, so a path owner is enough.

## DW-100: A Cargo crate or Go module version is not itself in its SBOM, so its own vulnerabilities are not found

- Status: open
- Owner: `control-plane/src/inventory/sbom/` (the package SBOM), for Daniel's decision at the Epic 2 end
- Source: Story 2.7, Build review (2026-12-07)
- Severity: high
- Detail: Syft 1.57.2 lists a `.crate`'s own crate without a purl (from `Cargo.lock`) or not at all (no `Cargo.lock`: 0 packages), and a Go module zip's own module with version `UNKNOWN` (spec Design Notes). Grype then cannot match the published version itself: a feed that publishes `time 0.1.43` (CVE-2020-26235) or `golang.org/x/text v0.3.5` (CVE-2021-38561) gets no finding on that artifact. Only the dependencies are matched: `tests/feed_findings.rs` seeds `app 1.0.0` whose `Cargo.lock` pins `time 0.1.43`, and `example.com/app` that requires `x/text v0.3.5`. npm, PyPI and Maven find the package itself. Settle: add the artifact's own package (`pkg:cargo/<name>@<version>`, `pkg:golang/<module>@<version>`) to its package SBOM, or record that the feed's own versions are not matched, through Correct Course (the AC says "SBOM'd by Syft as in Story 2.6").
- Progress (Epic 2 end, 2026-12-08): Daniel chose the fix: the artifact's own package goes into its SBOM. Plan: the connector names the published package (name, version, type, purl such as `pkg:cargo/time@0.1.43` or `pkg:golang/golang.org/x/text@v0.3.5`); when Syft's output holds no package with that purl, the SBOM job adds it to the `syft-json` before it stores the SBOM, and records that Armoury added it, so the pipeline still has no ecosystem branch. Tests: `tests/feed_findings.rs` publishes the vulnerable crate and module themselves (real Syft and Grype), and the `feed_kinds.rs` cases that pin the empty SBOM change. The work starts when the 4-CPU scale-anchor run ends (the run measures the cluster, and a Rust change starts a build in the dev Pod and `check:test-db` there).
- Progress (2026-12-08, fix built; local, not pushed): change `fix(story-2.7): put a Cargo crate or Go module version into its own SBOM`. The connector names the published package (`packages/published.rs`: name, version, Syft type, purl; Cargo and Go only), and the SBOM job applies one rule before it parses and stores the SBOM (`sbom/published.rs::supply`, no ecosystem name; the `pipeline-ecosystem` guard is unchanged): an entry with the published purl stays as Syft wrote it; an entry of the same name and type with the same, no or `UNKNOWN` version is completed (version, purl, `foundBy`) and keeps its ID; else one entry is added with an ID from its purl, so the bytes are the same on each run. `foundBy` is `armoury-published-package`, and the `SBOM generated` log line has `published_package` = `added`, `completed` or `none`. Observed with Syft 1.57.2 in the job's cleared environment: a crate with `Cargo.lock` lists itself with an empty purl (completed); a crate without `Cargo.lock` lists nothing (added; the `no_lock_file` caveat stays); a Go module zip does not list the module at all (added); the `UNKNOWN` entry appears only with `go` on `PATH` (unit test only). Correction to the Detail above: Grype 0.122.1 already matched a purl-less `time 0.1.43` that Syft listed from the crate's own `Cargo.lock`; the real gaps were a crate without `Cargo.lock` and every Go module. Tests: `tests/feed_findings.rs::each_ecosystem_finds_its_known_vulnerability` publishes `time 0.1.43` and `golang.org/x/text v0.3.5` themselves and finds CVE-2020-26235 and CVE-2021-38561 on them (real Syft and Grype; no CVE swapped), and checks that the digest, key, count, index rows and the `sbom.generated` payload digest are of the stored bytes; 8 unit tests of the rule and 2 of the naming; the `feed_kinds.rs` Cargo and Go cases now pin the new purls (the old values pinned the defect). `check:rust` exit 0; `check:test-rust` 217 passed; `check:test-db` 132 passed (worker run). Limits: an SBOM stored before the fix changes only when the SBOM is generated again (Check again); a completed `UNKNOWN` entry keeps Syft's CPE without a version. Stays open until a green `ci-gate` holds the change.

## DW-101: Parallel ARC jobs can run a half-copied shared mise binary

- Status: resolved
- Owner: Story 2.7
- Source: Story 2.7, close stage (2026-12-07)
- Severity: medium
- Detail: CI run 47826114114 (`5a3cae0818f8`), job `codeql`, failed in `jdx/mise-action`: the shared `/cache/armoury/mise/bin/mise` failed the action's hash check ("expected 32b6abe8…, got 144e9d71…"), the action reinstalled it with a copy from `_temp` to the shared cache (another filesystem), and the job then ran a half-written file ("ELF: not found", exit 2). Every ARC job of a push (ci: `cluster`, `e2e`, `codeql`; build: `build`) sets up mise from the same path at the same time, so one bad binary makes them all copy at once. Fix in change `oppspwsu` (review fixes in `xrqurlmr`): `mise-tasks/ci/mise-binary` runs before the action in every ARC job and keeps a binary with the pinned sha256, or puts a verified download in place by a rename in the same folder; the action then skips its copy. `mise-binary.test.mjs` fails when a workflow pins another mise version than the script, or an ARC job lacks the step. Resolve when `ci-gate` is green.
- Resolution (Story 2.7 close, 2026-12-07): `ci:mise-binary` (change `oppspwsu`, review fixes `xrqurlmr`). In CI run 47845062946 and build run 47845062802 on `7a97b0830819`, the `mise-binary` step and `jdx/mise-action` passed in every ARC job.

## DW-102: The first page load of an e2e test sometimes does not render within 5 s on the dev deployment

- Status: open
- Owner: `web/e2e/sign-in.spec.ts` (the next change to the e2e specs or the app start)
- Source: Story 2.7, close stage (2026-12-07)
- Severity: low
- Detail: `mise run e2e` against the `mise run dev` deployment failed `sign-in.spec.ts:28` ("the bootstrap admin signs in and signs out") in two of five full runs on 2026-12-07 (a third run failed only on the sign-in address limit, after repeated runs): `page.goto('/')` stayed at `/` and did not reach `/sign-in` within the 5 s `toHaveURL` timeout. It failed on `604eb31c` (with `smoke`, `shell` and `a11y`, right after the Pod started; `/api/v1/me` then took 3 s) and on the close-fix patch, and passed alone 3 of 3 times on that patch. `GET /api/v1/me` answers 401 in 0.2 to 0.5 s, so the delay is in the first app load through the Okteto port-forward, not in the API. CI `e2e` (in-cluster URL) has not shown it. Settle: find what the blank page waits for (a trace of a failing run), then fix the app start or give the first navigation an explicit, measured bound.
- Progress (Story 4.11 close stage, 2026-12-16): `home.spec.ts:86` failed in its `beforeAll` (`signInAdmin` passed the 30 s hook timeout) in one full run while `mise run check:codeql` used the workstation; the next full run on the same patch passed 55/55. Same symptom: a slow first load through the port-forward under local load.
- Progress (Story 4.12 close stage, 2026-12-17): two of three full runs failed at a 5 s render bound (`shell.spec.ts:59` after a reload, `theme.spec.ts:62` sign-in, `software.spec.ts:176`) with an idle Pod; a trace showed each `_app` asset at 0.2 s to 3 s through the port-forward, then 3.4 s with no request before the first API call. Run 3 passed 55/55. CI run 49967470464 failed `a11y.spec.ts:101` the same way (one `[aria-busy="true"]` after 5 s, as in DW-117); change `nmxqlnzv` makes the sweep name the theme, route and width, so the next CI occurrence names the slow route.
- Progress (Story 4.12 close, 2026-12-17): CI run 49975860825 on `b3d1cb47` passed `e2e` 58/58 (`a11y.spec.ts:101` in 1.9 min) and `e2e-airgap` 2/2, so the named-route message has not fired yet. Owner unchanged: the settle (a trace of a failing run, then a fix or a measured bound) is still open.
- Progress (Story 4.6 Build, 2026-12-17): three local `mise run e2e` runs failed 9, 8 and 8 of 55 specs (28 passed, the rest did not run), each at a 5 s render bound or a 30 s sign-in hook: `smoke`, `sign-in:28`, `shell:59`, `theme:62`, `software:176`, `home:86`, `palette`, `a11y`. Through the port-forward each request took 0.3 to 0.8 s (`/readyz` 0.83 s, a static chunk 0.28 s), and a headless load of `/` rendered the sign-in page after 16.1 s, with no page error. The network of the host was unstable the same day (DNS failures of `api.anthropic.com`, a BuildKit port-forward failure). The story changes neither the sign-in page nor the app start.
- Progress (Story 4.6 close, 2026-12-17): three full `mise run e2e` runs on `2622759f`'s product code failed 5, 8 and 7 of 55 specs at the same bounds (`smoke`, `sign-in:28`, `shell:59`, `theme:62`, `software:176` and `:240`, `home:86`, `palette:403`, `a11y:89`); 44, 29 and 33 passed. The served files equalled the workstation's by SHA-256 and `armoury` did not restart. A 56 KB chunk took 1.2 to 1.8 s through the Okteto forward and through a direct `kubectl port-forward` alike (33 to 83 KB/s), but 2 to 5 ms with `curl` inside the Pod, so the slow part is the tunnel from this host to the cluster. A headless load of `/` with no page error rendered the sign-in page. The push went ahead on that evidence; CI `e2e` (in-cluster URL) is the binding result.
- Progress (Story 4.10 close stage, 2026-12-20): `home.spec.ts:96` ("with everything checked, Home asks one time and then waits") failed at its 5 s `[data-summary]` bound in one full `mise run e2e` run while `mise run check:codeql` used the workstation (55 passed, 2 did not run); the dev log showed `get_posture` statements at 1.2 to 1.4 s in that run. The next full run on the same patch, after CodeQL ended, passed 58/58. Same symptom as before; owner unchanged.
- Progress (Story 4.14 close, 2026-12-23): two of four full runs failed one spec each at a 5 s render bound: `a11y.spec.ts:101` (`dark / at 900px`) beside a `mise run check` and a Grype DB import in the Pod, and `theme.spec.ts:62` (the `admin` button after sign-in) with nothing else running. Each passed in the other runs; the first and the last run passed 58/58. After the second failure `healthz` took 0.19 s (median) and a 96 KB chunk 0.28 to 0.56 s through the forward.
- Progress (Story 4.15 close, 2026-12-23): one of two full runs failed `shell.spec.ts:59` at the 5 s bound of the Access panel (page snapshot: heading shown, content still loading). A Grype DB import ran in the Pod until 18:03Z of that 12 min run; the failure came later. `auth/config` then took 0.2 to 0.3 s through the forward. The next full run on the same patch passed 58/58. Same symptom; owner unchanged.
- Progress (Story 5.1 Build, 2026-12-24): five runs on one patch failed at the 5 s render bounds or the 30 s sign-in hook (`a11y`, `palette`, `shell`). The link of the workstation to the lab was slow: `kubectl get pods` took 6 to 18 s, and a 96 KB chunk 0.6 to 184 s through the forward. `mise run ci:e2e` on the same patch, with the browser inside the cluster, passed 61, 1 and 3 specs. So that task gives a true result when the link is slow. Owner unchanged.
- Progress (Story 5.1 close, 2026-12-24): three full runs from the workstation were red (2, 8 and 8 failed). The tunnel stopped fully at times: the server log has no request from 01:37:54Z to 01:48:15Z in run 2, and in run 3 a probe got no answer from 02:01Z to 02:05Z while `kubectl` got `ETIMEDOUT`. Tailscale used a relay (DERP), not a direct connection. The credential read with `kubectl` alone took 6 to 11 s of the 30 s hook. The same specs with the browser inside the cluster, against the same dev deployment, passed 58 of 58 in 6.2 min (`okteto test` with a temporary manifest and `ARMOURY_E2E_BASE_URL`). A repository task for that run would make the close stage independent of the link. Owner unchanged.
- Progress (Story 5.2 Build, 2026-12-24): while the workstation had no stable network, `issues.spec.ts` stopped in the sign-in hook. With a stable link, the full `mise run e2e` passed 68 of 68 in 16.3 min.
- Progress (Story 5.2 close, 2026-12-24): two full runs from the workstation were red (3 and 5 failed). One failure was a real race in `issues.spec.ts` (a late preferences answer of the page before counted as the new page's); it is fixed. The others were three 30 s sign-in hooks, two 5 s render bounds and two test limits (90 and 120 s), while one `kubectl` call took 6 to 14 s over the relay. `palette.spec.ts::visit` waits in the same way as the fixed helper, so it can have the same race. The same 68 specs with the browser inside the cluster, against the same dev deployment, passed 68 of 68 (10.0 min). Owner unchanged.
- Progress (Story 5.3 close, 2026-12-24): one full run from the workstation was red: 38 passed, 2 failed (the 30 s sign-in hooks of `issues.spec.ts` and `palette.spec.ts`), 28 did not run. One `kubectl` call took 8 to 10 s, and the hook reads the credential with `kubectl`. The same 68 specs with the browser inside the cluster, against the same dev deployment, passed 68 of 68 (7.5 min). This is the third close in a row with that detour. Owner unchanged.
- Progress (Story 5.4 Build, 2026-12-24): one full run from the workstation was red: 48 passed, 7 failed (5 s render bounds and 30 s sign-in hooks), 21 did not run. The same specs with the browser inside the cluster, against the same dev deployment, passed 76 of 80; one new test of `review.spec.ts` was wrong and stopped three after it. After the fix the 12 tests of that file passed there. Owner unchanged.
- Progress (Story 5.4 close, 2026-12-24): one full run from the workstation was red: 55 passed, 9 failed, 16 did not run. Eight failures were 5 s limits and one was a 30 s sign-in hook; a 96 KB chunk took 1.3 to 2.5 s and one `kubectl` call 7 to 10 s. The same 80 specs with the browser inside the cluster, against the same dev deployment, passed 80 of 80 (8.2 min). This is the fourth close in a row with that detour. Owner unchanged.

## DW-103: Home shows no row for OCI artifacts that Armoury cannot check

- Status: resolved
- Owner: Story 2.9 (Home summary, coverage)
- Source: Story 2.8, Build (2026-12-07)
- Severity: medium
- Detail: Story 2.8 records an OCI artifact type that Syft cannot catalogue (Helm charts, cosign signatures and attestations, referrers indexes) as `inventory.sboms` status `unsupported`, with a reason that names the media type; it is a data state only (as `no_database` in 2.4). Home must show it as a coverage gap, never as clean or skipped: "N pieces of software of a type we can't check yet", with the media type small as the technical term (copy to confirm with UX, epics AC 3 of Story 2.8). Whether signatures and attestations show apart from other types is for 2.9 and UX.
- Detail (Story 2.8 Build review, 2026-12-07): Settings → Connections shows `images_found` (`inventory/store/row.rs`, every present artifact) as "N images" (`web/src/lib/messages/connections.ts`), so podinfo's 71 signatures and referrers indexes count as images there; count or label them apart. A referrers index takes its first entry's type (podinfo: `application/vnd.oci.empty.v1+json`), and `classify` ignores the manifest's `subject`; 2.9 may want the subject or the entries' types to group signatures and attestations.
- Resolution: Story 2.9 (2026-12-07): the `unsupported` state is a Home and Software gap row ("N are of a type we can’t check yet", up to 3 media types small in `text-3`), and Settings → Connections reads "Software found" (N pieces of software). Signatures and attestations are not grouped apart, and the referrers-index `subject` is not read: a later story can, when UX asks for it.

## DW-104: `unsupported` SBOM jobs wait in the Syft queue and count in the backlog

- Status: open
- Owner: `control-plane/src/inventory/sbom/` (the next change that touches it)
- Source: Story 2.8, Build review (2026-12-07)
- Severity: low
- Detail: an OCI artifact that Syft cannot catalogue gets an ordinary `inventory.sbom` job, which writes `unsupported` in milliseconds. Until it reaches the front of the Syft-bounded `sbom` queue the artifact looks like any pending image, and `scan.backlog()` counts it as SBOM work and as a coming scan; its instant completion then raises the rate behind both estimates. On podinfo that is 71 of 147 jobs. Settle: write `unsupported` at enumeration in the same transaction (no job), or leave such jobs out of `scan.backlog()`.
- Detail (Story 2.9, 2026-12-07): posture counts artifact states, not jobs, so an `unsupported` artifact waiting for its instant job counts as `waiting` until the job runs; only `checking.estimate_seconds` (from `scan.backlog()`) carries the rate effect.
- Progress (Story 2.13 Build, 2026-12-08): not exercised: the scale-anchor fleet has only images, so no `unsupported` jobs ran.
- Progress (Story 2.13 close, 2026-12-08): owner moved from Story 2.13 to the SBOM job code. A load test with an images-only fleet cannot show the effect; the fix (`unsupported` at enumeration, or out of `scan.backlog()`) is a code change. Low severity, so a path owner is enough.

## DW-105: Story 2.8 rules without a test

- Status: open
- Owner: `control-plane/tests/oci_artifacts.rs` (the next change that touches it)
- Source: Story 2.8, Build review (2026-12-07)
- Severity: low
- Detail: no test pins (1) a returned `oci_artifact` digest whose manifest is now unreadable keeps its type and media type (the `CASE` and `coalesce` in `enumerate/record/artifact.rs`; `Served::answer` serves an added manifest for ever, so the stub needs a corrupt-body mode); (2) `store::unsupported` never overwrites a `done` SBOM; (3) the CHECKs `artifacts_oci_artifact_check` and `artifacts_package_media_type_check` of migration 16.

## DW-106: An empty index or an unreadable manifest still goes to Syft as an image

- Status: open
- Owner: `control-plane/src/inventory/registry/media.rs` (the next change that touches it)
- Source: Story 2.8, Build review (2026-12-07), moved from DW-87 at the Story 2.8 close
- Severity: low
- Detail: two manifest shapes stay `image` and fail their SBOM with backoff, as DW-87 described: an index with `"manifests": []` and no `artifactType` (classified by the index type, the spec's index rule; triage row 16), and a manifest that cannot be read (digest mismatch or no manifest body: `image` with no media type, read again in every run, DW-84). Neither shape was seen on the dev registries (podinfo, the podinfo charts). Settle: classify an empty index as `oci_artifact`, and give a manifest that stays unreadable a bounded retry or a gap state.

## DW-107: Empty Home has no copy-paste one-liner to connect a registry

- Status: open
- Owner: retro AI-5 (the Correct Course with DW-67: the registry one-liner of Epic 2 AC 5 and Story 3.2 AC 6); was Story 3.2
- Source: Story 2.9, spec Decisions (2026-12-07)
- Severity: medium
- Detail: Epic 2 AC 5 asks for "Connect a registry" with a copy-paste one-liner in a code block with Copy. No non-browser way to connect a registry exists yet (the API needs a browser session; no CLI, Helm-declared connections or CI tokens), so empty Home keeps only the admin's lime "Connect a registry" link to Settings → Connections. Add the code block, with Copy, with Story 3.2's agent one-liner, or when a non-browser connection path exists.
- Progress (Story 3.2 plan, 2026-12-09, unattended): Story 3.2 adds the agent action with its one-liner in a code block on the empty Home. No non-browser registry connection exists yet, so "Connect a registry" stays a link; the registry one-liner goes to Correct Course with DW-67 (the AC 6 wording of Story 3.2). The close stage of Story 3.2 moves the owner.
- Progress (Story 3.2 Build, 2026-12-09): the empty Home shows "Connect a registry" (the lime link) and "Install a cluster agent" (names a cluster in place, then its one-liner in a code block with Copy). The registry one-liner stays open for Correct Course with DW-67; the close stage moves the owner.
- Owner change (Story 3.2 close, 2026-12-09): the agent half is delivered (the empty Home shows the agent one-liner in a code block with Copy; `home.spec.ts` passed in CI run 48404356771). The registry half needs a non-browser registry connection or a reworded AC, so it moves to retro AI-5, the Correct Course that holds DW-67. Severity stays medium.

## DW-108: An unreachable registry's gap row says its checked software is "Not checked yet"

- Status: resolved
- Owner: Story 2.11 (Software list: the registry error band and "As of" rows, UX-DR29)
- Source: Story 2.9, Build review (2026-12-07), triage row 4
- Severity: medium
- Detail: the `unreachable` gap counts every present artifact of a failing connection, checked ones included (`control-plane/src/posture/store.rs` `failing()`), and the frozen Story 2.9 rule gives every gap row the heading "Not checked yet N" and the ending "Their issues are unknown, not absent." So Home can say "All N checked" beside "Not checked yet N" for the same software, and the unreachable count overlaps the state gaps (in the served test, B's waiting artifacts are in `waiting` and in `unreachable`). The row should say the software is as of the last check, and only what changed since is unknown. Settle the heading and sentence with UX (the gap copy awaits UX confirmation, Story 2.9 Decisions), then document the overlap in `PostureGap.count`.
- Resolution (Story 2.11 Build, 2026-12-08): the `unreachable` gap row reads "Can’t be updated right now N" and ends "They show what we knew when we last reached <host>." (EXPERIENCE State Patterns, decided 2026-12-08); `GapRow` takes the heading. The overlap of `PostureGap.count` with the state gaps is unchanged: the row now says the software is as of its last check, not unknown.

## DW-109: The issue reads compute every finding group on each request

- Status: open
- Owner: Daniel (blocking finding: the Story 2.13 read bound, p95 ≤ 500 ms, is missed on a fully evaluated fleet; decide the fix through Correct Course, with DW-181)
- Source: Story 2.10, Build (2026-12-07)
- Severity: high
- Detail: `GET /api/v1/findings` groups every in-scope finding twice per request, once for the counts and once for the page (`control-plane/src/posture/issues/store.rs`), and `GET /api/v1/posture` rebuilds the 30-day trend from history (`posture/trend.rs`, DW-73). Home calls both, and polls both every 10 s while software waits. The `(app)` layout's badge query (`web/src/routes/(app)/+layout.svelte`) runs the same full findings read on every `(app)` page load and window focus, on any surface. The first version joined the representative and first place over every group and took more than 30 s on the `mise run dev` data (38,005 findings, 12,543 issues). The Build moved those lookups to the page rows only, and grouped by place before issue so that hash aggregation is used. On the dev database, which is slow, the findings call now takes about 1.5 s and the posture call about 1 s. If Story 2.13 misses the p95, the upgrades are: a materialised issue read model kept by the scan job, one query for the counts and the page, a daily snapshot of open issues for the trend, and `jit = off` for these reads.
- Progress (Story 2.11 Build, 2026-12-08): `GET /api/v1/artifacts` computes each row's state and version over every artifact in scope per page (`ponytail:` in `inventory/software/store.rs`); on the `mise run dev` data (472 in scope) a 100-row page took about 0.6 s end to end. `GET /api/v1/findings?artifact_id=` groups the fleet as before and filters the groups. The step lookup of each list page (`store::jobs`, on every list poll while software is checked) and the Check again lookup (`check.rs`) filter `river.river_job` by `args->>'artifact_id'`, which no index serves. Story 2.13 measures all three.
- Progress (Story 2.13 Build, 2026-12-08): the full run (`perf/scale-anchor/record.md` row 2026-12-08T11:10Z) read p95 posture 280 ms, findings 242 ms, artifacts 172 ms over 2,067 reads with 0 errors, but it stopped at 1.2 h with only 93 artifacts checked (DW-111). So the p95 at a fully evaluated fleet (about 3,000 artifacts of findings) is still not measured, and this entry stays open.
- Progress (Story 2.13 close, 2026-12-08): owner moved from Story 2.13 to Story 4.8. Story 4.8 reuses the scale-anchor fixtures and first needs a fully evaluated fleet (after the DW-111 fix), so it can measure the three p95s on full data.
- Progress (Story 4.8 Build, 2026-12-19): measured on fully evaluated scale-anchor fleets (3,030 images) while re-evaluation rescans ran, with KEV, EPSS, CVE List and OSV loaded: read p95 posture 2.9 s, findings 7.2 s, artifacts 177 ms (`perf/reeval/record.md` row 2026-12-19T06:22Z (online)); posture 1.7 s, findings 5.3 s, artifacts 191 ms (row 2026-12-19T06:54Z (bundle)). Postgres logged hundreds of slow statements (the KEV/EPSS snapshot join and the findings grouping, 1.2 to 3.2 s each). Both reads miss the Story 2.13 bound of 500 ms by far; the upgrade paths in the Detail stand.
- Moved (Story 4.8 close, 2026-12-19): the measurement this story owned is done, and it misses the Story 2.13 bound (posture 2.9 s, findings 7.2 s at p95). A miss of a measured bound is a blocking finding, so the severity goes from medium to high and the entry moves to Daniel with DW-181. The fix (a read model, one query for counts and page, a trend snapshot) is outside the Story 4.8 ACs.
- Progress (Story 5.1 Build, 2026-12-23): the list now joins EPSS for the order. SQL time on the `mise run dev` database (39,442 findings, 12,952 issues; median of 12 interleaved runs): counts 187 ms before and 215 ms after, first page 251 ms and 294 ms, so about 16 % more for each call. Not measured at the scale anchor. `GET /api/v1/findings/{id}` ranks the fleet too (0.5 to 1.2 s under load), and Home calls it one time for each issue that a person selects, with no poll. The entry stays open.
- Progress (Story 5.2 Build, 2026-12-24): the list takes filters and gives the counts beside them in the same two reads. On the `mise run dev` deployment (12,952 issues, end to end) the default list took 1.0 to 1.6 s (1.3 to 1.5 s before) with one 4.0 s outlier, a filtered one 0.6 to 1.1 s. Issues now also calls it for each filter change and page, and the web app drops a superseded read, but Postgres still finishes that statement (review finding B3). Not measured at the scale anchor. The entry stays open.
- Progress (Story 5.3 Build, 2026-12-24): both reads now join the decisions (`triage::decided`), which reads `scan.findings` one more time per ranking. On the dev deployment (39,442 findings, 12,952 issues) the default list took 1.04 s before and 1.65 to 1.77 s after (medians of 8 reads), with 2 decisions. In `psql` one ranking takes about 0.1 s more with 2 decisions, and about 1.1 s in total with 10,000 decisions in a temporary table. So the cost grows with the number of decisions, and the read model or materialised view of this entry must hold the status too.
- Progress (Story 5.3 Build review, 2026-12-24, findings B1 and B2): the status join alone, best of 5 on the dev database at 2, 100, 1,000 and 11,000 decisions: the shipped form 84, 46, 197 and 945 ms; a lateral join from the decisions 22, 82, 1,151 and 9,581 ms; an equality join on the unnested aliases 113, 89, 104 and 714 ms. No form is better at each size, so the shipped one stays. A `POST` of a decision hashes the key of every finding to find its issue: 187 ms at 39,442 findings.
- Progress (Story 5.4 Build, 2026-12-24): each saved decision reads the list and the Needs attention entry again. On the `mise run dev` data (12,952 issues) that took 2.2 s and 1.8 s, and the next issue's detail 1.0 s; the POST took 0.18 s. The panel does not wait for them.

## DW-110: Below 1024 px Home never shows its detail column without a selected issue

- Status: resolved
- Owner: Story 2.11 (with UX: the stacked layout of Home)
- Source: Story 2.10, Build review (2026-12-07), triage row 21
- Severity: medium
- Detail: `web/src/lib/design/Surface.svelte` hides the detail column below `lg` unless an item is open (`list && (!open || listShown) && 'max-lg:hidden'`). Home opens its detail only with `?issue=`, so on a narrow screen All clear (the scope sentence, stats and "See open issues") and the Story 2.9 "Across all software" band (Checked gauge, claim, gap rows, the Open issues trend) never show; the freshness strip is hidden too. The list column keeps the summary line ("Nothing needs you today.") and the Open issues summary. Settle with UX: show the fleet readings under the list when stacked, or give Home a way to open them.
- Resolution (Story 2.11 Build, 2026-12-08): `Surface` takes `stacked`; Home sets it, so below 1024 px with no issue open the detail column (All clear, Across all software, the freshness strip) shows under the list (`max-lg:flex-col` on the `(app)` main). The Home and Software `dl` grids stack below `sm`, so 320 px has no horizontal scroll.

## DW-111: Initial evaluation misses the 18-hour gate at the scale anchor (Grype costs about 67 s per scan)

- Status: open
- Owner: Daniel (blocking finding: decide through Correct Course before `main` moves at the Epic 2 end; R11)
- Source: Story 2.13, Build (2026-12-08)
- Severity: high
- Detail: `mise run perf:scale-anchor` on default chart values (300 × 10 + 30 bases, 3,030 images) measured 88 checked per hour from 10 min to 1.2 h after connect, so the projected completion is 34.6 h against the 18-hour gate (NFR1, NFR3; `perf/scale-anchor/record.md` row 2026-12-08T11:10Z). The run stopped at the window end (D2), so the ±25 % estimate gate and the p95 at a fully evaluated fleet were not measured. Tool costs: Syft run 6.1 s p50 (745 runs), Grype run 79.0 s p50 / 127.3 s p95 (95 runs), of which the fixed per-run cost (spawn plus DB open, measured on ≤ 5-package SBOMs) is 67.2 s. The control plane sat at its 2-CPU limit. R11 evaluation: the SBOM stage manages 644/h and the scan stage 87/h; a long-lived Go matcher sidecar that keeps the DB open saves about 67 s per scan and would lift the scan stage to about 461/h, so the fleet would take about 6.6 h. A local Grype run of the same DB on a small SBOM takes about 4 s, so the cost is the DB load under the CPU limit, not matching. Options: the R11 sidecar (ARCH28), more scan workers with a higher CPU limit, or a Grype mode that keeps the DB loaded. Settle: choose the fix, then run `mise run perf:scale-anchor` again to completion so the estimate and the full-data p95 are also measured.
- Progress (Epic 2 end, 2026-12-08): Daniel chose the first fix to try: a higher CPU limit. Trial change `nrsqyqyl` (local, not pushed) sets the control-plane default to 4 CPUs. The SBOM worker default follows the CPU limit (4 Syft runs), so the trial also sets the memory limit to 5Gi by the chart's rule of about 1 GiB per Syft run; the scan workers stay 2 (`scan::WORKERS`). `mise run perf:scale-anchor` started at 13:52Z on `cbd40689e8f2`; its row goes to `perf/scale-anchor/record.md`. If the run misses the gate, a new change reverts the trial values.
- Progress (2026-12-08, first 4-CPU run, stopped by the agent at 16:10Z after 2 h 10 min; no record row, because an interrupted run adds none): the throughput gate passes. Window 602 to 4,204 s: 478.8 checked per hour, projected completion 6.36 h (gate 18 h); 1,083 of 3,030 checked at 7,748 s. The first reading with 10 % checked estimated 18,893 s. Grype run p50 was 10.0 s in the first 8 minutes and 14.7 s (p95 26.7 s, 146 runs) in the last 20 minutes; Syft run p50 10.1 s (253 runs). The control plane used about 2.9 CPUs with 4 SBOM workers and 2 scan workers; 0 restarts. So the 4-CPU limit (with 5Gi) stays as the chart default. New finding: the bundled Postgres restarted 5 times (15:37Z to 16:01Z and before). Kubernetes stopped it after its liveness probe (`pg_isready`, 1 s default timeout, 3 failures) timed out; Postgres was healthy (298 Mi of 1 Gi, `nr_throttled` 0). Its cgroup waited for CPU 44 % of the time (`cpu.pressure` some avg10 43.77): every Pod of the run was on one node, and the lab sets CPU requests from past use (control plane 1242m, Postgres 72m; the chart asks for 100m each), so Postgres had about 5 % of the share. The restarts gave 36 driver lines with reads that answered 500 (posture 2, findings 2 at the last reading), which is a read-error miss. Fix, approved by Daniel: `timeoutSeconds: 5` on both Postgres probes (change `fix(chart): give the bundled Postgres probes a 5 s timeout`, with a chart render test). Not changed: the Postgres CPU request; the lab overrides chart requests, so this run cannot show its effect, but a larger request is the right default to look at if the p95 gate misses. Second run started at 16:11Z from the working copy above `5074d28130d8` (the Story 3.1 plan change; that revision is in the row, and the build also holds the probe change), to completion: it measures the estimate gate and the read p95 on a full fleet.
- Progress (2026-12-08, second 4-CPU run, stopped by the agent at 16:33Z in its deploy step; no record row): the control-plane Pod was never scheduled (`0/7 nodes are available: ... 3 Insufficient cpu`). The lab sets each Pod's CPU request from past use. After the first run it gave the control plane a request of 2999m (1242m in the first run; the chart asks for 100m), and no worker node had 3 free CPUs. So the lab cannot run the 4-CPU default today, and nothing was measured with the 5 s probe timeout. Blocked on Daniel (the lab is his): free about 3 CPUs on one worker node, or keep the resource manager away from the `armoury-perf-*` namespaces. Then run `mise run perf:scale-anchor` again. The 4-CPU default and the 5 s probe timeout stay as local changes.
- Progress (2026-12-08, cause found and third run started): the lab's request changes come from the Okteto Resource Manager in Automatic mode. It replaces the CPU request of each new Pod with the average use that it recorded for that container (the dev control plane asks for 1 CPU in its manifest and its Pod had 136m). That gave Postgres 72m and the control plane 1242m in the first run, and 2999m for the control plane in the second run, which no node could schedule. Daniel set the Resource Manager to Manual at about 18:25Z; the next test database Pod then had its manifest request of 1 CPU. Third run started at 18:28Z from the working copy above `198e1a72a9b8` (that revision is in the row; the build also holds change `build: keep a build small on disk`, which changes the test targets and the dev profile only, not the release image). It runs to completion with the 4-CPU limit, 5Gi and the 5 s probe timeout. During the first minutes a `check:test-db` run used a test database Pod on `prod-microcloud-k8s-worker-3` (the dev namespace).
- Progress (2026-12-08, 21:42Z): Daniel reloaded the agent session to arm the BMAD hand-off. A reload ends every background task, so the local `perf:scale-anchor` task stopped and its cleanup did not run. The run itself continues in the cluster: namespace `armoury-perf-20261208182743-96286-14321` (created by that task), driver Pod `scale-driver`, control plane without a restart, 1,122 of 3,030 checked at 10,225 s, 0 read errors, no Postgres restart (the third run: Resource Manager Manual, 4 CPUs, 5Gi, 5 s probe timeout). Throughput window: 514.7 per hour, projected 5.93 h; estimate at 10 %: 17,915 s. To finish (one time, after the driver Pod is `Succeeded`, about 03:30Z on 2026-12-09): read `RESULT` from `kubectl logs pod/scale-driver`, the full log of `deployment/armoury-control-plane` and the restart counts of the control-plane Pods; build the row with `perf/scale-anchor/measure.mjs` exactly as the last step of `mise-tasks/perf/scale-anchor` does (`toolCosts`, `verdict`, `rowCells`, `row`, `r11Line`), with revision `198e1a72a9b8`; append it to `perf/scale-anchor/record.md` and say in the row's Other cell that the agent recorded it by hand; then delete the namespace with `OKTETO_CONTEXT="$ARMOURY_OKTETO_CONTEXT" okteto namespace delete armoury-perf-20261208182743-96286-14321`. Then set the Okteto Resource Manager back to Automatic if Daniel wants it.
- Progress (Story 4.8 Build, 2026-12-19): with the 4-CPU default, the initial evaluation of the 3,030-image fleet finished in 5.5 h (`perf/reeval/record.md` row 2026-12-19T06:22Z (online)) and 4.3 h (row 2026-12-19T06:54Z (bundle)), so the 18-hour gate holds by these runs (not a `perf:scale-anchor` row; that task measures the estimate and read gates too).

## DW-112: Three Epic 2 Playwright spec files do not run in `ci:e2e`

- Status: open
- Owner: Daniel (decision at the Epic 2 end), then `okteto.yaml` (the `test.e2e` spec list)
- Source: Epic 2 trace (2026-12-08), finding X1; Story 2.2, Story 2.9, Story 2.10 and Story 2.11 e2e specs
- Severity: medium
- Detail: `okteto.yaml:85` lists the spec files of `ci:e2e` by name. `web/e2e/connections.spec.ts` (Story 2.2), `web/e2e/home.spec.ts` (Stories 2.9 and 2.10) and `web/e2e/software.spec.ts` (Story 2.11) are not in the list, so the CI `e2e` job and `ci-gate` never ran them: the `e2e` job log of run 48049777039 shows 11 spec files and none of these three. They run only in `mise run e2e` on the dev deployment (53 of 53 passed on 2026-12-08). Nine tests of the Epic 2 trace matrix are affected, and the inline error of a Check again that cannot start (Story 2.11 AC 5) has no other test. Fix: add the three files to the first `playwright test` command of `test.e2e`; consider a task test that compares the list with `web/e2e/*.spec.ts` minus the destructive and perf specs, so that a new spec file cannot be left out again.
- Progress (2026-12-08): Daniel approved the fix. Change `ci(e2e): run the Home, Software and Connections specs in ci:e2e`: the three files are in the first `playwright test` command of `test.e2e` in `okteto.yaml`, and the new `mise-tasks/ci/e2e.test.mjs` fails when a spec file of `web/e2e` is in no command or in two (it failed with `software.spec.ts` removed). `check:test-tasks` 83/83. Still open: the proof is the `e2e` job of the next `develop` push; it must show the three files. Risk to watch there: the first command now makes about 14 sign-ins from one address, and the address limit is 20 in 15 minutes.

## DW-113: Epic 2 trace: acceptance-criterion clauses without a test

- Status: open
- Owner: Story 7.4 (the licence branch of G14) and Daniel (run the Epic 2 trace again, or waive it); was Daniel and Stories 4.3, 5.3 and 7.4
- Source: Epic 2 trace (2026-12-08), `_bmad-output/test-artifacts/traceability/epic-2-trace.md` "Gaps"; Story 2.1, Story 2.2, Story 2.3, Story 2.4, Story 2.6, Story 2.10 and Story 2.11
- Severity: medium
- Detail: The trace gate is FAIL: 16 of 23 P0 criteria and 20 of 28 P1 criteria have FULL coverage. The clauses without a test that no other entry holds:
  - G1 (Story 2.1 AC 6, P0): no test searches the ledger and the history for an `aws` or `google` secret, or for the password of a PyPI, Maven, Cargo or Go feed (`tests/evidence_coverage.rs::no_credential_reaches_ledger_or_history` uses a `basic` registry; `tests/feed_kinds.rs` checks the log only). The ECR and Google stubs are needed in the blackbox (see DW-81).
  - G2 (Story 2.2 AC 1, P0): no test pins AES-256-GCM or shows one data key for each credential (`keyring/tests.rs`).
  - G5 (Story 2.3 AC 1, P0) and G8 (Story 2.4 AC 9, P2): no contract guard proves that no operation takes an SBOM or a scan setting (`mise-tasks/check/api.test.mjs`); the spec review results are stale.
  - G6 (Story 2.3 AC 3, P0): no test drives a Syft timeout through the job to `sbom_failed` (`SYFT_TIMEOUT` in `inventory/sbom/mod.rs` has no test seam). The last-attempt `Snooze` stays in DW-82.
  - G9 (Story 2.6 AC 1, P0): no served test saves a PyPI feed with credentials; no component or e2e test renders the feed form (`ConnectionForm.svelte`).
  - G10 (Story 2.6 AC 4, P2): no guard fails on an ecosystem branch in `enumerate/`, `sbom/` or `scan/`.
  - G7 (Story 2.4 AC 3, P1): Story 5.3 adds the test that a decision and its history stay attached when the key ID changes.
  - G14 (Story 2.10 AC 3, P1): the exploited, licence and reviewed branches of the Needs-attention rule are constants in `posture/issues/store.rs`; Stories 4.3, 5.3 and 7.4 add their tests, and a fixture can render the "Actively exploited" pill and the licence row of `NeedsAttention.svelte` today.
  - G15 and G16 (Story 2.11 AC 1 and 2, P1): no Software test renders the types `package`, `oci_artifact` or `filesystem`, "Last checked", the mono fingerprint, or the Issues, Packages and Audit trail tabs with rows.
  Seven AC-to-test tables (Stories 2.1, 2.2, 2.3, 2.4, 2.6, 2.9, 2.12) have errors; `epic-2-trace.json` lists each one.
- Progress (2026-12-08): Daniel chose the test change. Change `test(epic-2): close acceptance-criterion clauses without a test`, first part (no Rust, because a scale-anchor run was in progress): G5 and G8 `mise-tasks/check/api.test.mjs::no write operation takes an SBOM, an upload or a scan setting` (fails for a body field, a nested field, a parameter and another content type); G10 new `mise-tasks/check/pipeline-ecosystem.test.mjs` (enumeration, the SBOM job and the scan job name no ecosystem or connector variant); G9 form `settings/connections/connection-form.test.ts` (5 tests; the public default URL of a feed is set in an `onchange` handler that a server render cannot run, so it stays with the `defaultUrl` unit tests); G14 `needs-attention.test.ts` (the Actively exploited pill, the licence row, no pill without it); G15 and G16 `software/software-detail.test.ts` (type and source words for `package`, `oci_artifact` and `filesystem`; Last checked; the mono fingerprint; no freshness strip; the Issues, Packages and Audit trail tabs with rows). Each test was seen to fail on a broken product line. `mise run check:web` exit 0 (Vitest 530/530 in 40 files); `check:test-tasks` passes. Still open, all Rust: G1 (each auth type and feed kind in `evidence_coverage.rs`), G2 (cipher and data key in `keyring/tests.rs`), G6 (a Syft timeout through the job), G9 (a served PyPI feed with credentials); G7 and G14's data branches stay with Stories 5.3, 4.3 and 7.4.
- Progress (2026-12-08, Rust part; local, not pushed): change `test(epic-2): close the Rust test gaps of the trace`. G2: `keyring/tests.rs::{the_cipher_is_aes_256_gcm_with_the_record_id_as_aad, each_credential_has_its_own_256_bit_data_key}` (the test opens the sealed value with `AES_256_GCM` itself; fails with another cipher, an empty AAD or a fixed data key). G1: new `tests/evidence_credentials.rs`: `no_feed_password_reaches_ledger_or_history` (npm, PyPI, Maven, Cargo, Go; create, edit to a rotated password, delete; planted-secret control), `no_aws_secret_or_ecr_token_reaches_ledger_or_history` and `no_google_key_or_access_token_reaches_ledger_or_history` (each connection is saved in provider mode against the new stub `tests/blackbox/provider_stub.rs`; the search includes the exchanged ECR password and Google access token; the stub checks no SigV4 or JWT signature, which stays with DW-81). `evidence_holding` moved to `tests/blackbox/evidence_search.rs` at its third use. G9: `tests/feeds.rs::a_basic_pypi_feed_is_tested_sealed_and_saved`, with the body shared with the npm test. G6: one product seam, approved by Daniel: `ARMOURY_SBOM_TIMEOUT` (chart `control-plane.sbom.timeout`, default 20 minutes; zero, no unit or an unreadable value refuses the start), passed from `main.rs` to the SBOM job; `tests/sbom_runs.rs::a_syft_that_never_ends_is_killed_marked_sbom_failed_and_retried` (3 s limit: `sbom_failed`, the reason "Syft timed out after 3 s and was killed", the 1-minute backoff, no `sbom.generated`, the process gone) and `::a_zero_or_unreadable_sbom_timeout_refuses_to_start`. The reason wording now gives seconds below one minute (it said "0 min"). Known limit: a value above 24 minutes has no effect, because the job's own deadline ends the attempt first (README row). `check:rust` exit 0; `check:test-rust` 220 passed; `check:test-db` 138 passed; `check:chart`, `check:test-tasks` (90) and `check:lob` exit 0. Open in this entry: only G7 (Story 5.3) and the data branches of G14 (Stories 4.3, 5.3, 7.4), and the public default URL of a feed in the form (unit tests only). It stays open until a green `ci-gate` holds the changes and the trace runs again.
- Progress (2026-12-11, Story 4.3 close): the exploited data branch of G14 has its served test, `control-plane/tests/enrichment_issues.rs::a_kev_listed_issue_below_critical_needs_attention` (a KEV-listed issue below critical needs attention, KEV first in the order and the cursor, `counts.exploited`), pushed on `4034b59d`. Still open in G14: the licence and reviewed branches (Stories 5.3 and 7.4).
- Progress (Story 5.3 Build, 2026-12-24): G7 has `control-plane/tests/decision_attachment.rs::a_decision_stays_on_its_issue_when_the_key_id_changes`; the reviewed branch of G14 has `control-plane/tests/issue_filters.rs::each_review_status_filters_and_counts` (a decided critical issue needs no attention). Still open in G14: the licence branch (Story 7.4).
- Owner change (Story 5.3 close, 2026-12-24): G7 and the reviewed branch of G14 are closed; their tests passed in CI run 51614403428 on `5fd137ae`. Story 5.3 owns nothing here any more. Open: the licence branch (Story 7.4), and the second Epic 2 trace that the Rust part of 2026-12-08 asks for. `epic-2-trace.md` still has the first result (FAIL).

## DW-114: `epics.md` differs from the decided product for Story 2.9 AC 3 and Story 2.11 AC 1

- Status: open
- Owner: Daniel (Correct Course on `epics.md`, at the Epic 2 end)
- Source: Epic 2 trace (2026-12-08), gaps G12 and G15; Story 2.9 and Story 2.11
- Severity: medium
- Detail: Story 2.11 resolved DW-108 with new copy for the unreachable-registry gap row ("Can’t be updated right now N … They show what we knew when we last reached <host>."; EXPERIENCE State Patterns, 2026-12-08), and the tests assert it (`web/src/routes/(app)/home.test.ts:124`, `web/src/lib/posture/posture.test.ts`). Story 2.9 AC 3 in `epics.md` still says that each gap, an unreachable registry included, reads "Not checked yet N" and "Their issues are unknown, not absent." Story 2.11 AC 1 says "step 2 of 3" and "line 2 where it runs"; the product and its tests have "step 1 of 2", and row line 2 is the step, the amber "As of" or the source host (EXPERIENCE.md, "Before Epic 3 and Epic 8"). Both changes were unattended decisions and did not go through Correct Course (`story-lifecycle.md` "Changes after plan approval"). Settle: a Correct Course that updates the two ACs, or a change that restores the AC text.
- Progress (Epic 2 end, 2026-12-08): Daniel confirmed the new copy of the unreachable gap row and added a second sentence, so that software added after the last contact does not read as known: "They show what we knew when we last reached <host>. Anything added since then is unknown, not absent." (change `kxozuryl`: `web/src/lib/messages/home.ts`, `posture.test.ts`, `home.test.ts`, EXPERIENCE State Patterns; `mise run check:web` exit 0, Vitest 514/514; the dev deployment serves the sentence). Still open: the Correct Course that updates Story 2.9 AC 3 and Story 2.11 AC 1 in `epics.md`.

## DW-115: The agent port cannot use a server certificate from the operator's own CA

- Status: resolved
- Owner: Story 3.4 (HTTPS long-poll fallback: the proxy settings and the CA bundle in the agent values)
- Source: Story 3.1, plan (2026-12-08)
- Severity: medium
- Detail: Daniel chose the built-in CA for Story 3.1 (`architecture.md`, "Agent enrollment and identity", points 1, 2 and 10). The agent port then always shows a certificate of Armoury's own CA, and the agent trusts it through the fingerprint in the token. An operator whose policy requires a certificate of the corporate CA on each endpoint cannot meet it yet. Story 3.1 AC 1 asks only that the design works with operator-supplied CAs; the design keeps the path open. Story 3.4 already adds a custom CA bundle to the agent values. Add there: a control-plane value for a server certificate and key from a Secret, and normal host name verification in the agent when a CA bundle is set. Client certificates stay with the built-in CA. Story 3.4 Build (2026-12-10): implemented as planned: `control-plane.agentPort.tls.secretName` (`ARMOURY_AGENT_TLS_CERT_FILE`/`_KEY_FILE`, checked before the database; `agentgw/listener/certificate.rs`), `agent.controlPlane.caBundle` (`ARMOURY_CONTROL_PLANE_CA_FILE`; `Anchor::Bundle` checks the dialled host), and the enrolment check that the returned CA has the token's fingerprint; tests `agent_operator_certificate.rs`, `agent/tests/locked_down/bundle.rs`, `agent/src/identity/egress_tests.rs`. The close stage resolves it after CI.
- Resolution (Story 3.4 close, 2026-12-10): the agent port presents the operator's chain from `control-plane.agentPort.tls.secretName`, and with `agent.controlPlane.caBundle` the agent checks that chain for the dialled host; enrolment still checks the token's fingerprint against the returned CA, renewal keeps the stored CA, and client certificates stay with the built-in CA. Served tests `agent_operator_certificate.rs` (2), binary tests `agent/tests/locked_down/bundle.rs` (3) and unit tests in `identity/egress_tests.rs` and `identity/run_tests.rs` pass. CI run 48510365440, attempt 2, on `a02efedfb7f9` is green (`cluster` 186 of 186, `e2e` 57 of 57).

## DW-116: The heavy Rust gate steps compile on the workstation

- Status: open
- Owner: Daniel approved the direction (option B, 2026-12-08); a Correct Course proposal for `docs/agent-readiness.md` comes after the Epic 2 fixes, and he approves it before any build
- Source: Epic 2 end (2026-12-08): the disk of the workstation filled during the Story 3.1 build stage
- Severity: medium
- Detail: `mise run check:test-db` and the local `mise run check:codeql` compile the Rust workspace on the workstation (`docs/agent-readiness.md`: "`mise run check` is the handoff gate on the workstation"; only the test database is a Pod). On 2026-12-08 `target` reached 27 GiB (21 GiB in `target/debug/build`) and the Story 3.1 build session stopped with `ENOSPC`; `mise run clean` removed 36.6 GiB. Causes: one build held 53 large units (one test program for each file of `control-plane/tests`, about 60 MB each), a manifest change gives each of them a new hash, and `mise run clean` ran only at a story close. Local fixes in change `build: keep a build small on disk` (not this entry): a size limit in the local Rust gate steps, light debug information, two test programs. Decision B: move `check:test-db` and the local CodeQL check to Okteto (`okteto test`, as `gen:api` and the e2e specs do); keep `check:fast` on the workstation, so `jj push` needs no cluster. Points for the proposal: the dev image already holds the Rust toolchain, Syft and Grype; the test container needs `cargo-nextest` and a cache volume for the build folder, which then needs its own size limit; the JUnit file returns as an artifact; the lab could not schedule a 3-CPU Pod on 2026-12-08 (DW-111), so the CPU request of the test container matters; CI already runs both steps on the ARC runners and does not change.
- Progress (2026-12-08): the local fixes are in change `build: keep a build small on disk`. (1) `mise-tasks/clean --if-above <GiB>`: the local `check:rust`, `check:test-rust` and `check:test-db` steps keep only the latest build when `target` is above 12 GiB (`ARMOURY_TARGET_LIMIT_GIB`; not in CI). (2) `[profile.dev]` has line tables only, and no debug information for dependencies. (3) `control-plane` builds two test programs, `standalone` (5 files) and `database` (43 files), not 48 (`autotests = false`); `mise-tasks/check/rust-tests.test.mjs` fails when a test file is in neither root. Measured after `mise run clean`: `target` 2.1 GiB (was 5.9 GiB), `target/debug/build/armoury` 407 MB in 8 units (was 3,217 MB in 106). The test lists are the same by name: 207 in `ci`, 132 in `ci-db`. `check:rust`, `check:test-rust` (207 passed), `check:test-tasks` (89 passed) and `check:fast` exit 0. `check:test-db`: the first run failed 91 of 132 after test 37 (`Connection reset by peer`, then `PoolTimedOut`); an unchanged second run passed 132 of 132 in 701 s. The first run started at 18:26Z and the scale-anchor task started at 18:28Z on the same workstation and cluster; the cause is not proven (the port-forward log is deleted). Open in this entry: the move of `check:test-db` and the local CodeQL check to Okteto.
- Progress (2026-12-08): the proposal for option B is `_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-08-gate-on-okteto.md` (approved by Daniel, 2026-12-08). Not built yet: the build starts when the scale-anchor run of DW-111 ends.

## DW-117: CI run 48165010130 of the Epic 2 fixes is red in `e2e`

- Status: resolved
- Owner: the next push of `develop` (the Story 3.1 close stage of the BMAD loop)
- Source: Epic 2 end session (2026-12-08), CI run 48165010130 on `c74c65e98d93`
- Severity: high (no `main` move and no `done` on a red `ci-gate`)
- Detail: `fast`, `cluster` and `codeql` succeeded; `e2e` failed, so `ci-gate` failed. https://github.com/Infantry-Cloud/Armoury/actions/runs/48165010130. Two failures: (1) `web/e2e/a11y.spec.ts:101` (every route, axe, Light and Dark) found one `[aria-busy="true"]` element after 5 s on one route (line 67); 47 other tests passed, and the three specs that DW-112 added ran and passed (`connections`, `home`, `software`). (2) The air-gapped redeploy failed: the `pre-upgrade` migration Job `armoury-migrate` failed (1/1), so the air-gap spec did not run; `ci:e2e` deleted the namespace, so the Job log is lost. Neither failure follows from the pushed code: the push changed no migration, no umbrella template and not the `migrate` path of `main.rs`; the only control-plane template change adds `ARMOURY_SBOM_TIMEOUT`, which the chart leaves unset. The likely cause is CPU load: the CI Pods ran on `prod-microcloud-k8s-worker-4`, where the scale-anchor run of DW-111 used about 3 CPUs at the time, with the Okteto Resource Manager in Manual mode. (1) matches DW-102 (a first page load over 5 s). Settle: the next `develop` push runs CI again, after the scale-anchor run ends (about 03:30Z on 2026-12-09) and its namespace is deleted. If (2) fails again, read the Job log before `ci:e2e` deletes the namespace (for example a `kubectl logs job/armoury-migrate` step in its failure path), and fix the cause; never mark a story `done` on this red result.
- Resolution (Story 3.1 close, 2026-12-09): CI run 48286826083 on `6df2a7189175` (the Story 3.1 push) passed `e2e`: 54 of 54 specs, `a11y.spec.ts` included (5.6 min); the durability spec; the air-gapped redeploy (the migration Job ran) and `airgap.spec.ts`. Neither failure came back, so no fix was made. That run's `ci-gate` is red for another cause, `cluster` (DW-124).


## DW-118: A lost enrolment answer spends the token, and the agent port does not drain at shutdown

- Status: resolved
- Owner: Story 3.3 (reconnect rules)
- Source: Story 3.1, Build review (2026-12-08); Story 3.1, code review (2026-12-09)
- Severity: medium
- Detail: `Gateway::enrol` (`control-plane/src/agentgw/enrol.rs`) commits the token use, the new generation and the certificate before it answers. When the answer does not reach the agent (a control-plane rollout, a reset, the agent's 30 s timeout), the agent tries again with a new key, gets `TOKEN_USED` and stops (`agent/src/identity/mod.rs` `enrol_until_done`); on an enrolment again, the earlier certificate is already refused. An admin then issues a new token. The REST server drains its connections at shutdown (`main.rs`), but the agent port is a bare `tokio::spawn` (`AgentPort::serve`). Options: drain the agent port on the shutdown signal; let the same token and the same CSR public key repeat for a short window; or show the lost answer in the agent's log. Settle with Story 3.3, which owns how the agent reconnects. Code review (2026-12-09), Blind Hunter and Edge Case Hunter: the agent also makes a new key for each try (`enrol_until_done`), so a repeat window for the same public key needs one key for all tries of a run; and the 30 s request deadline of the agent port (added at that review) can also end an enrolment after its commit.
- Progress (Story 3.3 Build, 2026-12-09): both parts are handled as the plan says. `main.rs` gives one shutdown signal to both servers; at SIGTERM `AgentPort::serve` (`control-plane/src/agentgw/listener/mod.rs`) stops accepting, ends each report stream with `UNAVAILABLE`, lets enrol and renew requests finish (graceful HTTP shutdown), and returns within 10 s; `main.rs` awaits it. `enrol_until_done` (`agent/src/identity/mod.rs`) logs a likely lost enrolment answer when `TOKEN_USED` follows a failed try of the same run (unit test `token_used_after_a_failed_try_names_a_lost_answer`). Served test: `agent_reconnects::sigterm_ends_report_streams_as_unavailable`. No repeat window for the token (plan). The close stage sets `resolved`.
- Resolution (Story 3.3 close, 2026-12-10): both parts are settled. At SIGTERM the agent port stops accepting, ends each report stream with `UNAVAILABLE`, lets enrol and renew requests finish and returns within 10 s, and `main.rs` awaits it; the agent logs a likely lost enrolment answer. No repeat window for the token (plan). Served tests `agent_reconnects::sigterm_ends_report_streams_as_unavailable` and `agent_port_limits::sigterm_closes_an_unfinished_request_at_the_drain_limit` and unit test `token_used_after_a_failed_try_names_a_lost_answer` pass; CI run 48436642699 on `3d89d5876563` is green (`cluster` 170 of 170).

## DW-119: `enumeration::a_stopped_enumeration_resumes_at_its_cursor` failed once under load

- Status: open (again since 2026-12-23)
- Owner: `control-plane/tests/enumeration.rs`
- Source: Story 3.1, Build verification (2026-12-08)
- Severity: low
- Detail: One full `mise run check:test-db` (148 of 149, 753 s, 24 slow tests) failed this test after 98 s with "connection … is not failing" (the connection was still `pending`). The run before it (on the tree before the review patches) and the run after it on the same tree passed 149 of 149; Story 3.1 changes nothing in enumeration. The likely cause is the wait of the test under the load of more served tests (Story 3.1 adds three files). Settle: run the `enumeration` binary in a loop under a full `check:test-db` and lengthen the wait, or poll on the job state, if it fails again.
- Progress (Story 4.4 close, 2026-12-12): it failed again, with three more tests that wait in `connections::wait_for_status` (`enumeration::a_prefix_of_many_pages_stops_at_its_end`, `onboarding::a_deleted_repository_is_marked_at_the_end_of_the_run`, `onboarding_runs::a_cursor_without_a_run_restarts_from_the_first_page`), in CI run 48950209286 attempts 5, 6 and 7 and in a local `check:test-db` on the same tree; attempt 1 of that run passed all four. In each, the connection was still `pending` when the 60 s `ENUMERATES_WITHIN` ended. Measured cause: the test database answers `CREATE DATABASE` in 135 ms and its sessions wait in `ClientRead`, but the port-forward path to it is slow (a new connection through the forward 380 to 860 ms; `kubectl get --raw /version` on the Okteto context 6 to 7 s), so database-only tests took 3 to 4 times longer (`evidence_history::unchanged_write_creates_no_version`: 18 s in attempt 1, 52 to 57 s in attempts 5 to 7, 86 s locally; 22 to 35 s in earlier local runs). The four tests do the most statements (up to 300 repositories). Fix taken (the recommended option above): `ENUMERATES_WITHIN` is 180 s (change `umnpmmry`); the tests still require the status, only a failure takes longer.
- Progress (Story 4.4 close, 2026-12-12): CI run 48980174022 on `7097174a` passed three of the four (133 to 250 s) and failed `onboarding_runs::a_cursor_without_a_run_restarts_from_the_first_page` later, at `tests/onboarding_runs.rs:105`: its second job run was still `running` when the 60 s `NOTICED_WITHIN` ended (224 of 225, median passing test 69 s). Change `mpmnwpus`: `NOTICED_WITHIN` is 180 s too. Every use is a positive wait, and 180 s stays well below the 15 min default re-enumeration interval, so the tests still show the 10 s test interval.
- Resolution (Story 4.4 close, 2026-12-12): `ENUMERATES_WITHIN` and `NOTICED_WITHIN` are 180 s (changes `umnpmmry`, `mpmnwpus`). On the slow lab, CI run 48986622901 attempt 2 (`c41e7602`) and run 48999384455 (`0c37fa17`) passed `check:test-db` 225/225, with the four tests at 175 to 250 s. The waits stay positive, and 180 s is well below the 15 min default re-enumeration interval.
- Progress (Story 4.15 Build, 2026-12-23): `enumeration::a_stopped_enumeration_resumes_at_its_cursor` failed in each of 5 workstation runs at its 180 s wait, also in a copy without that story's enumeration change. A round trip through the port-forward took 348 ms (median, maximum 1.55 s), and the test writes 250 repositories one by one.
- Progress (Story 4.15 close, 2026-12-23): it passed in CI run 51407412818 on `a5fc3e15` in 8.4 s (`check:test-db` 304 of 304), so only the slow port-forward of the workstation is known to fail it. Still open: the test writes 250 repositories one by one.

## DW-120: A leaked agent key of the current generation renews without end

- Status: open
- Owner: `_bmad-output/planning-artifacts/architecture.md` "Agent enrollment" point 12, through Correct Course (Daniel decides); was Story 3.3
- Source: Story 3.1, code review (2026-12-09)
- Severity: medium
- Detail: `Gateway::renew` (`control-plane/src/agentgw/enrol.rs`) admits any valid certificate of the current generation and issues a new full-lifetime certificate; the old one stays valid (frozen I/O matrix, "Renew"). A thief with a copy of the key and certificate can renew again and again, so the accepted limit "a stolen agent key works until its certificate expires" holds only until the first renewal; only a revocation or a new enrolment stops it, and nothing shows that two agents renew. Options: store the serial (or SHA-256) of the latest certificate per cluster and refuse a renewal from an older one; record two renewals from one certificate as a ledger warning; or limit how long the old certificate renews. Each one changes the frozen design, so it goes through the story plan (or Correct Course for `architecture.md` point 8).
- Progress (Story 3.3 Build, 2026-12-09): not settled, as the plan says: every fix changes the frozen identity design (architecture "Agent enrollment" point 12). The close moves it to Correct Course (owner `_bmad-output/planning-artifacts/architecture.md`, Daniel decides).
- Owner change (Story 3.3 close, 2026-12-10): not settled. Each fix (refuse a renewal from an older certificate, a ledger warning for two renewals from one certificate, or a shorter renewal window for the old certificate) changes the frozen identity design, so it moves to Correct Course on the architecture, and Daniel decides. Severity stays medium.

## DW-121: The agent's Role creates any Secret, so the agent can read a service-account token

- Status: resolved
- Owner: Story 3.2 (the agent install and its exact RBAC text)
- Source: Story 3.1, code review (2026-12-09)
- Severity: medium
- Detail: `charts/armoury/charts/agent/templates/role.yaml` grants `create` on `secrets` without `resourceNames` (Kubernetes cannot limit `create` by name) and `get`/`update` on `<release>-agent-identity`. Before the agent stores its identity (or after an operator deletes the Secret), a compromised agent can create a `kubernetes.io/service-account-token` Secret under that name for any ServiceAccount of the namespace; the token controller fills it and the agent reads it. In the umbrella install the namespace also holds the control plane's ServiceAccount (today `get` on one PVC). The trust text "it writes one Secret of its own" overstates the limit. Fix: the chart makes the empty identity Secret (`helm.sh/resource-policy: keep`), the Role drops `create`, and `Store::save` (`agent/src/identity/secret.rs`) only replaces it and keeps its metadata (a replace with new metadata drops Helm's ownership annotations, and the next `helm upgrade` then refuses the object). Not patched at the review: a chart-made Secret collides with an agent-made one of the same name (the dev namespace has one from the Build check), and `helm upgrade` refuses to adopt it, so the change needs an adoption path (`--take-ownership`, a one-time delete by Daniel, or a new name). `chart-agent.test.mjs` then asserts that every rule names the one Secret.
- Progress (Story 3.2 Build, 2026-12-09): settled by the new name. The chart makes `<release>-agent-credentials` empty (`helm.sh/resource-policy: keep`, no `data`), the Role grants only `get` and `patch` on that Secret, and `Store::save` is a merge patch of `data` (no create; a missing Secret is logged and tried again). `chart-agent-rbac.test.mjs` fails on any other verb or Secret. Dev check: the Secret shows `helm:Apply` and the agent's `Update`, with `key`, `certificate`, `ca` and `token-sha256`. The old agent-made `<release>-agent-identity` Secret stays in an upgraded namespace, unused. The close stage sets `resolved`.
- Resolution (Story 3.2 close, 2026-12-09): the Role has no `create` and names one Secret (`get`, `patch` on `<release>-agent-credentials`); `chart-agent-rbac.test.mjs` fails on any other verb or Secret. CI run 48404356771 on `b80d799e3aac` is green, and `agent.spec.ts` enrolled an agent with these rules in its disposable namespace.

## DW-122: The agent port's timeouts have no test

- Status: resolved
- Owner: Story 3.3 (connection rules of the agent port)
- Source: Story 3.1, code review (2026-12-09)
- Severity: medium (low before the Story 3.2 Build review added the stream limits)
- Detail: `HANDSHAKE_TIMEOUT` (10 s) and `HEADER_TIMEOUT` (30 s) in `control-plane/src/agentgw/listener.rs` and `REQUEST_DEADLINE` (30 s, added at the review) in `enrol.rs` are the only limits on clients without a certificate; removing one fails no test (Verification Gap). A served test holds a connection silent, or trickles a body, and expects the connection to end; it waits 10 to 30 s, so it needs a shorter setting for tests or a place in the slow test group. The body limit got its test at the review (413 in `agent_enrollment.rs`). The port also has no connection cap (rejected at the review: the REST port has none either); Story 3.2's stream changes the connection model, so settle both together.
- Also (Story 3.2 Build, 2026-12-09): the port now serves HTTP/2 too (hyper-util auto builder). A report stream ends after 90 s without a message (`SILENCE_LIMIT`, `report.rs`), untested like the other timeouts. Review patch: a connection without a certificate is HTTP/1.1 only (so `HEADER_TIMEOUT` ends an idle one), HTTP/2 pings every 60 s with a 20 s timeout, and a connection ends at its certificate's expiry; only `seconds_until` has a unit test.
- Also (Story 3.2, Build review, 2026-12-09): nothing limits report streams per connection or per cluster. hyper allows 200 concurrent HTTP/2 streams per connection, each message takes a pool connection and the cluster row lock, so one valid agent key can hold many pool connections; two live streams of one cluster send competing snapshots. Settle with Story 3.3's rate bound: `http2().max_concurrent_streams` and one active stream per cluster (the newest replaces the older).
- Also (Story 3.2, code review, 2026-12-09): a connection with an admitted certificate that sends nothing has no limit before its first request: the hyper-util auto builder reads the HTTP version without a timer (`listener.rs`), so `HEADER_TIMEOUT` starts only after it; the connection then lives until the certificate expires. Before Story 3.2 every connection had the 30 s header timeout. The agent's backoff reset (`HEALTHY`, 60 s, `agent/src/report/mod.rs`) has no test either: inverting the comparison fails nothing. Settle both with Story 3.3's connection rules and its backoff with jitter.
- Also (Story 3.2 Build after the test review, 2026-12-09): a valid 5 MiB snapshot of 1,300 pods took about 30 s to store in the served tests (the cause was not measured; the test database is reached through `kubectl port-forward`). `running::apply` binds the same row arrays twice (the UPDATE, then the INSERT), so a 16 MiB snapshot sends about 32 MB to Postgres in one transaction. In the same runs, `a_heartbeat_records_its_time` timed out one time on a GET. The test now sends one pod UID 1,300 times (one row). For the reconciliation rate bound of Story 3.3: one statement (or a temporary table) halves the bound data.
- Progress (Story 3.3 Build, 2026-12-09): the port accepts at most 256 connections and 8 HTTP/2 streams per connection; every connection, with or without a certificate, must send its first request within 30 s (a timer before the auto builder reads the version); the newest report stream of a cluster serves and an older one ends with `ABORTED`; snapshots store 2 at a time. Served tests in `control-plane/tests/agent_port_limits.rs`: the handshake limit, no request (with and without a certificate), a trickled enrolment (408), a silent report stream (90 s) and the newer stream; the agent's backoff reset has `a_healthy_stream_resets_the_backoff`. The one-statement `apply` (bound data twice) stays a note: the snapshot bound now caps how many such transactions run. The close stage sets `resolved`.
- Also (Story 3.3 Build review, 2026-12-09): the 8-stream limit has a served test (`agent_port_limits.rs::a_report_connection_allows_8_concurrent_streams`, the server's SETTINGS frame), the snapshot bound has one (`agent_snapshot_bound.rs`), and the newest-stream check runs again under the cluster row lock. The connection cap's test and a separate budget for peers without a certificate move to DW-130 (Story 3.4).
- Resolution (Story 3.3 close, 2026-12-10): every limit of the port now has a served test in `control-plane/tests/agent_port_limits.rs` (the handshake limit, no first request with and without a certificate, a trickled enrolment, a silent report stream, the newer stream of a cluster, 8 streams per connection, the drain limit) and `agent_snapshot_bound.rs` (2 snapshots at a time); the agent's backoff reset and jitter have unit tests. CI run 48436642699 on `3d89d5876563` is green (`cluster` 170 of 170). The connection cap's test and a separate budget for peers without a certificate stay open in DW-130 (Story 3.4). The one-statement `apply` (or a temporary table) stays a performance note: the 2-slot bound keeps snapshots from holding the shared pool.

## DW-123: No automated check runs the agent's own client against the real agent port

- Status: open
- Owner: `web/e2e/agent.spec.ts` (the real agent on the real port; Daniel decides how a test gets a renewal in CI time, and the epic 3 decision report lists it); was Story 3.4, earlier Stories 3.3 and 3.2
- Source: Story 3.1, code review (2026-12-09)
- Severity: medium
- Detail: The served tests use their own client (`control-plane/tests/blackbox/agent_port.rs`); the agent's unit tests cover its verifier, start decision, answers and Secret data, but not `client::enrol`/`client::renew`/`post` (mTLS setup, the PKCS #8 key, the `WrongServer` mapping of a TLS failure) or `Settings::from_env`. `chart-agent.test.mjs` checks the chart's variable names as literals, not against `agent/src/identity/settings.rs`. The paths, token prefix and server name now come from `agent_proto::port` in both binaries (review patch), so they cannot drift apart. Proof that the real agent enrols and renews is the manual dev check of 2026-12-08. Settle: install the agent in the e2e namespace with `agent.controlPlane.address` and a fresh token and assert `GET /api/v1/clusters` shows `enrolled`; then renew with a short certificate lifetime. Story 3.4 Build (2026-12-10): `agent/tests/locked_down/` runs the built binary's enrolment and both report transports against a fake agent port, and `web/e2e/agent.spec.ts` adds the forced long-poll run of the real agent on the real port (ci:e2e). Renewal through the proxy has a unit test (`identity/egress_tests.rs`) only; the renewal half stays open for the close stage to re-own.
- Progress (Story 3.2 Build, 2026-12-09): `web/e2e/agent.spec.ts` (destructive, `ci:e2e` only) installs the token into the deployed agent and asserts `enrolled`, the namespace's containers with digests and a heartbeat. Not run locally (it refuses the dev namespace); the same flow passed by hand on the dev deployment. Renewal with a short lifetime is not in it. The close stage sets `resolved` after a green `ci:e2e`.
- Progress (Story 3.2 TEA test review, 2026-12-09): the spec's AC-to-test row 7 says that `agent.spec.ts` settles this entry, but only the enrol half is in the test. No automated check drives the agent through a renewal: `Ended::Renewed => return` in `agent/src/report/mod.rs` leaves all 28 agent tests green (spec `### Test Review Findings`, the renewal finding). The close stage keeps the renewal half open, or moves it to an owner, unless Build adds a renewal check.
- Progress (Story 3.2 Build after the test review, 2026-12-09): `agent/src/report/renewal_tests.rs` shows that a renewed identity opens a new report stream with the renewed certificate (an in-process TLS acceptor, not the real agent port), so `Ended::Renewed => return` now fails a test. `agent.spec.ts` and row 7 now say "the enrol half". Still open: the agent's real `client::renew` against the real agent port with a short lifetime.
- Progress (Story 3.2 TEA test review, second run, 2026-12-09): `web/e2e/agent.spec.ts` passed (7.3 s) in `mise run ci:e2e` on the workstation (namespace `armoury-ci-20261209201058-1080-24159`, 56 of 56 e2e tests): its first run in any environment, so the enrol half now has an automated check that ran. Four mutations of the renewal path in `agent/src/report/mod.rs` each fail `renewal_tests.rs`. The close stage still needs the green `ci:e2e` of CI. Still open: the agent's real `client::renew` against the real agent port.
- Owner change (Story 3.2 close, 2026-12-09): the enrol half is settled. `web/e2e/agent.spec.ts` passed (12.3 s) in the `e2e` job of CI run 48404356771 on `b80d799e3aac` (56 of 56), and `ci-gate` is green. The renewal half stays open at medium: no automated check runs the agent's real `client::renew` against the real agent port with a short certificate lifetime. It moves to Story 3.3, which owns the agent's identity life after enrolment and DW-118 (renewal from an older certificate).
- Progress (Story 3.3 Build, 2026-12-09): the renewal half is not in the Story 3.3 ACs; the close moves it to Story 3.4, which changes the agent's client for the proxy and the CA bundle.
- Owner change (Story 3.3 close, 2026-12-10): the renewal half is not in the Story 3.3 ACs, and no check of this story runs the agent's real `client::renew` against the real agent port with a short certificate lifetime. It moves to Story 3.4, which changes the same client. Severity stays medium.
- Progress (Story 3.4 TEA test review, 2026-12-10): `web/e2e/agent.spec.ts` passed in `mise run ci:e2e` on the workstation with the real agent on the real port, over gRPC and forced to long-poll (the enrol half and the reports). The renewal half is still open and now has a proven gap in Story 3.4's own rules: `renewal::renew_until_done(address, &Egress::default(), &identity)` in `agent/src/identity/mod.rs:142` keeps all 58 agent tests green, so no test shows that a renewal uses the proxy or the CA bundle (spec 3.4 `### Test Review Findings`, TR2; Build fixes it as a test change).
- Progress (Story 3.4 TEA test review, second run, 2026-12-10): the gap in Story 3.4's own rules is closed. `agent/src/identity/run_tests.rs::the_scheduled_renewal_uses_the_proxy_and_the_bundle` runs `identity::run`, and three mutations of `identity/mod.rs:142` each fail it (`Egress::default()`, the bundle without the proxy, the proxy without the bundle). Its port is an in-process TLS acceptor. Still open at medium: the agent's real `client::renew` against the real agent port with a short certificate lifetime; the close stage settles it or moves it to an owner.
- Owner change (Story 3.4 close, 2026-12-10): the renewal half is not in the Story 3.4 ACs. Story 3.4 proved the rest: `web/e2e/agent.spec.ts` ran the real agent on the real port over gRPC and forced to long-poll (CI run 48510365440, attempt 2, on `a02efedfb7f9`: `e2e` 57 of 57), and the scheduled renewal uses the proxy and the bundle (`identity/run_tests.rs`). No later story of Epic 3 changes the agent's client, and `certificateLifetime` is at least `1h` (renewal after 30 min), so an e2e renewal needs a test-only lifetime or a served test that runs the agent binary. It moves to the e2e agent spec, and Daniel decides the approach. Severity stays medium.
- Progress (Epic 3 trace, 2026-12-10): the trace counts Story 3.1 AC 4 as FULL from tests of each part (renewal at half the lifetime, the scheduled renewal, the real `client::renew` against a fake port, the shared `mutual` configuration that the real agent's reports use on the real port, the served renewal without a token). One run of the whole renewal on the real port is still missing; if Daniel requires it for AC 4, the Epic 3 gate is FAIL (`_bmad-output/test-artifacts/traceability/epic-3-trace.md`).

## DW-124: VAL-7 timed out in the `cluster` job of CI run 48286826083 (the Story 3.1 push)

- Status: open
- Owner: the gate-on-Okteto build of DW-116 (it adds more `okteto test` runs on the same lab); the epic 3 decision report lists it for Daniel
- Source: Story 3.1 close (2026-12-09), CI run 48286826083 on `6df2a7189175`
- Severity: high (raised at the Story 3.4 close: VAL-7 timed out again; it was high, then low after attempt 2 of run 48286826083)
- Detail: https://github.com/Infantry-Cloud/Armoury/actions/runs/48286826083. `fast`, `codeql` and `e2e` succeeded; `cluster` failed, so `ci-gate` failed. In `cluster`, `check:test-db` passed 149 of 149 (the ten Story 3.1 served tests included), then `check:test-tasks-cluster` failed: `mise-tasks/gen/api.cluster.test.mjs:111` (VAL-7) got `{status: null, error: 'ETIMEDOUT'}`. The first `gen:api` run took about 145 s and the second run reached the 300 s `spawnSync` limit (test time 445.6 s; seven `okteto test` runs). In run 48165010130 the same test took 331.8 s in total (about 47 s for each run). The same commit passed it on the workstation against the same Okteto: `mise run check:test-tasks-cluster` exit 0, 263.2 s (2026-12-09 11:45Z). `mise run check` (its `api` step runs `gen:api` on Okteto) also passed at close. The test ran at 11:12Z to 11:19Z, while the `e2e` job of the same run deployed, tested and redeployed its namespace on the same lab (11:02Z to 11:27Z; `a11y.spec.ts` took 5.6 min). The likely cause is lab load on the `okteto test` Pod (scheduling or image pull), not the pushed code: the story changed `api/openapi.yaml`, but local generation is fast. Not proven: `okteto test` output is not in the job log. Settle: get a new `cluster` result for `6df2a7189175` (for example `gh run rerun 48286826083 --failed`, which only Daniel asked for until now, Story 2.7) or for a later push; if VAL-7 times out again, log the `okteto test` output and the Pod events in its failure path, then fix the cause. Do not raise the 300 s limit to make it pass.
- Progress (Story 3.1 close, 2026-12-09): attempt 2 of run 48286826083 (all jobs rerun, unattended decision) passed `ci-gate` on the same commit; VAL-7 took 211.0 s, and `e2e` of that attempt ran at the same time (11:38Z to 11:52Z). So the timeout did not come back under the same load, and its cause is still not proven. Re-owned at low severity, not resolved: the DW-116 build moves more gate steps to `okteto test`, so it must log the `okteto test` output and the Pod events on a timeout. If VAL-7 times out again before that, set this entry to high.
- Progress (Story 3.2 close, 2026-12-09): in CI run 48404356771 on `b80d799e3aac`, VAL-7 passed in 493.5 s in the `cluster` job, while the `e2e` job used the same lab. No timeout, so the severity stays low; the test time is near the sum of the two 300 s limits.
- Progress (Story 3.4 close, 2026-12-10): VAL-7 timed out again. CI run 48510365440, attempt 1, on `a02efedfb7f9` (https://github.com/Infantry-Cloud/Armoury/actions/runs/48510365440/attempts/1): `cluster` failed at `mise-tasks/gen/api.cluster.test.mjs:107` with `{status: null, error: 'ETIMEDOUT'}` (test time 300.1 s), and `ci:cluster` stopped at `test-tasks-cluster`. In the same attempt the `e2e` job failed on the same lab: `okteto test e2e` printed "Executing test container 'e2e'" at 09:13:27Z and "Error executing test container 'e2e' ... verify the specified image is accessible" at 09:23:31Z, with no command started (no `npm ci` line, no Playwright output); `e2e-airgap` with the same image then passed. The workstation passed the same commit (`mise run check` exit 0, its `api` step runs `gen:api` on Okteto; `mise run e2e` 54 of 54 against the dev deployment). Attempt 2 (all jobs rerun, unattended decision as at the Story 3.1 close) passed `ci-gate`: VAL-7 227.9 s, `check:test-db` 186 of 186, `e2e` 57 of 57. So the cause is still the lab under load (the `okteto test` Pod does not start in time), and still not proven. As this entry says, the severity is now high. The fix stays: log the `okteto test` output and the Pod events on a failure (both jobs), then fix the cause. Do not raise the limits to make it pass.
- Progress (Story 4.2 close, 2026-12-11): VAL-7 timed out again. CI run 48854753002, attempt 1, on `6c85ec3c7118` (https://github.com/Infantry-Cloud/Armoury/actions/runs/48854753002/attempts/1): the first `gen:api` run reached the 300 s limit (`mise-tasks/gen/api.cluster.test.mjs:107`, `{status: null, error: 'ETIMEDOUT'}`, 19:24:47Z to 19:29:47Z), while the `e2e` job of the same attempt used the lab (19:08Z to 19:37Z). `check:test-db` passed 210 of 210; `fast`, `codeql` and `e2e` succeeded. The workstation passed VAL-7 on the same tree (`mise run check:test-tasks-cluster` exit 0, 338.0 s, 19:39Z to 19:44Z). All jobs were rerun (`gh run rerun`, unattended decision as at the Story 3.1 and 3.4 closes). The severity stays high and the fix stays the same.
- Progress (Story 4.14 close, 2026-12-23): VAL-7 timed out again. CI run 51244267248 on `b6ede13e`: the first `gen:api` run reached the 300 s limit (04:30:23Z to 04:35:23Z), with `fast`, `codeql`, `e2e` and `check:test-db` (301 of 301) green. The workstation timed out too, 2 of 2 (04:37Z to 04:47Z); one run then took 245 s, and from 05:07Z a run took 38 and 41 s on the same tree. In that time the CI `e2e` specs took 18.6 min (7 to 8 min in other runs). `okteto test` made no Pod in the namespace, so it runs on the shared build service, and that service was slow; why is not known. A killed run also leaves its `okteto` child, which ran on for up to 604 s. Done: the test prints the last output of a failed run. Still open: the cause of the slow build service.
- Progress (Story 4.14 close, 2026-12-23): VAL-7 timed out again in CI run 51270618768 on `c0ec9425` (07:15:22Z to 07:20:23Z). The new output ends with `Executing test container 'generate'`, so the container did not start: the shared Okteto build service stood still, not the generator. In the same time the `e2e` job of that run built the agent image from 06:58Z to 07:19:41Z (about 1 minute in the runs before), and the `build` workflow took 35 minutes (5 in the runs before). The service came back at about 07:30Z; the `e2e` job then passed, and a generator run took 58 s at 07:55Z. The build cache was probably lost, so all images compiled again (not proven). Agents cannot read the namespace of the service. For Daniel, who operates the platform: look at the BuildKit Pod for evictions (the nodes were low on ephemeral storage in this night, DW-202 and DW-203) and at its cache volume.
- Progress (Story 4.14 close, 2026-12-23): attempt 2 of CI run 51270618768 (only the failed jobs rerun, 08:01Z, unattended decision) passed: VAL-7 took 302.9 s for its seven `okteto test` runs. The cause of the stalled build service is still not known. The severity stays high and the owner stays.
- Progress (Story 4.15 close, 2026-12-23): VAL-7 timed out again in CI run 51407412818 on `a5fc3e15` (18:51:31Z to 18:56:32Z). The output ends with `Executing test container 'generate'`, so the container did not start. The `build` run 51407412996 of the same push failed with "waiting in the Okteto Build queue timed out after 10m0s" (18:53Z), and the `e2e` job needed about an hour to build its images (its chart deployed at 19:35Z). At 19:42Z `check:api` took 69 s; VAL-7 passed on the workstation in 452 s (19:59Z to 20:06Z). The queue timeout is new evidence that the build service is the cause. The severity stays high and the owner stays.
- Progress (Story 4.15 close, 2026-12-23): attempt 2 of CI run 51407412818 (only the failed jobs, 20:08Z, unattended decision) passed: VAL-7 took 207 s. Severity and owner stay.
- Progress (Story 5.1 close, 2026-12-24): VAL-7 passed in CI run 51493947382, attempt 1, in 285 s. Severity and owner stay.
- Progress (Story 5.2 close, 2026-12-24): VAL-7 passed in CI run 51572353561, attempt 1, in 374 s. Severity and owner stay.
- Progress (Story 5.3 close, 2026-12-24): VAL-7 passed in CI run 51614403428, attempt 1, in 311 s. Severity and owner stay.
- Progress (Story 5.4 close, 2026-12-24): VAL-7 passed in CI run 51664857598, attempt 1, in 305 s. Severity and owner stay.

## DW-125: The agent one-liner names a chart that is not published yet

- Status: open
- Owner: Story 10.1 (signed releases publish the charts)
- Source: Story 3.2 plan (2026-12-09)
- Severity: medium
- Detail: Settings → Connections shows `helm install armoury-agent oci://ghcr.io/infantry-cloud/charts/armoury-agent ... --set controlPlane.address=... --set enrollment.token=...`. Only the umbrella chart is packaged (`mise-tasks/ci/build`), nothing is published before Epic 10, and the agent subchart's `image.ref` has no default (the umbrella chart or `okteto.yaml` sets it). The umbrella chart cannot replace it in another cluster: `postgres-age` and `seaweedfs` have no `enabled` condition. Settle: publish `charts/armoury/charts/agent` as `armoury-agent` with its image digest as the default `image.ref`, and keep the one-liner text in step with that reference.
- Also (Story 3.2, Build review, 2026-12-09): the one-liner is `helm install` with the fixed release `armoury-agent` (the plan decision), so it fails with "cannot re-use a name that is still in use" on a cluster that already has the agent, for example after a revocation and a new token. Settle with the published chart: offer `helm upgrade --install` (and keep the README's enrol-again path in step), which changes the decided one-liner text.
- Also (Story 3.2, code review, 2026-12-09): T10 replaced the bare token and its Copy by the one-liner (plan). The umbrella chart's own agent (`agent.enrollment.token`) and the "New token" path of an installed agent need the token alone, and the admin must now select it by hand from the end of the command; `charts/armoury/README.md` still says to copy the token. Settle with the re-runnable one-liner: a second Copy for the token with a hint that names `agent.enrollment.token`, or a `helm upgrade` command for an installed agent.

## DW-126: Ended running rows grow without a limit

- Status: open
- Owner: Story 9.7 (retention with archiving to the object store; the epic 3 decision report lists it); was Story 3.5
- Source: Story 3.2, Build review (2026-12-09)
- Severity: medium
- Detail: `agentgw.containers` keeps every row and the app login has no `DELETE` (the spec: running rows are never deleted, they get `ended_at`). Each pod start adds rows, so a CronJob that runs every minute adds about 1,440 ended rows a day for ever. The indexes are partial on open rows, so ended rows only grow the heap that the snapshot `UPDATE ... NOT EXISTS` scans. Settle: a retention rule for ended rows (for example month partitions by `ended_at`, as the `evidence` schema has), decided with the history that Story 3.5 needs.
- Also (Story 3.5 Build, 2026-12-10): Software now reads ended rows for history: `ArtifactDeployment.last_deployed_at` and `ArtifactDetail.locations` with `ended_at` (AC 4, "its past running locations remain queryable with their end times"), and the list groups every running row, ended ones included, by digest on each page (`inventory/software/deployment.rs` `runtime`, a `ponytail:`). So a retention rule must keep, for each (digest, cluster, namespace, workload), at least its first sighting and its latest end, for example a summary row written before old ended rows are dropped. Not in the Story 3.5 ACs; the close stage re-owns it. Migration `0022` adds `containers_digest`, which indexes ended rows too, so ended rows now also grow that index; Software regroups all of them per read (DW-134).
- Owner change (Story 3.5 close, 2026-12-10): was Story 3.5. Retention is not in the Story 3.5 ACs, and Story 3.6 (the last story of Epic 3) adds no retention. Story 9.7 (retention with archiving to the object store) plans the retention rules, so it owns the rule for ended running rows too, and it must keep the history that Software reads (above). The epic 3 decision report lists it for Daniel. Severity stays medium.

## DW-127: The default agent address works in the control plane's own cluster only

- Status: resolved
- Owner: Story 3.4 (agents in other networks: the proxy settings and the CA bundle)
- Source: Story 3.2, code review (2026-12-09)
- Severity: medium
- Detail: With `control-plane.agentPort.address` empty, the chart sets `ARMOURY_AGENT_ADDRESS` to `<release>-agent-port.<namespace>.svc:8443` (the Story 3.2 plan decision), also when `agentPort.ingress.enabled` has a `host` (`charts/armoury/charts/control-plane/templates/_helpers.tpl`, `control-plane.agentAddress`; a render with `ci/agent-ingress-values.yaml` shows it). The install block shows that address as a known one under "Install it with Helm, in the cluster:", so an admin who pastes the command into another cluster gets an agent that never connects, with no reason on screen. Settle: default to `<ingress.host>:443` when the Ingress is on (or refuse the render without `agentPort.address`), add that case to `chart-agent.test.mjs`, and show a note in `AgentInstall.svelte` when the address is a `.svc` name. The decision changes the frozen default, so Daniel decides. Story 3.4 Build (2026-12-10): the chart defaults to `<ingress.host>:443` when the Ingress is enabled with a host (`control-plane.agentAddress`), and the install block says that a `.svc` address works only inside the control plane's cluster (`lib/clusters/install.ts` `inClusterOnly`); tests in `chart-agent.test.mjs` and `install.test.ts`. The close stage resolves it after CI.
- Resolution (Story 3.4 close, 2026-12-10): with `agentPort.ingress.enabled` and a `host` and no `address`, the chart's default address is `<host>:443`, and the install block says that a `.svc` address works only inside the control plane's cluster. The plan took the recommended option of the frozen DW-127 decision (spec Change Log, `Unattended:`); the epic 3 decision report lists it. Tests `chart-agent.test.mjs::an ingress host is the default address` and `install.test.ts::a .svc address says that it works only inside the control plane’s cluster` pass in `mise run check` and in the `fast` job of CI run 48510365440, attempt 2, on `a02efedfb7f9` (`ci-gate` green).

## DW-128: `GET /api/v1/instance` names the agent address without a session

- Status: open
- Owner: `api/openapi.yaml` (`getInstance`)
- Source: Story 3.2, code review (2026-12-09)
- Severity: low
- Detail: `getInstance` has `security: []` and now returns `agent_address` (the Story 3.2 plan decision). The default value holds the release name and the namespace, so any caller of the web origin reads them. Only an admin who installs an agent needs the address. Settle: accept it (the address is what agents dial, not a secret), or return it from an authenticated operation, for example the enrollment answer of `createCluster` and `createClusterEnrollment`.

## DW-129: The p95 reconnect test measures through the test database's port-forward

- Status: resolved
- Owner: `perf/scale-anchor/` (the in-cluster driver of Story 2.13; Daniel decides at the Epic 3 end)
- Source: Story 3.3 Build (2026-12-09)
- Severity: medium (raised at the Build review)
- Detail: `ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` reaches the test database through `kubectl port-forward` (about 60 ms a statement), so an idle `GET /api/v1/clusters` already takes about 450 ms and the raw p95 under the reconnects was 0.93 to 1.09 s in three runs. The test therefore subtracts the idle median of the same readers before it compares with 1 s. Without the 2-slot snapshot bound the raw p95 was 1.77 s in one run and below 1 s in another: the pool holds the workers' connections plus 8 shared ones (more than ten), so ten snapshots do not exhaust it here, and the test does not reliably fail without the bound. Settle: measure the API p95 against an in-cluster database (the scale-anchor driver), where the 1 s target applies without a floor.
- Also (Story 3.3 Build review, 2026-12-09): the Acceptance Auditor rated the floor-subtracted assertion high, because AC 2 says "API p95 stays below 1 s". Unattended: the recommended fix was taken. `agent_snapshot_bound.rs::a_third_snapshot_waits_for_a_slot_while_heartbeats_pass` now fails at once without the 2-slot bound, the test NOTE no longer claims that the p95 check pins the bound, and the length check runs before the index. Still open for Daniel: accept the floor-subtracted p95 assertion, or measure the literal 1 s with an in-cluster database (the scale-anchor driver).
- Also (Story 4.4 close, 2026-12-12): it failed again in CI run 48950209286, attempt 1 (`cluster`, p95 1.64 s over 25 requests, 405 ms of it the idle test network), on a lab that was under load (see DW-88).
- Also (CI check, 2026-12-11): the test is flaky in CI. It failed in the `cluster` job of Renovate PR #7 (run 48781752338, job 149971689244, 92 s, 201 of 202 passed), with no product change in that PR, and passed in the `develop` run 48781172785 at the same time. Another cluster test ran slow there too (`scan_feeds::a_scan_waits_for_a_failed_download_to_succeed`, 79 s). The in-cluster measurement above would also end the flake.
- Progress (Story 4.5, Build, 2026-12-12): `mise run check:test-db` failed this test once (225/226; API p95 3.64 s over 24 requests, 2.30 s of it the idle test network) in a run where 210 of 226 tests were slow; the same test alone on a new test Pod passed in 70 s. The floor subtraction does not hold under a slow lab network.
- Progress (Story 4.5, Code Review, 2026-12-13): `mise run check:test-db` failed this test again (225/226 in 2,939 s; API p95 4.61 s over 21 requests, 2.83 s of it the idle test network). It was not run alone in this stage.
- Progress (Story 4.5, Build for the second test review, 2026-12-13): `check:test-db` 225/226, this test failed (p95 4.33 s, floor 2.90 s). Alone on a new test Pod it failed twice more (p95 over floor 1.65 s; then 1.39 s with the parent change's `blackbox/mod.rs`, so the story's helper change is not the cause). The workstation's path to the cluster was slow that day (idle floor 1.1 to 2.9 s, against about 450 ms when the entry was written).
- Progress (Story 4.5, Build of the third test review fixes, 2026-12-13): failed again in `check:test-db` (225/226, 3,019 s); no agent code changed.
- Progress (Story 4.5 close, 2026-12-13): failed in CI run 49159294392 attempt 1 (`cluster` 225/226; API p95 3.55 s over 22 requests, 1.03 s of it the idle test network), so `ci-gate` was red. A re-run of all jobs (attempt 2) passed 226/226. No agent code changed in Story 4.5.
- Progress (Story 4.11 code review, 2026-12-14): the test failed four times of four in one night, one time in the full run and three times alone on new test Pods (p95 minus floor 1.1 to 1.5 s; the idle floor was 1.3 to 3.1 s, against about 450 ms when this entry was written). The pre-story tree (`239fa3c8`, green in CI run 49159294392), built in a temporary folder, failed the same way in the same hour (p95 3.22 s over 23 requests, 1.43 s of it the idle floor), so the failure does not come from Story 4.11. The floor subtraction does not hold on a slow lab.
- Progress (Story 4.11 close, 2026-12-16): passed in CI run 49920051643, attempt 1 (`cluster` 248/248), on the first try.
- Progress (Story 4.6 close, 2026-12-18): failed in CI run 50184389572, attempt 1 (`cluster` 259/260; API p95 3.96 s over 22 requests, 1.58 s of it the idle test network), so `ci-gate` was red; `fast`, `codeql` and `e2e` passed. No agent code changed in Story 4.6. All jobs were re-run (attempt 2), as in the Story 4.5 close. Attempt 2 failed the same way (p95 3.82 s, idle floor 0.90 s). Change `oryoovtn` (`8cee0796`) then ran this test in a test group with the bundle import tests (`db-load`, one at a time). CI run 50202400593 attempt 1 failed it again (p95 3.28 s, idle floor 1.54 s) with no import test beside it, so the import load was not the cause; attempt 2 passed it (89 s) and `cluster` 260/260. Four failures in five runs on the night of 2026-12-17: the floor subtraction does not hold on a slow lab. The decision for Daniel stays open.
- Also (Story 4.8 close, 2026-12-19): it failed again in CI run 50465969405, attempt 1 (`cluster`, p95 3.00 s over 25 requests, 1.18 s of it the idle test network; 200 of 262 tests slow on a loaded lab). Attempt 2 passed 262/262.
- Also (Story 4.9 close, 2026-12-20): it failed again in CI run 50561285516, attempt 1 (`cluster` 267/268; API p95 3.49 s over 24 requests, 2.01 s of it the idle test network; 212 of 268 tests slow). No agent code changed in Story 4.9. The failed jobs were re-run (attempt 2).
- Also (Story 4.10 close, 2026-12-20): it failed in CI run 50646725573 (two `cluster` jobs at the same time) and in CI run 50655238068, attempt 1 (`cluster` 287/288 in 3,799 s; API p95 4.33 s over 19 requests, 2.44 s of it the idle test network; 236 of 288 tests slow). No agent code changed in Story 4.10. The failed jobs were re-run; attempt 2 passed (`cluster` 288/288).
- Progress (2026-12-21, CI run 50873461477 on `cf8f584ed59f`, the DW-178 fix and the approved Correct Course): `cluster` failed this test in both attempts: attempt 1 294/295 (API p95 2.23 s, 1.08 s of it the idle test network, so 1.14 s above the floor); attempt 2, after one rerun of the failed job, 294/295 again (p95 2.96 s, floor 1.85 s, 1.11 s above). Each other test passed, the CVE List tests of the fix included; `fast`, `codeql` and `e2e` passed. `ci-gate` is red for `cf8f584ed59f`. No product code of the agent port or the cluster API changed. A `perf:reeval` run (another namespace) ran on the same lab during both attempts. The loop does not rerun it a third time: a decision for Daniel (move the 1 s check to the in-cluster driver, as Recommendation 1 of the Epic 3 trace says, or mark the test as a load test outside `ci-db`).
- Progress (2026-12-22, attempt 3 of CI run 50873461477, one more rerun that Daniel asked for, on a quiet lab): this test failed for the third time (API p95 2.25 s, 1.08 s of it the idle test network). It failed in each attempt on `cf8f584ed59f`, also with no `perf:reeval` on the lab. A rerun no longer gives a green `ci-gate` for it: the settle (the in-cluster driver, or a load test outside `ci-db`) is now needed before `main` can move.
- Progress (2026-12-22, in-cluster measurement): the same test program (built in the dev container from `krnnkzzz`) ran in a Pod of the dev namespace (4 CPUs) against a test database Pod at its Pod IP, with no port-forward; four runs. The ten 500-container snapshots were stored in 0.67 to 0.85 s; the idle floor was 11 to 14 ms (1.1 to 2.5 s through the CI tunnel); the reads during the storm took 17 to 198 ms. So the API meets the 1 s bound by a wide margin, and the CI failures measure the tunnel. The test as written cannot pass in-cluster either: the storm ends after 4 to 6 reads, below its own minimum of 8 (`agent_reconnects.rs:207`), so a p95 of it needs a new design (repeated storms until at least 100 reads, no floor subtraction) and a gated place that runs it in-cluster. Daniel decides the place.
- Progress (2026-12-22, Daniel chose option 1: no tunnel in CI): `ci:cluster` sets `ARMOURY_TEST_DB_ACCESS=pod-ip`, so `check/test-db` connects to the test database Pod by its Pod IP after a 10 s TCP check (an unreachable IP fails the step before `cargo`); the workstation keeps `port-forward`. D6 of `docs/agent-readiness.md` records it. The storm test now repeats storms (new pod UIDs each time, so each storm ends and adds 5,000 rows) until 4 readers made at least 100 requests, takes the raw p95 with no idle floor, and checks the 1 s bound only with `pod-ip`; in CI any other access fails the test. Task tests: `check.test.mjs` (only `ci:cluster` sets `pod-ip`; fails without the line) and `cluster-context.test.mjs` (no Pod IP and a bad value fail before `cargo` and delete the Pod). Runs: workstation through the tunnel, 109 requests in 5 storms, p95 3.67 s, bound not checked (as designed); in the cluster by Pod IP, three runs: p95 599, 663 and 660 ms over 160, 113 and 112 requests, slowest 849 ms. So the bound holds with about 35 % margin, less than the single-storm reads (17 to 198 ms) suggested. Open: whether the ARC runner reaches Pod IPs; the next CI run answers it. If it does not, the step fails with "is not reachable", and option 2 (an in-cluster test container) is the way.
- Resolution (2026-12-22, CI run 51103246660 on `2f5bf34866e6`): the ARC runner reaches the test database at its Pod IP (`10.245.0.208:5432 (pod-ip)`), so the open question above is answered. `ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` passed in 9.3 s with the raw 1 s bound; in CI the test fails in any other access mode, so the bound was checked. `cluster`: 295 of 295. The workstation run keeps the tunnel and does not check the bound.

## DW-130: The agent port's connection cap is one budget for all peers and has no served test

- Status: open
- Owner: `control-plane/src/agentgw/listener/` (the next change of the agent port's connection budget or its shutdown; the epic 3 decision report lists it for Daniel); was Story 3.4
- Source: Story 3.3, Build review (2026-12-09)
- Severity: medium
- Detail: `MAX_CONNECTIONS` (256, `control-plane/src/agentgw/listener/mod.rs`) takes its slot before the TLS handshake, so about 256 idle clients without a certificate, renewed every 10 to 30 s, make enrolled agents wait in the accept backlog. Before Story 3.3 the port had no cap at all. The review patch logs a warning when no slot is free. Not done: a separate, smaller budget for connections without an admitted certificate; a served test that holds 256 connections and sees the 257th wait, then pass after one closes (macOS keeps 256 file descriptors by default, so the test needs a lower test-only cap); a served test that the control plane exits at SIGTERM while the agent CA is not open (the code now races the CA open with the stop); and a test that an enrol request in flight at SIGTERM still gets its answer (the drain uses hyper's graceful shutdown; only the drain limit has a test, `agent_port_limits.rs::sigterm_closes_an_unfinished_request_at_the_drain_limit`). Story 3.4 Build (2026-12-10): the long-poll route adds HTTP/1.1 requests on the same capped connections and changes no budget; not in this story's ACs, so the close stage re-owns it. Story 3.4 Build review (2026-12-10): the route answers 401 to a caller without a certificate, and 503 at shutdown, before it reads the body (served test `agent_port_limits.rs::a_long_poll_report_without_a_certificate_is_refused_before_its_body`); a certified caller can still hold up to 16 MiB for 90 s per connection. The long-poll 503 at shutdown has no served test (`poll.rs` `gate`; a request handled after the stop signal is a timing race), the same gap as the SIGTERM tests above. Story 3.4 code review (2026-12-10): a certificate revoked on an open connection is now refused before its body too (403; served test `agent_long_poll_limits.rs::a_certificate_revoked_on_an_open_connection_is_refused_before_its_body`). Still without a served test: the snapshot bound on long-poll, where the wait for one of the 2 slots counts against the 90 s request deadline, so a long wait ends in 408 and the agent lists and uploads again (the gRPC stream waits without that limit; `agent_snapshot_bound.rs` and `agent_reconnects.rs` use the gRPC stream only); and both long-poll 503 answers at shutdown (the `gate` and the closed snapshot slots).
- Progress (Story 3.4 TEA test review, 2026-12-10): registry row H1 in the Story 3.3 test `sigterm_closes_an_unfinished_request_at_the_drain_limit` (`control-plane/tests/agent_port_limits.rs:203`): a fixed 1 s wait between the trickled enrolment and SIGTERM. If the request is not in flight after 1 s, the test passes without the drain of an unfinished request. Fix with the SIGTERM tests of this entry: wait for a signal that the port holds the request. The long-poll 503 at shutdown and the snapshot bound on long-poll still have no served test (unchanged).
- Owner change (Story 3.4 close, 2026-12-10): not in the Story 3.4 ACs, and no later story of Epic 3 changes the agent port's limits. Still open: a separate budget for peers without a certificate, the served tests of the connection cap, of SIGTERM while the CA is not open and of an enrolment in flight at SIGTERM, both long-poll 503 answers at shutdown, the snapshot bound on long-poll, and the fixed 1 s wait at `agent_port_limits.rs:203`. It moves to the listener code, and the next change there settles it. Severity stays medium.

## DW-131: No test runs a migration against rows from before it

- Status: open
- Owner: `control-plane/migrations` (the first story that needs a migration test harness)
- Source: Story 3.4, Build review (2026-12-10)
- Severity: low
- Detail: Every database test migrates an empty schema (`#[sqlx::test(migrations = false)]` and the full migrator), so no test shows that `0020_agent_transport.sql` backfills existing `agentgw.heartbeats` rows as `grpc`, or that `0021_agent_transport_default.sql` lets the previous binary's `INSERT` without a transport pass during an upgrade or after a rollback. `rg "0020|migrate_to|target_version" control-plane/tests` finds nothing. Only the dev deployment ran `0020` on existing rows (spec Change Log). Settle: a harness that migrates to version N-1, writes rows as the old code does, then migrates to N and asserts the rows and the old statements. Story 3.4 code review (2026-12-10): `agent_transports.rs::each_transport_is_recorded_on_the_cluster` now runs the previous binary's `INSERT` (no transport) on the migrated schema and reads `grpc`, so the default of `0021` has a test; the backfill of rows from before `0020` still has none.

## DW-132: Under `auto`, an early status from the port moves a healthy agent to long-poll, and a stream that the network drops never falls back

- Status: open
- Owner: `agent/src/report/transport.rs` (Daniel decides: the rule is the frozen Selection decision of Story 3.4; the epic 3 decision report lists it)
- Source: Story 3.4, code review (2026-12-10)
- Severity: low
- Detail: `falls_back` treats every gRPC stream that fails within `HEALTHY` (60 s) alike, as the Selection decision says. So a status that the port sends over a working HTTP/2 stream (`UNAVAILABLE` at a shutdown, `INTERNAL` for a database error, `PERMISSION_DENIED`) also starts a long-poll session when the stream was younger than 60 s, for example after two control-plane restarts in a row. The session then stays until it fails (the `ponytail:` in `transport.rs`), and Settings → Connections shows "HTTPS long-poll" on a network that passes HTTP/2; the data is the same, at one new TLS connection for each quiet heartbeat. The opposite case: the channel's keep-alive is 60 s with hyper's 20 s timeout, so a stream that the network drops without a reset ends after about 80 s, above `HEALTHY`, and `auto` never tries long-poll there. The README says how to return to gRPC (restart the agent Pod). Settle: fall back only for a failed connect or a status that tonic built from a transport error (`status.source().is_some()`), make keep-alive plus timeout shorter than `HEALTHY`, and end a long-poll session after a period so that the next reconnect tries gRPC; `fallback_tests.rs` then needs a port that resets the stream.

## DW-133: A running platform-manifest or mirror digest never matches the indexed digest

- Status: open
- Owner: `control-plane/src/inventory/registry/` (the enumeration that records an image's digest; the epic 3 decision report lists it)
- Source: Story 3.5, Build (2026-12-10)
- Severity: medium
- Detail: Reconciliation matches a running row to an `image` artifact by digest equality only (the frozen match rule). Enumeration records only the digest that a tag resolves to, which for a multi-platform image is the index (manifest list) digest. The kubelet reports the digest of the image it pulled (`imageID`), which can be the per-platform manifest digest, or the digest under a mirror or pull-through cache; such a row reads `unmatched` and its artifact reads Not deployed, although the same image runs. Story 3.6 counts unmatched rows as a coverage gap, so the miss is visible, not silent. Settle: record the platform manifest digests of each index at enumeration (`inventory.artifacts` or a child table) and let the match rule accept them, with a served test that runs a platform digest of an indexed tag.


## DW-134: Software groups every running row on each list and detail read, and no load test has running rows

- Status: open
- Owner: `perf/scale-anchor/` (a release-build run with a reporting fleet of running rows; the epic 3 decision report lists it); was Story 3.6
- Source: Story 3.5, Build review (2026-12-10)
- Severity: medium (unverified)
- Detail: `inventory/software/deployment.rs` `runtime` groups every `agentgw.containers` row with a digest, ended rows included. `store::page` runs it twice per list request (the counts and the page), and `store::detail` selects from the same `listed` CTE, so one detail read groups them too. The `ponytail:` named the scale anchor as its trigger, but `perf/scale-anchor/driver.mjs` seeds no cluster, heartbeat or running row, so `runtime` stays empty there and the list p95 cannot show the cost. Also, `containers_digest` (migration `0022`) indexes ended rows, unlike the open-row indexes that DW-126 describes. Settle: measure `listArtifacts` and `getArtifact` p95 with a reporting cluster and a fleet-sized set of open and ended rows (seed them in the anchor or in the Story 3.6 run); if the p95 misses, compute the counts and the page in one statement, restrict the detail to its digest, or store a per-digest summary.
- Measured (Story 3.6 Build, 2026-12-10, T7): on the `mise run dev` deployment (a debug build under `cargo watch`, 473 artifacts in scope, 76 images), as the owner login: 10 enrolled clusters (8 reporting, 1 stale, 1 disconnected), 5,000 open and 50,000 ended rows over the 76 image digests (all matched), 34 unmatched digests and 250 unresolved open rows; p95 of 50 sequential requests each, then the seeded rows deleted. Before → after: `GET /api/v1/artifacts` 163 → 537 ms (median 139 → 474), `GET /api/v1/artifacts/{id}` (a deployed image) 162 → 513 ms (median 128 → 465), `GET /api/v1/posture` 825 → 975 ms (median 399 → 516). `EXPLAIN ANALYZE`: one `runtime` CTE 69 ms (the list runs it twice), the posture's runtime read 96 ms. All below the NFR3 p95 of 1 s on a debug build; the posture p95 is near it, mostly from its other parts (825 ms before any running row). For the close: resolve, or move to `perf/scale-anchor/` with these numbers for a release-build run.
- Also (Story 3.6, Build review, 2026-12-10): the T7 seed (10 clusters, 55,000 rows by the owner login) and the timing loop were run by hand and not committed, so a release-build run in `perf/scale-anchor/` has no script to start from; the driver still seeds no cluster, heartbeat or running row. Settle with the move: commit the seed and timing as part of `perf/scale-anchor/`.
- Owner change (Story 3.6 close, 2026-12-10): measured, not settled. The T7 numbers above are all below the NFR3 p95 of 1 s, but on a debug build, by hand, and with the posture p95 near the limit (975 ms). No Story 3.6 AC asks for a load test, and no later Epic 3 story has one. It moves to `perf/scale-anchor/`: seed clusters, heartbeats and open and ended running rows in the driver (the Also line above), measure `listArtifacts`, `getArtifact` and `getPosture` p95 on a release build, and apply a fix from the Detail if the p95 misses. Severity stays medium.

## DW-135: AC 2's unmatched count for coverage reporting is Story 3.6's posture work

- Status: resolved
- Owner: Story 3.6 (`provenance.coverage` includes the unmatched and runtime counts)
- Source: Story 3.5, Build review (2026-12-10)
- Severity: medium
- Detail: Story 3.5 AC 2 says an unmatched running digest is recorded "and counted for coverage reporting". Story 3.5 records each running row's match (`RunningContainer.match`, by the one rule `inventory::running_match`), and its frozen Never excludes posture coverage counts (Story 3.6). No query or API field counts unmatched or unresolved rows yet. Settle in Story 3.6: count them with `running_match` (open rows of clusters that are not revoked) into `provenance.coverage` and the gap row, with a served test.
- Build (Story 3.6, 2026-12-10): `posture/runtime.rs` counts them with `running_match` over the copies into `provenance.coverage.runtime` (`unmatched`, `unresolved`), the `unmatched` gap row and the caveats; served test `posture_runtime.rs::a_quiet_cluster_and_unmatched_digests_are_gaps_with_caveats`. Ready to resolve at the close.
- Resolution (Story 3.6 close, 2026-12-10): `GET /api/v1/posture` counts unmatched and unresolved running rows (open rows of clusters that are not revoked, by `running_match`) in `coverage.runtime`, with the `unmatched` gap row and the caveats. The served test passes in `cluster` (199 of 199) of CI run 48578952946 on `5a2b75e4b1b8`, and `ci-gate` is green.

## DW-136: `check:workflows` fails on a host with a stray `shellcheck` shim

- Status: open
- Owner: `mise-tasks/check/workflows` (gate step; a pin change in `mise.toml` is Daniel's decision)
- Source: Story 3.5, Build (2026-12-10)
- Severity: medium
- Detail: `actionlint` runs `shellcheck` when one is on `PATH`. On this workstation `~/.local/share/mise/shims/shellcheck` exists (a global install of `shellcheck` 0.12.0, outside this repository) but no version is set for this project, so the shim exits 1 and `mise run check` fails at `workflows` ("No version is set for shim: shellcheck"). `mise.toml` pins `actionlint` but not `shellcheck`, so the gate's result depends on what else is installed on the host. With `MISE_SHELLCHECK_VERSION=0.12.0` the step runs `shellcheck` and passes. Settle: pin `shellcheck` in `mise.toml` (then CI runs it too), or run `actionlint` with `-shellcheck=` so it never uses an unpinned tool.
- Also (Story 4.5, Code Review, 2026-12-13): the plain `mise run check` failed at `workflows` again with the same message; the gate ran with `MISE_SHELLCHECK_VERSION=0.12.0`.
- Also (Story 4.5 close, 2026-12-13): the same failure again; the close-stage gate and the push gate ran with `MISE_SHELLCHECK_VERSION=0.12.0`.
- Also (Story 4.12 Build, 2026-12-17): the same failure again on plain `mise run check:workflows`; the Build gate ran with `MISE_SHELLCHECK_VERSION=0.12.0` and passed.

## DW-137: "As of 14:02" names no day, so data that is days old reads as today

- Status: open
- Owner: `web/src/lib/software/deployment.ts` (`clock`; the next change of the "as of" words, with UX)
- Source: Story 3.6, Build review (2026-12-10)
- Severity: low
- Detail: `clock()` formats only the hour and minute. Story 2.11 uses it for the line 2 of an unreachable connection's software ("As of 14:02 · registry"), and Story 3.6 for the copies of a stale or disconnected cluster ("As of 14:02 · prod-eu-west · 4 copies", Where it runs "· as of 14:02"). A cluster or connection that has been quiet for more than a day still reads "As of 14:02", which looks like today. Home's gap rows give the age in words ("has not reported for 2 days"), so the age is on screen, but not on the row. Settle: add the day when the time is not today in the reader's time zone (for example "As of 3 Dec, 14:02"), with a unit test, and confirm the words with UX (EXPERIENCE writes "as of 14:02").

## DW-138: The minute-29 port-forward loop has no test, and its cleanup can leave one `kubectl`

- Status: open
- Owner: `mise-tasks/perf/minute-29` (the next change of the perf task)
- Source: Story 3.6, Build review (2026-12-10)
- Severity: low
- Detail: Story 3.6 runs `kubectl port-forward` in a loop that binds again on the first port, because the `agent` step's `okteto deploy` restarts the control plane. `minute-29.test.mjs` has a `kubectl` shim that prints one forward and exits, and no case checks that a second forward reuses the first port (removing `bind="$bound:8080"` fails no test). In `cleanup`, `pgrep -P` runs before `kill`, so a `kubectl` that the loop starts between them can outlive the task. The committed pass row (2026-12-10T14:20Z) exercised the loop. Settle: run the loop in its own process group and kill the group (or trap TERM in the subshell), and add a shim mode that exits once and asserts the port of the second forward.

## DW-139: Two `tools` timing tests failed once when the host was under load

- Status: open
- Owner: `control-plane/src/tools/tests.rs`
- Source: Story 3.6, close stage (2026-12-10)
- Severity: low
- Detail: The first `mise run check` of the Story 3.6 close failed at `test-rust` (305 of 307): `tools::tests::a_run_past_its_timeout_is_killed_and_reported` (`tests.rs:86`) and `tools::tests::dropping_a_running_run_kills_the_tool` (`tests.rs:147`) could not read the `pid` file ("No such file or directory"). Each test gives the fake tool 500 ms, and the tool writes `pid` as its first command; the host load average was 15 at the time. The unchanged second run passed 307 of 307, and Story 3.6 changes nothing in `tools`. Settle: wait for the `pid` file (with a bound) before the timeout starts, or make the timeout start after the spawn is proven, so that a slow spawn cannot fail the test; never lengthen the assertion only to pass.
- Progress (Story 4.14 close, 2026-12-23): `dropping_a_running_run_kills_the_tool` failed once more in `mise run check`, beside the image build of `mise run dev`. The next run alone passed 487 of 487.

## DW-140: Low test gaps that the Epic 3 trace found in criteria that are FULL

- Status: open
- Owner: the next change of each named file (`control-plane/tests/agent_gateway.rs`, `agent/`, `web/src/routes/(app)/home.test.ts`, `web/e2e/agent.spec.ts`)
- Source: Epic 3 trace (2026-12-10), `_bmad-output/test-artifacts/traceability/epic-3-trace.md` "Weak spots"
- Severity: low
- Detail: (1) No test presents an expired client certificate of the agent CA on the agent port (Story 3.1 AC 2). (2) No guard checks that the agent crate has no scanner dependency (Syft, Grype or an SBOM library); only the protocol shape proves Story 3.2 AC 5. (3) The `href` of the `not_reporting` and `unmatched` gap rows is not asserted; the tests read the link kind and the label (Story 3.6 AC 2). (4) The transport words in Settings → Connections have a component test only; both `agent.spec.ts` tests read the API (Story 3.4 AC 3). Each spec's `## AC-to-test` table also has errors (the trace JSON lists them); closed specs were not edited. Settle: add each test when its file next changes.

## DW-141: The Grype DB archive cap and archive error paths have no test

- Status: open
- Owner: `control-plane/src/feeds/update.rs` (the next change to `download`; was Story 4.6)
- Source: Story 4.1, Build review (2026-12-10)
- Severity: low
- Detail: `control-plane/src/feeds/update.rs::download` refuses an archive above `ARCHIVE_LIMIT` (2 GiB) by `Content-Length` and while it streams, and refuses a non-2xx answer. No test reaches these paths: the limit is a private constant and the test stub (`tests/blackbox/grype_listing.rs`) serves only small or tampered archives. The checksum check already blocks activation, so only the disk-fill risk of the `feeds` emptyDir stays. Upgrade path: pass the limit as a parameter, as `inventory/packages::download` does, and add stub modes (large `Content-Length`, archive 404).
- Progress (Story 4.5, Build, 2026-12-12): `bundle create` reuses `feeds/update.rs::download` (now `pub(super)`) unchanged, so the gap and its owner stay.
- Progress (Story 4.6 close, 2026-12-17): owner moved from Story 4.6. The import reads the Grype archive from the verified bundle and reuses `import` and `record`, not `download`, so it neither reaches nor changes the cap and the non-2xx path. The gap stays with the next change to `download`.

## DW-142: The AGENTS.md layout still describes the Story 2.4 Grype DB fetch

- Status: resolved
- Owner: `AGENTS.md` (the next change that edits it, or the Story 4.1 close)
- Source: Story 4.1, Build review (2026-12-10)
- Severity: low
- Detail: `AGENTS.md` line 30 (`src/feeds/`) says the DB is "fetched at a connected start". Since Story 4.1 the feeds capability reads the listing and updates on a schedule (`listing.rs`, `update.rs`, `schedule.rs`), checks the archive SHA-256 and keeps the current and previous versions. The Build review defers edits to agent-context files.
- Resolution (Story 4.1 close, 2026-12-10): the `src/feeds/` row of the `AGENTS.md` layout now names `listing.rs`, `update.rs` and `schedule.rs`: the scheduled listing (connected mode), the archive SHA-256, `grype db import`, activation by rename, the current and previous versions and the reported failure.

## DW-143: Exposure answers must read the effective evaluation and show "Answered N min ago"

- Status: open
- Owner: Story 6.3 (the Exposure answer and table)
- Source: Story 4.2, plan (2026-12-11)
- Severity: low
- Detail: Story 4.2 AC 5 names "Answered N min ago" on Exposure after a re-evaluation. Exposure is an empty surface until Story 6.3 (`web/src/routes/(app)/exposure/+page.svelte`), so Story 4.2 provides the effective evaluation (`scan.evaluations`: a done scan's own DB version and time, or the latest finished re-evaluation run's version and finish time) and shows it on Software detail and in the posture provenance. Settle: Story 6.3 reads `scan.evaluations` for the answer's time, never `scan.scans.evaluated_at` alone.
- Progress (2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md, approved by Daniel): Story 4.2 AC 5 now says that Exposure answers arrive in Story 6.3, which shows "Answered N min ago". The owner stays Story 6.3.

## DW-144: The delta-against-full equivalence has no real-data check yet

- Status: resolved
- Owner: `control-plane/src/inventory/sbom/keys.rs` (the next change to the match keys, for example the DW-181 selection fix, runs this check first)
- Source: Story 4.2, Build (2026-12-11)
- Severity: medium
- Detail: AC 2's equivalence test (`control-plane/src/reeval/tests.rs::delta_and_full_rescan_give_the_same_findings`) runs the real selection on a model fleet and model DBs, so it shows that the selection rule is sound, not that the match keys cover every key Grype 0.122.1 matches on with real data. The planned dev check needs two consecutive DB folders; the Build's `dev:migrate` restart removed the 10 Dec folder, so the first dev run was `full`. Settle: after the next real delta run in dev (`reeval.runs.mode = 'delta'`), save `scan.findings`, enqueue a scan for every done artifact (a full rescan on the same DB), and compare the findings; any difference names a missing key kind in `inventory/sbom/keys.rs`.
- Moved (Story 4.2 close, 2026-12-11 19:00 UTC): the dev Pod still holds one DB folder (`v6.1.10_2026-12-11T06:24:32Z`), so no delta run exists yet. Story 4.8 measures delta runs on real DBs and owns this check.
- Moved (Story 4.8 close, 2026-12-19): not settled. The Story 4.8 full re-check ran on DB C, not on B, so its findings cannot be compared with the delta run on B. A narrower selection (DW-181, DW-146) changes the match keys, and that change needs this real-data check most, so the entry moves to `keys.rs`.
- Progress (Epic 4 trace, 2026-12-21): Story 4.2 AC 2 is UNIT-ONLY in the trace (gap G1, rated P0: an SBOM that the selection misses reads as evaluated on the new DB). The equivalence test uses a hand-written matcher and its own copy of the selection rule (`reeval/tests/mod.rs::selected`); only `package_keys` and `delta::parse` are product code. A served test that compares `scan.findings` after a delta run and after a full run closes the gap.
- Resolution (2026-12-22): settled in two ways. (1) Real data, on the workstation: the full pinned DBs A and B of `perf/reeval/databases.json` (a 7-day delta) and Syft 1.57.2 SBOMs of 14 real images (debian, alpine, ubi, ubuntu, node, python, zookeeper, tomcat, podinfo, traefik, ruby, php, chainguard nginx, amazonlinux). Grype 0.122.1 found 677 findings that differ between A and B (242 added, 26 removed, 409 changed). The real `grype db diff` (11 min; 15,992 keys and 38,405 IDs, the product's own counts) names each one by a key of its own package: 0 missed. The check used a Python copy of `package_keys`. No Java or Python-package finding changed in that week, so those two rest on the unit tests. (2) In the gate: `control-plane/tests/reeval_equivalence.rs::a_delta_and_a_full_rescan_store_the_same_findings` serves the binary with the real Grype, the same two DBs pruned to the records of 16 one-package SBOMs, the product's selection SQL and keys. After the delta run it scans every artifact again and compares every stored column. The delta selects exactly the 13 cases that change. Without the purl `upstream` key the test fails and names `deb-added` and `rpm-added`.

## DW-145: A re-evaluation whose diff keeps failing never falls back, and the diff phase is not shown

- Status: resolved
- Owner: `control-plane/src/reeval/` (the next change to `start_new`, with DW-180 and DW-148)
- Source: Story 4.2, Build review (2026-12-11)
- Severity: medium
- Detail: `control-plane/src/reeval/mod.rs::start_new` records nothing until `grype db diff` (17.6 min in dev) and its parse succeed. The Build review patch adds a growing backoff (60 s up to 1 h) between failed starts, but a diff that always fails (a timeout, a full `/tmp`, a schema that `delta::parse` refuses) never ends in a `full` run, so the fleet stays on the old DB. Neither the failure nor the running diff appears in posture: `checking.active` stays false until the run row exists, and only the generic "scanned with an older vulnerability database" caveat shows. Settle: after N failed diffs start a `full` run; hold the diff phase and the last failure (like `feeds::UpdateFailure`) and show them in `checking` and `provenance.caveats` with the Story 4.7 staleness rules.
- Moved (Story 4.7 close, 2026-12-18): outside the Story 4.7 ACs (plan, "Open deferred work"). Story 4.7 delivered the caveat rules it names (`posture/caveats.rs`, a feed's `last_failure`); Story 4.8 runs real delta re-evaluations on real DBs and owns the fallback and the diff phase.
- Progress (Story 4.8 Build, 2026-12-18): a failed copy of a DB for the diff (`reeval::Error::Copy`, e.g. a full `/tmp`) also retries with the growing backoff and never falls back to a `full` run, like a failed diff.
- Moved (Story 4.8 close, 2026-12-19): Story 4.8 measured the diff (27m 48s online, 23m 31s by bundle) but did not add the fallback or show the diff phase: that code is outside its ACs. The next change to `reeval` owns it with DW-180.
- Resolution (Story 4.15 Build, 2026-12-23): no run computes a diff any more, so none can fail or hide. A start that fails is tried again with a growing backoff (`reeval_fallbacks.rs::a_failed_start_records_no_run_until_it_succeeds`).

## DW-146: How much a daily delta selects, and how much storage its rescans add, is not measured

- Status: superseded
- Owner: Story 4.8 (prove one-hour re-evaluation at the scale anchor)
- Source: Story 4.2, Build review (2026-12-11)
- Severity: medium (unverified)
- Resolution: Story 4.8 close (2026-12-19): measured (a 7-day delta selects 2,828 of 3,030 artifacts, 93 %; the database grew 327 MB to 373 MB), and the one-hour gate is missed. Superseded by DW-181, which holds the fix options (key by ecosystem or distro first); the object-store growth, not measured here, moves to DW-181 for its next run.
- Detail: the match keys ignore ecosystem and distro, and keep every bare name and CPE product, so selection is broad by design (over-select, never under-select). The real 10 → 11 Dec diff named 8,930 packages and about 11,000 record IDs. Each selected rescan stores a new Grype output object and a `scan.completed` entry, with no retention. Settle: on the scale-anchor fleet, record the share selected by a daily delta, the run time and the object-store growth; if the one-hour gate or storage misses, key by ecosystem or distro, or keep only changed scan outputs.
- Progress (Story 4.8 Build, 2026-12-19): the 7-day delta (Grype DBs 2026-12-09 → 2026-12-16; 15,992 match keys, 38,405 IDs) selected 2,828 of 3,030 artifacts (93 %); the diff took 27m 48s online and 23m 31s by bundle; the re-match projected 3.8 h online (`perf/reeval/record.md` row 2026-12-19T06:22Z (online)). The database grew from 327 MB to 373 MB during the online re-evaluation (object-store growth not measured). Broad selection is the main cost: keying by ecosystem or distro is the first upgrade path. Raised as DW-181.

## DW-147: The AGENTS.md migrations line does not name the `reeval` schema

- Status: resolved
- Owner: `AGENTS.md` (the Story 4.2 close, or the next change that edits it)
- Source: Story 4.2, Build review (2026-12-11)
- Severity: low
- Detail: `AGENTS.md` "Layout", `migrations/` row, lists the `evidence`, `inventory`, `feeds`, `scan` and `agentgw` schemas; migration 0024 adds `reeval` (runs and their selection), `inventory.sbom_match_keys`, `scan.resolved_findings` and the `scan.evaluations` view. The Build review defers edits to agent-context files.
- Resolution (Story 4.2 close, 2026-12-11): the `migrations/` row of the `AGENTS.md` layout now names `reeval` (runs and their selection), `inventory.sbom_match_keys`, `scan.resolved_findings` and the `scan.evaluations` view.

## DW-148: The failed-diff re-evaluation test waits real backoff time, close to its own limit

- Status: open
- Owner: `control-plane/src/reeval/` (the next change to the re-evaluation backoff or tick, with DW-145 and DW-180)
- Source: Story 4.2 close (2026-12-11), CI run 48854753002 on `6c85ec3c7118`
- Severity: low
- Detail: `control-plane/tests/reeval_fallbacks.rs::a_failed_diff_records_no_run_until_it_succeeds` took 252.6 s in the `cluster` job of CI run 48854753002 (attempt 1). It makes two diffs fail, then waits for the run with a 300 s limit, because `reeval/mod.rs` waits the fixed `inventory::backoff` (60 s, then 120 s) and a 30 s tick between starts. So the margin is about 47 s on a loaded lab. Settle: let the served binary take a shorter re-evaluation backoff and tick (a setting like the other `ARMOURY_TEST_*` knobs), so the test does not depend on wall-clock time near its limit. Do not raise the 300 s limit.
- Moved (Story 4.8 close, 2026-12-19): Story 4.8 changed only `reeval/delta.rs` (the DW-179 copy), not the backoff or the tick, and a new test setting is outside its ACs. The entry moves to the next change of the re-evaluation loop.

## DW-149: Findings scanned before Story 4.3 show "CVSS not recorded yet" until a rescan

- Status: resolved
- Owner: Story 4.4 (OSV and CNA record enrichment, which adds CNA CVSS beside the Grype record's)
- Source: Story 4.3, Build review (2026-12-11)
- Severity: medium
- Detail: Migration 0025 adds `scan.findings.cvss`; NULL means the finding was stored before the scan kept CVSS, and the technical-details block says "not recorded yet". Only a rescan fills it (a new digest, a feed-delta selection or Check again), so software that no delta selects keeps NULL for a long time. Each scan's Grype JSON is in the object store (`scan.scans.output_key`), so a one-time backfill could fill the column from it without a rescan (one history version per finding). Settle in Story 4.4: a backfill from the stored output, or the CNA CVSS that 4.4 joins at read time makes the Grype value secondary.
- Resolution (Story 4.4 close, 2026-12-12): settled as the Boundaries decided, with no backfill. Issue reads join the CNA CVSS (`details.cna`) and the OSV severity (`details.osv`) at read time, each with its own label, version and retrieval time, so a finding without a stored Grype CVSS still shows a score from its CVE record. On the dev deployment, 1,994 of 2,000 issues had `details.cna` (spec Change Log, Build verification). The Grype value stays "not recorded yet" until a rescan, which is now a secondary source. Pushed on `0c37fa17`, CI run 48999384455 green.

## DW-150: The raw KEV and EPSS documents are not kept

- Status: resolved
- Owner: Story 4.5 (offline feed bundle format and creation)
- Source: Story 4.3, Build review (2026-12-11)
- Severity: medium
- Detail: An activation keeps the checksum, URL, version, published time and entry count in the `enrichment.*.activated` ledger entry (`payload_digest` is null), and only the current snapshot's entries in `enrichment.kev` and `enrichment.epss`. An auditor cannot check an entry against its bytes or see what an earlier snapshot listed, except from the public source's own archive. Settle in Story 4.5: store each document in the content-addressed object store under its checksum and set `payload_digest`, if the bundle or the audit needs the bytes; else record the decision in the architecture.
- Progress (Story 4.5, Build, 2026-12-12): architecture "Offline feed bundles" item 8 holds in the code: a bundle carries each source's own bytes with their SHA-256 in the signed manifest; the instance keeps no raw document. To resolve at the story close.
- Resolution (Story 4.5 close, 2026-12-13): decision recorded in `architecture.md` "Offline feed bundles" item 8: a bundle carries each source's own bytes, with their SHA-256 in the signed manifest, and the instance keeps no raw document. CI run 49159294392 attempt 2 is green on `c428ddbc`.

## DW-151: `AGENTS.md` layout lacks the enrichment module, schema and CVSS column

- Status: resolved
- Owner: Story 4.3 close stage
- Source: Story 4.3, Build review (2026-12-11)
- Severity: low
- Detail: `AGENTS.md` "Layout" has no `src/enrichment/` row (KEV and EPSS snapshots, the schedule, the alias join at read time), no `enrichment` schema or `scan.findings.cvss` in the `migrations/` row, and no `scan/grype/cvss.rs`, `lib/design/ExploitedText.svelte` or `TechnicalDetails.svelte`. The Build review defers edits to agent-context files.
- Resolution (Story 4.3 close, 2026-12-11): the `AGENTS.md` layout has a `src/enrichment/` row (KEV and EPSS fetch, validation, snapshot activation with its ledger entry, the schedule, the alias join at read time), `grype/cvss.rs` in the `src/scan/` row, the `enrichment` schema and `scan.findings.cvss` in the `migrations/` row, and `design/ExploitedText.svelte` and `design/TechnicalDetails.svelte` in the `src/lib/{...}/` row.

## DW-152: OSV full-mirror mode has not run against the real `all.zip`

- Status: resolved
- Owner: Story 4.5 (offline feed bundle format and creation, which carries the OSV records)
- Source: Story 4.4, Build review (2026-12-12)
- Severity: medium (unverified)
- Detail: `ARMOURY_OSV_MODE=full` downloads `https://osv-vulnerabilities.storage.googleapis.com/all.zip` (3,334,439,643 bytes on 2026-12-12) and refuses the whole mirror when one record fails validation, exceeds its size cap or repeats an ID. Only a two-record stub exercised it; the dev run used fleet mode. Settle: run full mode once on `mise run dev` (or parse the real archive with the same code) and record the record count, the time and the memory; widen the validation if a real record is refused.
- Progress (Story 4.5, Build, 2026-12-12): run on the workstation (a connected machine) with `armoury bundle create` and no scope, which validates `all.zip` with the same `osv::records` parser. The real `all.zip` (3,352,366,229 bytes) was refused: `UBUNTU-CVE-2010-10005` has a `severity[]` entry without `type`. Widened: `osv::parse` drops such an entry (no label; a missing `score` still refuses), with a unit test. After it, all 2,700,073 records parse (largest member 19.8 MB under the 32 MB cap, no repeated name; 13.7 min in a debug build), and the complete bundle (4,273,330,176 bytes) took 46 min including about 25 min of downloads, 836 MB peak RSS (debug build). Not run: the online full mode on `mise run dev` itself (same parser). Ready to resolve at the story close.
- Resolution (Story 4.5 close, 2026-12-13): the real `all.zip` passed the `osv::records` parser after the widened `severity[]` rule (2,700,073 records; the Build progress line above). The online full mode uses the same parser, so a separate dev run adds no check of the records. CI run 49159294392 attempt 2 is green on `c428ddbc`.

## DW-153: In CI, the agent e2e specs did not see the control-plane container on the Story 4.4 commit

- Status: resolved
- Owner: Story 4.4 close stage
- Source: Story 4.4, close stage (2026-12-12)
- Severity: medium (unverified)
- Detail: In CI run 48950209286, attempt 1 (`7725ed6b`), both `agent.spec.ts` tests (`:212` gRPC, `:220` long-poll) kept `reported: false` for 240 s: the heartbeat and the agent's own Deployment row arrived, but no row for the serving control-plane Pod and its `control-plane` container. The agent reports only containers in the `running` state, and `cluster.ts::pods` keeps a Pod that failed or was evicted (it filters only `deletionTimestamp`), so `[pod]` can name a dead Pod. The same specs passed on `4034b59d` (CI run 48895534775). New in Story 4.4: the CI e2e deployment runs in connected mode, so the control plane downloads the CVE List baseline and imports about 445,000 records into the bundled Postgres (1 GiB limit) at start. The lab was under load at the same time (DW-88), and the CI namespace was deleted, so no Pod status or log is left. Hypothesis (2026-12-12, attempt 3 of the run): the baseline goes to the `/tmp` `emptyDir` (`enrichment::Source::scratch`), which uses node disk. The archive is 697,325,616 bytes (`2026-12-12_all_CVEs_at_midnight.zip.zip`), and `cve.rs` writes its inner archive beside it, so a start in connected mode uses about 1.4 GB of node disk. Under node disk pressure, the kubelet evicts the Pod with the most ephemeral use first. An evicted Pod stays in phase `Failed` with no `deletionTimestamp`, so `pods()` keeps it and the spec can wait for a container that never runs. Not proven: no Pod status is left. Settle: on the next CI run of the story commit (after DW-88), read the `e2e` result. If the specs fail again, deploy the chart in a fresh namespace in connected mode and watch the control-plane and Postgres Pods (restarts, evictions, memory) during the baseline import.
- Resolution (Story 4.4 close, 2026-12-12): the failure did not repeat. Both `agent.spec.ts` tests passed in every later CI `e2e` job on the story's code: run 48950209286 attempt 5 (14 s and 10 s), run 48980174022 (58/58), run 48986622901 (attempts 1 and 2: 53 passed, including both agent specs; only the serial a11y file stopped after `a11y.spec.ts:203`) and run 48999384455 (58/58). Attempt 1 ran on a lab with a full ARC cache volume (DW-88) and a lost test database, so a lab fault is the likely cause. The baseline disk use (about 1.4 GB in `/tmp` at a connected start) stays a fact for the chart README if an eviction is ever seen.

## DW-154: The live-region e2e test counts the Checking band's status line as a second region

- Status: resolved
- Owner: `web/e2e/a11y.spec.ts` (the next change to the a11y spec or the Checking band)
- Source: Story 4.4, close stage (2026-12-12)
- Severity: low
- Detail: CI run 48986622901 (`c41e7602`), job `e2e`, failed `a11y.spec.ts:203` ("the polite live region announces each surface by title and summary"): `locator('[role="status"][aria-live="polite"]')` resolved to 2 elements for 5 s on `/`, expected 1. `CheckingBand.svelte` has its own `role="status" aria-live="polite"` progress line (Story 2.9), and Home shows the band while software waits for its SBOM or scan, which a fresh CI install can still do when the a11y spec runs first. The product code was the same as on `7725ed6b`, where the test passed (run 48950209286, attempt 5); only Rust test files changed in between. Settle: scope the locator to the shell's `LiveRegion` (for example a `data-` attribute or its `sr-only` class), or wait until the Checking band is gone before the count.
- Progress (Story 4.4 close, 2026-12-12): attempt 2 of the run failed the same way, so the first settle option was taken in change `olxtpnwl`: the locator adds `[aria-atomic="true"]`, which only the shell's `LiveRegion` has (the Checking band line has none, and the palette's region exists only while the palette is open). The count still fails on a missing or a duplicated shell region. The same change makes `theme.spec.ts` read the admin credential one time per run: at 7 to 8 s per `kubectl` call on the slow lab API, three reads passed its 90 s limit locally (1.6 min; 42 s after the change).
- Resolution (Story 4.4 close, 2026-12-12): change `olxtpnwl` scopes the count to the shell's atomic live region and makes `theme.spec.ts` read the credential one time. Local `mise run e2e` 55/55 and CI run 48999384455 `e2e` 58/58 on `0c37fa17`.

## DW-155: `bundle create` cannot sign with a KMS key

- Status: open
- Owner: Story 10.2
- Source: Story 4.5, Build review (2026-12-12)
- Severity: medium
- Detail: Architecture "Offline feed bundles" item 6 lets `--key` take a KMS URI (Story 10.2). `signing::Cosign::run` goes through `tools::run`, which clears the environment and sets `HOME` to a run folder, so no cloud credential (for example `AWS_*`, `GOOGLE_APPLICATION_CREDENTIALS`, `VAULT_*`) reaches cosign, and a KMS URI fails. Since the Build review, `create` signs a probe before the downloads, so the failure is fast. Settle it by passing the provider's credential variables in `Invocation.env` for a KMS key, with a test against a KMS stub.

## DW-156: `bundle create` ignores proxy settings on the connected machine

- Status: open
- Owner: Story 10.2 (Armoury-published feed bundles; its workflow runs `armoury bundle create`)
- Source: Story 4.5, Build review (2026-12-12)
- Severity: medium
- Detail: `main.rs` `grype_db_source` and `enrichment_source` build their clients with `.no_proxy()`, which is right in the Pod (direct egress). `bundle create` uses the same clients on an operator machine, which can reach the internet only through an HTTP proxy. The chart README now says that `create` connects directly. Settle it by building the `create` clients from `HTTPS_PROXY`/`NO_PROXY` (a `direct: bool` on the two constructors), with a black-box test through a CONNECT proxy stub.
- Progress (Story 4.6 close, 2026-12-17): owner moved from Story 4.6. The import runs in the Pod and downloads nothing, so it did not change `create` or its clients (the constructors are now `feeds::Source::from_env` and `enrichment::Source::from_env`, DW-159). The chart README still says that `create` connects directly. No later Epic 4 story changes `create`, so the next change to it owns this.
- Progress (Story 4.9 close, 2026-12-20): owner moved from the next change to `create`. Story 4.9 changed `create` only to add the `end_of_life` component (`feeds/bundle/create.rs`, `sources/mod.rs`); its clients still use `.no_proxy()`, and the chart README still says that `create` connects directly. A proxy setting is outside the Story 4.9 ACs. Story 10.2 is the next planned story that runs `create`, so it owns this.

## DW-157: A fleet bundle does not carry the OSV IDs that OSV does not have

- Status: resolved
- Owner: Story 4.6
- Source: Story 4.5, Build review (2026-12-12)
- Severity: medium (unverified)
- Resolution (Story 4.6 close, 2026-12-17): the import records no OSV misses; architecture "Offline feed bundles" item 4 says so ("a scope ID without a record in the bundle is asked again online, as a new alias is, and an air-gapped instance never asks"), so the bundle format stays at its version. Plan decision (unattended, recommended option); change `szrmvkzy`. CI: the Story 4.6 close record in its spec.
- Detail: `feeds/bundle/sources/records.rs::osv_fleet` drops the `missed` list of `fleet::fetch_raw`. The online fleet mode records misses (`osv/run.rs`), so its refetch rule can tell "OSV has no record" from "not asked". Settle it when Story 4.6 writes the import rule: if the import needs the misses, add them to the bundle (a manifest field, so a `format_version` decision) or record in architecture item 4 that the import treats every scope ID without a record as a miss.

## DW-158: No bundle command has run with the cosign of the built image

- Status: open
- Owner: `web/e2e/airgap.spec.ts` and the air-gapped redeploy of `ci:e2e` (a trusted key and a bundle import in an e2e tier; with Story 4.6 test review finding TR18)
- Source: Story 4.5, Build review (2026-12-12)
- Severity: medium
- Detail: `bundle_signing.rs::the_image_and_the_gate_pin_the_same_cosign` compares the Dockerfile text with `mise.toml` and `mise.lock`; the image build runs `sha256sum -c` and `cosign version` in the `cosign` stage. No test or manual check has run `armoury bundle create` or `verify` in the built image, and the Linux cosign may write the protojson form with spaces (`sign_blob` now normalises it, covered by a fixture only). Settle it by running `create` and the printed `verify` in the rebuilt dev Pod (Story 4.5 Code Review or close), and by Story 4.6's e2e import, which runs `verify` in the image.
- Progress (Story 4.5, Code Review, 2026-12-13): `okteto build control-plane-dev` built the `dev` target, `cosign` stage included (image digest `sha256:2033cfceb12aa3bf748ef1f58411431fb1e8696c7b88edc26995e2d98dacffe3`). In a Pod from that image (x86_64), `/usr/local/bin/cosign` has SHA-256 `318a99ade4156a0c4113aa983b46c0a0830fa7896a096c63121ee47b610a94c6`, the pinned `amd64` sum, and `cosign version` prints `v3.1.6`. Not seen: the stage's own `sha256sum -c` line (the kept build log starts after it). Not run: a bundle command in a built image; the `dev` image has no `armoury` binary, the release target was not built, and the running dev Pod still has the older image. That part stays open for Story 4.6's e2e import. Story 4.6, Code Review (2026-12-17): still open. The dev check reached only the "trusts no key" rejection; no `bundle create`, `verify` or trusted-key import ran in the built image, and `airgap.spec.ts` imports no bundle. The close stage settles it or moves it with a reason.
- Progress (Story 4.5, TEA test review, 2026-12-13): in the running dev Pod (x86_64), with `cosign-linux-amd64` 3.1.6 in `/tmp` (SHA-256 equal to the pin), `create --scope` against the real sources and the printed `verify` passed, so `sign_blob` normalised the spaced form of that cosign. On the workstation (darwin-arm64 cosign, which writes the compact form) a `sign_blob` that keeps cosign's own file leaves all 36 tests green (test review finding TR5): the call is held only by the Linux CI run. Still open: a bundle command in a built image.
- Progress (Story 4.5, TEA test review, second run, 2026-12-13): `bundle_signature_form.rs` now holds the `compacted` call on each host (TR5 fixed). In the running dev Pod, with `cosign-linux-amd64` 3.1.6 in `/tmp`, `create --scope` and the printed `verify` passed again. Every test sets `ARMOURY_TEST_COSIGN`, so the program name `cosign` on `PATH` has no test: with `cosign3` in `main.rs:94` all 40 bundle tests stay green (mutation R5). The run of a bundle command in the built image also settles that. Still open: a bundle command in a built image.
- Progress (Story 4.5, Build for the second test review, 2026-12-13): `mise run dev` rebuilt and redeployed the `dev` image; its `/usr/local/bin/cosign` has the pinned `amd64` SHA-256. In that Pod, with no `ARMOURY_TEST_COSIGN` set (so the program name `cosign` on `PATH`), `bundle create --scope` against the real sources and the printed `verify` passed with the image's own cosign. Still open: the release target (the final image, whose `armoury` is not the `cargo watch` build) and Story 4.6's e2e import.
- Progress (Story 4.5, TEA test review, fourth run, 2026-12-13): the pin test counts two `COPY --from=cosign` lines in the whole Dockerfile (`bundle_signing.rs:307`). With both lines in the `dev` stage the final image has no cosign and all 44 bundle tests stay green (mutation D1b, test review finding TR36, low). In the running dev Pod, with the image's own cosign, `create --scope` against the real sources and the printed `verify` passed again. Still open: a bundle command in the final image; it also settles TR36.
- Progress (Story 4.6 close, 2026-12-17): owner moved from Story 4.6. No stage of Story 4.6 ran `bundle create`, `verify` or a trusted-key import in the final image: the `mise run dev` deployment sets no `control-plane.feeds.bundle.trustedPublicKeys` (okteto.yaml has no variable for it) and runs the `cargo watch` build, not the final image. The import itself is held by the database tests with the pinned cosign (`bundle_import.rs`, `bundle_import_trust.rs`). The `ci:e2e` air-gapped redeploy runs the final image, so a trusted key there and one import in `airgap.spec.ts` settle this entry, TR36 and TR18 together.
- Progress (Story 4.8 Build, 2026-12-18/19): `armoury bundle create` (key file, `--scope` from `armoury bundle scope`), the import with a trusted key (`ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`) and its `verify` ran in the final image of the `perf:reeval` bundle runs: the smoke row 2026-12-18T19:46Z (`smoke`) and the full row 2026-12-19T06:54Z (bundle) (bundles A and B imported in 350 s and 283 s). The close stage decides whether this settles the entry.
- Progress (Story 4.8 close, 2026-12-19): the final-image part is settled: `bundle create`, the trusted-key import and its `verify` ran with the image's own cosign in the `perf:reeval` bundle runs, so TR36 is settled too. Still open, owner unchanged: an import in an e2e tier (`airgap.spec.ts`, TR18), so that CI holds it on every push.
- Progress (Story 4.10 code review, 2026-12-20): `web/e2e/airgap.spec.ts` now also lists `fulcio.sigstore.dev:443`, `rekor.sigstore.dev:443` and `tuf-repo-cdn.sigstore.dev:443` in `BLOCKED`. No signature check runs in the air-gapped deployment, so the e2e shows only that the egress policy closes those hosts; the proof of AC 4 is the database test `signature_cosign_calls.rs::cosign_reaches_only_the_registry`. The control of the spec (the cluster reaches each blocked target without the policy) now needs the three public Sigstore hosts from the CI test container, so a Sigstore outage can make `ci:e2e` red. Settle with the rest of this entry: a keyless policy and a signed image in the air-gapped e2e, or one Sigstore host as the control.

## DW-159: `main.rs` has five lines left before the 500-line limit

- Status: resolved
- Owner: Story 4.11 (was Story 4.6)
- Source: Story 4.5, Build review (2026-12-12)
- Severity: low
- Detail: After the `bundle` dispatch, `control-plane/src/main.rs` is 495 lines; `check/lob` fails above 500. The Story 4.6 import wiring will pass the limit unless the source constructors (`grype_db_source`, `enrichment_source`, `provider_endpoints`) move to a named wiring module first, as AGENTS.md "Locality of Behaviour" allows.
- Resolution (Story 4.11 Build, 2026-12-14): `provider_endpoints`, `grype_db_source` and `enrichment_source` moved to `inventory::Endpoints::from_env`, `feeds::Source::from_env` and `enrichment::Source::from_env`; `main.rs` is 488 lines with the `ledger` commands.

## DW-160: One missing older CVE List delta fails the whole scoped bundle

- Status: resolved
- Owner: Story 4.6
- Source: Story 4.5, Code Review (2026-12-13)
- Severity: medium
- Resolution (Story 4.6 close, 2026-12-17): the refusal stays (plan decision, unattended, recommended option), and the chart README "Offline feed bundles" names the way out: a bundle without `--scope`, which carries a CVE List baseline, both for an import of deltas on another base and for a `create` that fails on a missing earlier delta (the reason names the day; the sentence was added at the close). The TR33 row stays as it is, because the rule did not change. CI: the Story 4.6 close record in its spec.
- Detail: `feeds/bundle/sources/records.rs::cve_list` fails `create` when a delta older than yesterday answers HTTP 404, and `try_join!` then drops the other four sources. The Story 4.5 spec says so ("a 404 on an older one fails `create`"), as the online catch-up stalls. Online, only the CVE List stalls; an air-gapped base moves only with a bundle, so the operator has no fleet bundle until the base is over 30 days old, or must create one without `--scope` (about 4.3 GB). `Manifest::check` already allows a baseline with a scope. Settle it when Story 4.6 writes the import rule: keep the refusal and name the way out in the README, or carry a baseline instead (a spec decision for Daniel).
- Progress (Story 4.5, TEA test review, fourth run, 2026-12-13): the tests hold the refusal only for the delta of the base day (the first of the list) and the end of the list at yesterday's delta. A rule that ends the list at a missing delta after the first one (`if day != base => break`) keeps all 44 bundle tests green (mutation D11, test review finding TR33, medium; Build adds the row). If the decision changes the rule, change that row with it.

## DW-161: `bundle create` copies the online validation of the CVE List baseline and the OSV mirror

- Status: resolved
- Owner: Story 4.6
- Source: Story 4.5, Code Review (2026-12-13)
- Severity: low
- Resolution (Story 4.6 close, 2026-12-17): one validated reader each, used by the online updates, `bundle create` and the import: `enrichment::cve::{read_baseline, read_delta}` and `enrichment::osv::read_zip` (change `szrmvkzy`, task T3). The two timeouts stay declared in both callers with the same values (`BASELINE_TIMEOUT`, `ALL_TIMEOUT`); they bound the downloads, not the validation that architecture item 4 relies on. CI: the Story 4.6 close record in its spec.
- Detail: `feeds/bundle/sources/records.rs` repeats `enrichment/cve/run.rs` (the baseline: today's, else yesterday's, unpack, every record, the minimum count; the delta loop and its error text) and `enrichment/osv/run.rs` (each `all.zip` record once), with their timeouts (`BASELINE_TIMEOUT`, `ALL_TIMEOUT`) declared a second time. Architecture item 4 says a bundle never carries a document that the import would refuse; that holds only while the copies stay equal. The Story 4.6 import is the third use: extract one validated-baseline and one validated-mirror function there, and export the two timeouts.

## DW-162: `bundle verify` gives the import only the manifest

- Status: open
- Owner: `control-plane/src/main.rs` (the print site of the `bundle` command reasons; the next change to the bundle commands)
- Source: Story 4.5, Code Review (2026-12-13)
- Severity: medium
- Detail: `feeds/bundle/verify.rs::verify` hashes each component while it streams the tar and returns the `Manifest`. The Story 4.6 import must open the tar a second time to extract, so the bytes it imports are not the bytes that `verify` hashed unless the import checks each extracted file against the returned manifest again (or `read_entries` writes the verified files into the caller's folder in the same pass). Every `verify` failure is also `Error::Entry(String, String)`: a missing cosign, the 120 s timeout and an unreadable key read "its signature does not verify", so the import cannot tell "tampered" from "could not check" without the text. Story 4.6 also decides whether `ARMOURY_TEST_COSIGN` may name the verifier in a release build (today any tool path from the environment is used, with a warning).

- Progress (Story 4.5, Build review of the second test review fixes, 2026-12-13): two more items for the import's error design, neither shown to be a defect. (1) Before the signature is checked, cosign's stderr goes into the reason line with only `\n` replaced (`signing/mod.rs` `run`, `verify.rs`); cosign 3.1.6 quoted every hostile signature file that the reviewers tried (21 files), so the terminal safety of that path rests on cosign. (2) `manifest::plain` refuses control characters but allows bidi characters in `source`, `version` and `created_by`; those texts are signed by the operator's key before any reason prints them. Settle: one sanitiser at the print site in `main.rs` for every reason (Severity medium, unverified).
- Progress (Story 4.5, TEA test review, third run, 2026-12-13): three more facts for that sanitiser, by reading and mutation runs; no defect was seen on dev. (1) `bundle create` puts remote text into its reason line as it is: the ID of an `all.zip` record (`sources/records.rs:262`, "is listed twice") and a zip member name of the OSV parser. An ID with a new line or an escape sequence then reaches the operator's terminal (low: the sources are HTTPS publishers, and the exit code stays 1). (2) Item (2) above names fields that no reason prints. The manifest text that a reason can print as it is, is the name of an unknown field in serde's error (`manifest.rs:72`); it is printed only after the signature check, and no test holds that order (test review finding TR25). (3) `create` prints each component version on stdout; for KEV only `create.rs:123` (`manifest.check()`) keeps a control character of `catalogVersion` away from it, and no test has that case (TR27).
- Progress (Story 4.5, Build review of the third test review fixes, 2026-12-13): reproduced for the scope file. `bundle create --scope` with a scope whose unknown field name is `x\u001b[2K\rfleet.tar verifies` printed the raw ESC and CR bytes inside serde's ``unknown field `...` `` on stderr (`od -c`); the cause is the serde message in the reason at `feeds/bundle/scope.rs:158` (and `manifest.rs:72` for a signed manifest). The scope file is the operator's own export, so the risk is low; the same sanitiser at the print site settles it.
- Progress (Story 4.6 close, 2026-12-17): the first part is settled. The import verifies in one pass that writes each component file into its run folder while it hashes it, and its errors are `Failure::Rejected` or `Failure::Unchecked` (`feeds/bundle/verify.rs`, change `szrmvkzy`, task T2). `ARMOURY_TEST_COSIGN` keeps the rule of every pinned tool (`tools::program_from_env`: used when set, with a warning). Owner moved from Story 4.6: the sanitiser of the reasons that the `bundle` commands print on the terminal is still open; the import answers through the API and the web page, which print no raw control character.

## DW-163: Two enrichment tests can fail when the UTC day changes during the test

- Status: open
- Owner: `control-plane/tests/blackbox/` (the guard of Story 4.5 test review finding TR12 can serve both)
- Source: Story 4.5, TEA test review (2026-12-13)
- Severity: low
- Detail: `control-plane/tests/enrichment_catch_up.rs:27` and `control-plane/tests/enrichment_records.rs:54` (Story 4.4) read today's UTC date from the live clock for the stub's CVE List releases, and the control plane reads its own date. When the day changes between the two, the test can fail (by reading; not run). The Story 4.5 bundle tests have the same pattern in `control-plane/tests/blackbox/bundle/sources.rs:87` (TR12). Fix: a shared guard that waits past a close UTC midnight before the date is read, as `blackbox/evidence.rs::clear_of_month_change` does for months.
- Progress (Story 4.5, TEA test review, second run, 2026-12-13): the bundle tests have the guard now (`blackbox/bundle/sources.rs::clear_of_day_change`, 5 minutes before a UTC midnight; TR12 fixed). The two Story 4.4 tests do not use it yet. The registry row H2 still fires for the bundle tests, because the date is not pinned: the stubs and `armoury` each read the live clock. A fixed date needs a test-only date setting in the product (for example `ARMOURY_TEST_TODAY`, read in `main.rs` as the other `ARMOURY_TEST_*` settings are). That is a product decision for Daniel: add the setting and remove the guard and its wait of up to 301 s, or keep the guard.
- Progress (Story 4.5, TEA test review, third run, 2026-12-13): the registry row H2 fired again for `blackbox/bundle/sources.rs:91` (triaged low for the team verdict). 28 bundle tests reach the guard, and `.config/nextest.toml` has no slow-timeout, so a run that starts in the last 5 minutes of a UTC day waits up to 301 s and does not fail. The decision above is still open.
- Progress (Story 4.5, TEA test review, fourth run, 2026-12-13): the registry rows H2 (`blackbox/bundle/sources.rs:91`) and H1 (the one sleep of the guard, `:173`: no loop, no deadline, no second read of the clock) fired; both are triaged low for the team verdict (TR39). A test that starts more than 5 minutes before a UTC midnight and still runs at midnight is not protected; the longest bundle test takes 11 s. The decision above is still open; a loop on the UTC date with a deadline is the fix without the product.
- Progress (Story 4.5, Build of the fourth test review fixes, 2026-12-13): TR39 is fixed. `clear_of_day_change` reads the UTC date again in a loop of at most 10 s sleeps, with a deadline of the margin plus 60 s, and fails with a reason after the deadline. The pinned date (the product decision above) and the two Story 4.4 tests remain.
- Decision (Daniel, 2026-12-13): pin the date in tests (option 1). Add the test-only setting `ARMOURY_TEST_TODAY` (a UTC date), read where the product reads today's UTC date: `enrichment/cve/run.rs:39` (the CVE List catch-up) and `feeds/bundle/create.rs:98` (through `created_at`). The stubs use the same date; then remove `clear_of_day_change` and its wait, and use the date in `enrichment_catch_up.rs` and `enrichment_records.rs`. `main.rs` has 495 lines (limit 500, DW-159): read the setting outside it or split it first. Do it as one separate change after Story 4.5 closes. Until then, a test review reports the registry rows H1 and H2 for the bundle tests as owned by this entry, not as open findings of Story 4.5.
- Progress (Story 4.5, TEA test review, fifth run, 2026-12-13): the registry row H2 fired for `blackbox/bundle/sources.rs:91` and is reported as owned by this entry, as the decision says. H1 did not fire: the guard is a loop with a deadline (TR39). The verdict of Story 4.5 is `test_review: 'passed'`. The change of the decision is still to do, after Story 4.5 closes.

## DW-164: OSV package names leave the instance by default

- Status: resolved
- Owner: Story 4.12
- Source: Story 4.5, Build (Daniel's review after the fourth TEA test review, 2026-12-13); sprint-change-proposal-2026-12-13-osv-privacy.md
- Severity: high
- Detail: the default OSV mode `fleet` (Story 4.4) sends every purl of every stored SBOM to `https://api.osv.dev` on each enrichment run (`enrichment/records.rs::fleet_purls`; `enrichment/osv.rs::query` removes only qualifiers and subpath), so in-house package names, versions and module hosts go out. `armoury bundle scope` (Story 4.5) writes the same list into `scope.json`, which the operator carries out of the air gap. The Story 4.5 Code Review decision and Build review finding 25 accepted this; Daniel reversed it on 2026-12-13. Fix (Story 4.12): mode `ids` (vulnerability IDs only) as the default, `fleet` opt-in with the exclusion list `control-plane.enrichment.osv.exclude`, and the same rules for the scope export. `main` moves only at the epic end, so no release ships the leak if Story 4.12 is done before it.
- Progress (Story 4.12 Build, 2026-12-16): fixed in the working copy: OSV mode `ids` is the binary and chart default, `fleet` is opt-in with `control-plane.enrichment.osv.exclude` (`ARMOURY_OSV_EXCLUDE`), and `bundle scope` follows both. Served-binary tests `enrichment_osv_privacy.rs` and `bundle_scope_privacy.rs` assert every OSV request. The close stage sets `resolved`.
- Resolution (Story 4.12 close, 2026-12-17): OSV mode `ids` is the binary and chart default; `fleet` is opt-in and leaves out the purl prefixes of `control-plane.enrichment.osv.exclude`; `bundle scope` follows both. Proof: `enrichment_osv_privacy.rs` and `bundle_scope_privacy.rs` assert every request the OSV stub got. Changes `pouvlyrr` (`51d8acd5`) and `nmxqlnzv` (`b3d1cb47`); CI run 49975860825 `ci-gate` success (`cluster` `check:test-db` 251/251).

## DW-165: `bundle scope` test gaps of the fifth Story 4.5 test review

- Status: resolved
- Owner: Story 4.12 (it changes the rules of `bundle scope` and its test)
- Source: Story 4.5, TEA test review, fifth run (2026-12-13), TR41 and TR42
- Severity: low
- Detail: two product mutations keep `control-plane/tests/bundle_scope.rs` green (each run on a test database Pod). (1) TR41: `.filter(|_| osv_mode == OsvMode::Fleet)` on the base in `feeds/bundle/scope.rs:62`: a full-mode instance exports `cve_list_base: null`, and `bundle create` then carries the CVE List baseline in place of the deltas (AC 2 "a full snapshot only when the target instance has no base"). The bundle stays valid and complete. Fix: `assert_eq!(mirror["cve_list_base"], base);` after `bundle_scope.rs:202`. (2) TR42: `WHERE ({IN_SCOPE}) OR a.connection_id IS NULL` in `enrichment/records.rs:113` (`fleet_aliases`): the export lists the IDs of software whose connection was deleted. Fix: a third artifact with one finding alias and a null connection before the export, and that alias in the `hidden` list (`bundle_scope.rs:151`); the expected IDs at `:141` stay.
- Progress (Story 4.12 Build, 2026-12-16): both gaps are closed in `bundle_scope.rs`: the full-mode scope must name `cve_list_base`, and a third artifact with a null connection adds `CVE-2026-0777` to the hidden list. The TR42 mutation (`OR a.connection_id IS NULL`) makes the test fail; the TR41 assertion was not run as a mutation. The close stage sets `resolved`.
- Progress (Story 4.12 Build review, 2026-12-17): the TR41 mutation (`.filter(|_| osv.mode == OsvMode::Fleet)` on the base in `feeds/bundle/scope.rs`) makes `bundle_scope.rs:216` fail; reverted. Both gaps are now proven.
- Resolution (Story 4.12 close, 2026-12-17): both gaps are closed in `control-plane/tests/bundle_scope.rs`; the TR41 and TR42 mutations each fail it. CI run 49975860825 `ci-gate` success on `b3d1cb47`.

## DW-166: `bundle create` and `verify` test gaps of the fifth Story 4.5 test review

- Status: open
- Owner: Story 10.2 (Armoury-published feed bundles: the next planned change to `bundle create` and `verify`)
- Source: Story 4.5, TEA test review, fifth run (2026-12-13), TR43 to TR46 and TR48
- Severity: low
- Detail: four product mutations keep the 45 bundle and signing tests green; the product is right today. (1) TR43: `failed("epss", error)` on the KEV download (`feeds/bundle/sources/mod.rs:128`; the same for EPSS at `:148`): a failed KEV download then has the name `epss`. Fix: a fault for one path of `blackbox/enrichment_stub.rs` and two rows in `bundle_create_refusals.rs` (KEV 500 alone with `["kev"]`, EPSS 500 alone with `["epss"]`). (2) TR44: `("verify", [bundle, ..], Some(key))` in `feeds/bundle/mod.rs:118`: `verify` with two bundles checks only the first one. Fix: `"verify --key k.pub a.tar b.tar"` in the refused list of `feeds/bundle/tests/mod.rs:43`. (3) TR45: a `tracing::debug!` line with cosign's environment (`signing/mod.rs:122`): no test runs a bundle command below the `info` log level. Fix: `RUST_LOG=trace` in the environment of `bundle_signing.rs::the_key_password_reaches_cosign_only_through_its_environment`, after a check that the test is green with it. (4) TR46: `key.replace(".key", ".pub")` in `feeds/bundle/create.rs:241`: a key at `.keys/operator.key` prints another folder. Fix: a third `create` in `bundle_operator.rs::relative_key_paths_sign_and_the_printed_command_verifies`. Registry structure rows of the same run (TR48; MEDIUM and LOW in the registry, low for the team verdict): M3 `bundle_scope.rs:70`, `bundle_create_refusals.rs:38`, `bundle_signing.rs:126` (split each test by subject); L6 `bundle_create.rs:103`, `bundle_scope.rs:157`, `feeds/bundle/tests/tar.rs:32`, `signing/tests.rs:58` (name each value); L7 `bundle_signing.rs:240` (`TestResult` in place of `.expect`). Advisory, no registry row: `Workspace::create` names its folder by a label and the clock only (`blackbox/bundle/mod.rs:29`; also DW-80), and three direct cosign calls of the tests have no time limit (`blackbox/bundle/mod.rs:82`, `bundle_signing.rs:48`, `bundle_verify.rs:40`).
- Progress (Story 4.6 close, 2026-12-17): owner moved from Story 4.6. The import uses the one-pass check of `verify` (DW-162) and has its own tests (`bundle_import*.rs`, `feeds/bundle/import/tests.rs`), but it changed none of the four mutated lines and none of the named tests, so each gap stays as written. Severity stays low.
- Progress (Story 4.9 close, 2026-12-20): owner moved from the next change to the bundle tests. Story 4.9 changed `bundle_create.rs`, `bundle_create_refusals.rs`, `bundle_verify.rs` and `bundle_verify_tar.rs` only to add the `end_of_life` component. The KEV and EPSS names (TR43, now `sources/mod.rs:127` and `:147`), TR44 to TR46 and the TR48 rows stay as written. They are outside the Story 4.9 ACs, so Story 10.2 owns them.

## DW-167: Checkpoint times are not checked for order against the newest outside checkpoint

- Status: open
- Owner: Story 9.9 (Rekor anchoring of the checkpoints adds an outside time)
- Source: Story 4.11, Build review (2026-12-14)
- Severity: medium (unverified)
- Detail: the newest checkpoint outside the database is the greatest `ledger/checkpoints/<made_at>.json` key (`evidence/checkpoint/outside.rs`), and `made_at` is the database's `clock_timestamp()`. Neither the job nor `armoury ledger record-restore` checks that a new `made_at` is later than the newest outside one. After a database clock that went back (for example a restore onto a host with a slower clock), new checkpoints sort before the old newest object: verification keeps checking the older head, and after `record-restore` the lost checkpoint stays the newest key, so the report stays `broken`. Settle: refuse a run (health `checkpoint`) when the new `made_at` is not later than the newest outside `made_at`, with a test that sets the database clock back (`blackbox/evidence.rs` `set_clock`).

## DW-168: An emptied checkpoint folder in the object store hides a removed tail

- Status: open
- Owner: Story 9.9 (Rekor anchoring), Story 9.7 (the archive anchor store)
- Source: Story 4.11, Build review (2026-12-14)
- Severity: medium
- Detail: verification compares the ledger only with the newest object under `ledger/checkpoints/`. A person with the database superuser and the right to delete objects in the bucket (no signing key) can remove the newest entries and the outside objects of their checkpoints; the report is then `intact`. The chart README now states this limit and names object lock on the bucket or Rekor anchoring. A cheap partial check: a ledger that holds checkpoint entries whose objects are all missing outside is never `intact`. Settle with the Story 9.9 anchor, or object lock (WORM) on the checkpoint prefix.
- Progress (Story 4.11 code review, 2026-12-14): object lock alone does not settle this. A delete on a bucket with versions adds a delete marker, and `list_keys` (`blob/once.rs`, `ListObjectsV2`) then no longer lists the key; S3 also wants a checksum header on a PUT under object lock, which `put_once` does not send (S3 behaviour from its documentation, not run here). The README now names credentials that cannot delete under `ledger/checkpoints/` (a bucket policy), or Rekor anchoring. The cheap partial check of this entry stays open.

## DW-169: The full `check:test-db` run is at the 3600 s deadline of the test database Pod

- Status: open
- Owner: `mise-tasks/check/test-db.yaml` (gate step; a deadline change is a gate change)
- Source: Story 4.11, Build (2026-12-14)
- Severity: medium
- Detail: the Story 4.11 Build run of the full `check:test-db` took 3584 s of the Pod's `activeDeadlineSeconds: 3600`, and 5 tests were killed by the deadline. Every served control plane now loads its signing key with cosign and signs a first checkpoint at start, and Story 4.11 added more than 20 database tests. CI `ci:cluster` can hit the same limit. Settle: measure a full run in CI; raise the deadline, or run the database tests in two Pods, or make the start checkpoint of tests that do not read the ledger cheaper.
- Progress (Story 4.11 code review, 2026-12-14): the full `mise run check:test-db` on the review patches was red: 228 of 248 passed in 3614 s. The last 19 tests (`software*`, `sessions`, `val_3_age`) failed when the Pod reached its deadline; all 19 passed in a new Pod (273 s). The other failure is the p95 test of DW-129. The lab was slow in that run (the p95 test's idle request took 1.3 to 3.1 s, against about 450 ms), and `mise run dev` ran at the same time. CI baseline before this story: the `cluster` job of run 49159294392 (`c428ddbc`, Story 4.5) took 51 min 28 s for `ci:cluster`, which also holds `api` and `test-tasks-cluster`. The review added no test function; it made eight tests longer. So the local gate step cannot finish under the deadline, and the `cluster` job of the Story 4.11 push is the first full proof. For Daniel: decide the deadline or a split before or at that push.
- Progress (Story 4.11 TEA test review, 2026-12-16): on a test database Pod of its own, the 27 checkpoint, `evidence_verification` and `posture` tests took 635 s together, and each database test took 130 to 330 s (`ledger_checkpoint_secrecy` 334 s). The time goes to the served control planes and their cosign runs, not to the database. No full run was made.
- Progress (Story 4.11 close, 2026-12-16): the first full CI measure after the story. CI run 49920051643 on `61e62ebf`: `cluster` `check:test-db` 248/248 in 2,304 s (119 slow), so 1,296 s under the 3600 s deadline; the whole `cluster` job took 46 min 32 s. The local runs reached the deadline on a slower lab with `mise run dev` running. The entry stays open: the margin is about 36 %, and each new database test with a served control plane adds 130 to 330 s of run time across the parallel slots.
- Progress (Story 4.12 Build, 2026-12-16): the local full `check:test-db` was red again: 214 of 251 passed in 3674 s. The last 36 tests (`scan*`, `sbom_runs`, `roles`, `sessions`, `software*`, `val_3_age`) failed when the Pod reached its deadline (57P01, then 401); all 36 passed on a new Pod (715 s). The other failure is the p95 test of DW-129 (idle request 1.9 to 2.6 s); it fails the same way with the old OSV default `fleet` restored, so Story 4.12 does not cause it.
- Progress (Story 4.12 Build review, 2026-12-17): the story adds three database tests: two in `enrichment_osv_privacy.rs` (each serves a control plane) and one in `bundle_scope_privacy.rs` (two `create` and two `verify` runs with cosign). Each adds about 130 to 330 s of run time across the parallel slots (finding B13). The CI `cluster` job of the Story 4.12 push is the measure. Story 4.10 (Build review, 2026-12-20): 20 new signature database tests (each about 100-220 s with the real cosign); in a 39-test filtered run beside the dev loop the database was slow (164 slow statements, River leader election timeouts) and `enumeration::a_stopped_enumeration_resumes_at_its_cursor` failed twice with its connection still `pending`; it passed alone (170 s). The subagent's full run saw `posture::the_posture_counts_states_gaps_and_sources` and `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` fail under load and pass alone.
- Progress (Story 4.10 Build review, 2026-12-20): the local full `check:test-db` (dev loop stopped) passed 215 of 286 in 3786 s; the Pod deadline ended the last 69 (`PoolTimedOut`), and all 69 passed on a new Pod. The story adds 21 database tests (20 signature tests of 100 to 220 s each, served control planes with the real cosign), so the CI margin of about 1,300 s shrinks; the CI `cluster` job of the Story 4.10 push is the measure.
- Progress (Story 4.10 code review, 2026-12-20): the review ran the database tests in parts, each on a Pod of its own with the dev loop running: the 20 `signature` tests in 532 s (all passed), then 78 tests that use the registry stub (`signature`, `enumeration`, `onboarding`, `oci_artifacts`, `connections`, `sbom`, `evidence_c`, `keyring_rotation`) in 1665 s: 77 passed, and `enumeration::a_stopped_enumeration_resumes_at_its_cursor` failed as in the Build runs (its connection still `pending` after 270 s) and passed alone (143 s). No full run was made in the review; the story adds one database test (`signature_failures::a_signature_read_that_the_registry_fails_is_failed_never_not_signed`, 242 s in the loaded run).
- Progress (Story 4.10 TEA test review, 2026-12-20): on a test database Pod of its own, the 19 `signature_*` database tests took 524 s together and each took 140 to 320 s in that parallel run. Finding TR3 asks for one more database case (a check that cannot start). No full run was made.
- Progress (Story 4.10 test review fixes, 2026-12-20): TR3 added one database test, `signature_unstarted.rs` (one served control plane and a restart; 129 to 143 s in a parallel run). The 21 tests that match `signature_` took 551 s together on a Pod of their own. No full run was made.
- Progress (Story 4.10 second TEA test review, 2026-12-20): on a test database Pod of its own, the 21 tests that match `signature_` (the 20 story tests and one `ledger_checkpoint_tamper` test) took 539 s together and each took 142 to 306 s in that parallel run (all 21 slow by the 60 s mark). No full run was made. Finding TR9 asks for a change inside `web/e2e/policy.spec.ts` only, so it adds no database test.
- Progress (Story 4.10 third TEA test review, 2026-12-20): on a test database Pod of its own, the 21 tests that match `signature_` took 561 s together and each took 146 to 297 s in that parallel run. The second fix stage added no database test.
- Progress (Story 4.10 close, 2026-12-20): the CI measure. Two `cluster` jobs ran at the same time (CI runs 50644643467 on `7fc5bbf2` and 50646725573 on `f8524609`, the same product code); in each, the Pod deadline ended `check:test-db` after 3600 s with 172 and 169 of 288 tests done (57P01, then `PoolTimedOut`). Story 4.9's run alone took 3,083 s for 268 tests, and this story adds 20 tests of 100 to 300 s, so the run cannot finish inside 3600 s. Unattended: the first settle of this entry, `activeDeadlineSeconds: 7200` in `test-db.yaml` (change `zzptqnxw`). The deadline only stops a Pod whose run died without its cleanup, so no test is weaker. The next CI `cluster` job is the measure; the entry stays open until a full run passes with margin.
- Progress (Story 4.10 close, CI run 50655238068 attempt 1 on `aa7be30e`, 2026-12-20): with the 7200 s deadline the full `check:test-db` ran to its end alone: 287 of 288 passed in 3,799 s (236 slow); the one failure is the p95 test of DW-129. So a full run now takes about 63 min, above the old 3600 s and with about 3,400 s of margin to the new deadline. Still open: the whole `cluster` job takes about 70 min, and each served test adds run time; two Pods or cheaper test starts stay the longer-term settle.
- Progress (Story 4.10 close, CI run 50655238068 attempt 2, 2026-12-20): `check:test-db` 288/288 in 3,968 s (248 slow), again above the old 3600 s; the `cluster` job took 74 min. Margin to the 7200 s deadline: about 3,200 s.
- Progress (Story 4.13 close, CI run 50696758793 on `abe58016`, 2026-12-21): `check:test-db` 295/295 in 4,137 s (261 slow) (288 at the Story 4.10 close); the `cluster` job took 79 min. Margin to the 7200 s deadline: about 3,060 s.
- Progress (2026-12-22, CI run 51103246660 on `2f5bf34866e6`): without the port-forward, `check:test-db` ran 295 of 295 in 793 s (17 slow) in CI, against 4,064 to 4,137 s (about 260 slow) through the tunnel. So the tunnel was most of the cost, and the 7200 s deadline has a large margin in CI. The workstation still uses the tunnel (5,952 s on 2026-12-21), so the entry stays open for the local run.
- Progress (Story 5.1 Build, 2026-12-23): the story adds four database tests in two files; three serve a control plane (88 to 191 s each through the tunnel), and the property test takes 20 to 55 s. No full run was made.
- Progress (Story 5.3 Build, 2026-12-24): the story adds 11 database tests in four files; each serves a control plane. No full run was made on the workstation.
- Progress (Story 5.3 close, 2026-12-24): the full run in CI run 51614403428 passed 321 of 321 in 821 s, far below the 3600 s deadline. The limit is a problem only for a run from the workstation. Owner unchanged.
- Progress (Story 5.4 close, 2026-12-24): the full run in CI run 51664857598 passed 324 of 324 in 814 s. Owner unchanged.

## DW-170: Planning artifacts still say that the control plane generates the signing key

- Status: resolved
- Owner: Correct Course (`bmad-correct-course`; Daniel decides at the Epic 4 decision report)
- Source: Story 4.11, code review (2026-12-14)
- Severity: low
- Detail: Story 4.11 took the chart-generated signing key (`genPrivateKey`, `lookup`, keep) as an `Unattended:` decision and amended the Signing `key` bullet of `architecture.md`. These lines still state runtime generation: `architecture.md:188` ("the control plane generates one on first start and stores it in a Secret (same pattern as the signing key)", which is also wrong for the master key, see `charts/armoury/templates/master-key-secret.yaml`), `epics.md:128` (ARCH18, "generated on first start"; also "public key shown in Settings", which Story 5.5 owns), `epics.md:1392` (Story 4.11 AC 3) and the "Checkpoints" line of `epic-4-context.md`. Settle: Daniel accepts the chart-generated key, then Correct Course changes the four lines; or he rejects it and Story 4.11 reopens. A later story that reads ARCH18 (9.4 `keyless`) must not build runtime generation from the stale text.
- Progress (Epic 4 trace, 2026-12-21): Story 4.11 AC 3 is PARTIAL in the trace (gap G2, P0) for the clause "generates a key on first start". With DW-192 item 1 it keeps the P0 coverage below 100 %, which is one of the two rules that make the gate FAIL.
- Resolution (2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md, approved by Daniel): the Correct Course accepts the chart-generated key. `epics.md` ARCH18 and Story 4.11 AC 3 and `architecture.md` Secrets at rest now say that the chart generates the key (and the master key) at the first install. The fourth line that the Detail names (`epic-4-context.md` "Checkpoints") no longer exists: the compiled context names no key generation.

## DW-171: Two checkpoint behaviours have no automated proof

- Status: open
- Owner: `control-plane/tests/ledger_checkpoint_failures.rs` (the retry); `web/e2e/` at the next SeaweedFS image change (the 412)
- Source: Story 4.11, code review (2026-12-14), Verification Gap layer
- Severity: low
- Detail: (1) `backoff(failures).min(interval)` in `evidence/checkpoint/mod.rs` (`every`): both loop-failure tests run at a 2 s interval, where the interval wins (`backoff(1)` is one minute). A change to plain `interval` keeps every test green, and a default install then retries a failed checkpoint a day later. A real test waits more than 60 s in a `test-db` run that is at the Pod deadline (DW-169); the same expression is in `feeds/schedule.rs` and `enrichment/schedule.rs`. Settle: make the backoff a parameter of `every` so that a test can shorten it, for the three loops together. (2) "Never replaced" rests on the store's answer 412 to `If-None-Match: *`. The S3 stub and the unit tests give that answer themselves; the bundled SeaweedFS 4.56 was probed by hand two times (spec Change Log, 2026-12-13 and 2026-12-14). No automated check writes one key two times on the deployed store. Settle: an e2e probe in the Pod (or in `armoury store-check`) when the SeaweedFS image changes. The README now states the requirement for an external store.

## DW-172: The axe check of the Software detail sometimes reads a low contrast on its tabs

- Status: resolved
- Owner: `web/e2e/software.spec.ts` (the next change to the Software detail or its e2e spec)
- Source: Story 4.11, close stage (2026-12-16)
- Severity: low
- Detail: in one full `mise run e2e` run against the dev deployment, while `mise run check:codeql` used the workstation, `software.spec.ts:277` ("the stubbed Software passes axe") found `color-contrast` 2.74 on the detail tab links (`Issues 2`, `Packages 3`): foreground `#56615b` on `#131a16`, a dark-theme pair, although the class is `text-text-2`. The next full run on the same patch passed 55/55. Unknown: whether axe read a colour during a transition or a theme that another spec saved for the admin (`theme.spec.ts`, `palette.spec.ts` save Dark). Settle: a trace of a failing run; then wait for the end of the transition, or pin the theme in the spec before the axe check.
- Resolution: Story 4.7 close (2026-12-18): two full `mise run e2e` runs failed on it again, each on one `software.spec.ts` axe check (tabs 2.74; the Not deployed hint 1.02, `#121814` on `#0f1512`: Light text on the Dark canvas). Cause: the spec did not stub `/api/v1/me/preferences`, so the admin's saved Dark (from `theme.spec.ts`, `palette.spec.ts`, `shell.spec.ts` in parallel workers) switched the page after the first paint, and axe read the 0.16 s colour transitions of `theme.css`. The spec now answers Light, the theme before the answer, and the axe test asserts no `dark` class on `html`; with Dark saved for the admin, the spec passed 21/21 (`--repeat-each=3`) and again with the assertion, and a Dark stub makes that assertion fail.

## DW-173: `AGENTS.md` layout does not name the OSV modes and the exclusion list

- Status: open
- Owner: Daniel (agent-context file; the next `AGENTS.md` layout edit)
- Source: Story 4.12, Build review (2026-12-17), finding B9
- Severity: low
- Detail: the `src/enrichment/` entry of `AGENTS.md` "Layout" still says "OSV (fleet-scoped or full mirror)" and does not list `enrichment/osv/exclude.rs` (the `fleet` exclusion list, Story 4.12) or the default mode `ids`. Agent-context files change only with Daniel's agreement, so the Build triage defers it. Story 4.6, Code Review (2026-12-17): the Story 4.6 Build changed the `AGENTS.md` layout (`feeds/bundle/import/`, the posture `bundle` entry) under the unattended plan approval, without a separate agreement; Daniel confirms or reverts that edit with this one.


## DW-174: `posture_bundle` hit a 30 s read timeout when nine import tests ran at once

- Status: resolved
- Owner: Story 4.6 (close stage: watch `ci:cluster`)
- Source: Story 4.6, Build verification (2026-12-17)
- Severity: low
- Detail: a filtered `check:test-db` run of the nine bundle import and posture tests failed `posture_bundle::air_gapped_posture_names_the_bundle_age` with `Os { code: 35, kind: WouldBlock }` after 176 s: a read of the blackbox HTTP client (30 s `READ_WAIT`, `tests/blackbox/http.rs`) gave up while eight other served tests each activated a 100,000-record CVE baseline. The test passed in the two earlier runs and alone (148 s). The same pattern as DW-98. Settle: if `ci:cluster` shows it, find the read (a `freshness` GET or the import) and measure the posture answer time under that load before a larger bound.
- Resolution (Story 4.6 close, 2026-12-18): `ci:cluster` did not show it. `posture_bundle::air_gapped_posture_names_the_bundle_age` passed in all four CI attempts (runs 50184389572 and 50202400593; 140 s and 149 s where read), and the ten other story database tests passed each time. Since change `oryoovtn`, `.config/nextest.toml` runs the bundle import tests one at a time (test group `db-load`), so the load of the failed local run (eight imports at once) no longer happens. Reopen with the failing read if it comes back.

## DW-175: A browser loses the 409 or 413 answer to a large bundle upload

- Status: resolved
- Owner: `web/src/routes/(app)/settings/sources/` (the next change to the import page)
- Source: Story 4.6, Code Review (2026-12-17)
- Severity: low
- Detail: `POST /api/v1/feed-bundles` answers 409 `import_running` and the declared-length 413 through `auth::middleware::refuse`, which drains at most 64 KiB. A browser sends no `Expect: 100-continue`, so for a large file the connection resets and Settings → Sources shows a network failure instead of the reason. The tests send `Expect: 100-continue` and do not see it. After a proxy timeout or a lost answer, the page also does not say that the import can still finish (it runs in its own task). Settle: check `file.size` against 8 GiB before the upload, and name both causes (another import, a lost answer) in the network-failure message.
- Resolution: Story 4.7 (T7): `importBundle` refuses a file above 8 GiB before the upload, and a reset connection or an answer without the envelope (a proxy timeout) reads "Another import may be running, or the answer was lost on the way; an import that started still finishes" (`settings/sources/sources.test.ts`).

## DW-176: Three upload paths of the bundle import have no test

- Status: open
- Owner: `control-plane/tests/bundle_import_refusals.rs`
- Source: Story 4.6, Code Review (2026-12-17)
- Severity: low
- Detail: no test covers (1) a body without `Content-Length` that goes over the cap while it streams (`Received::TooLarge`, 413, run folder removed); (2) an upload that the client cuts (`Received::Cut`, 400 `invalid_request`, the lock released for the next import; the idle cut has a unit test); (3) a client that closes the socket after the body: the import finishes in its own task and the posture shows it. The cap is a `const`, so (1) needs an injectable cap; (3) needs a socket-close helper that waits for `feeds.bundle_imports`.

## DW-177: `AGENTS.md` layout misses the Story 4.7 feed status and thresholds

- Status: open
- Owner: `AGENTS.md` (the next agent-context update that Daniel agrees)
- Source: Story 4.7, Build review (2026-12-18)
- Severity: low
- Detail: The `AGENTS.md` "Layout" does not list `control-plane/src/posture/sources.rs` (`GET /api/v1/feeds`, Settings → Sources feed status), the per-feed thresholds in `posture/freshness.rs` (`ARMOURY_STALE_AFTER_*`, `ARMOURY_BUNDLE_STALE_AFTER`, chart `control-plane.freshness.*`), the `feed_missing` gap or `web/src/routes/(app)/settings/sources/FeedStatus.svelte`. Agent-context files change only with Daniel's agreement, so the review deferred it (spec triage R18). Also Story 4.10 (Build review, 2026-12-20): the Layout has no row for `control-plane/src/inventory/signatures/` (policy, cosign call, proxy guard, check job), `inventory/software/signature.rs`, the `inventory.signature_policies`/`signature_checks` tables of migration 0030 or `web/src/routes/(app)/settings/policy/`.
- Progress (Story 4.10 code review, 2026-12-20): the review found the same gap again (finding F21). The rows to add: `control-plane/src/inventory/signatures/` (policy, cosign call, proxy guard, outcome, job, record, API), `control-plane/src/inventory/registry/referrers.rs` (the control plane's own read of a digest's Sigstore bundles), migration `0030_signatures.sql` (`inventory.signature_policies`, `inventory.signature_checks`), `web/src/routes/(app)/settings/policy/` and `web/e2e/policy.spec.ts`.
- Progress (Story 5.1 Build review, 2026-12-23): the layout also misses `control-plane/src/ranking/` (`order.rs`: the issue order as SQL, one definition for the list, its cursor and the position; `mod.rs`: its explanation in words) and, in the `src/posture/` row, `GET /api/v1/findings/{id}` with that explanation (`issues/{row,explained}.rs`).
- Progress (Story 5.2 Build, 2026-12-24): the layout also misses `control-plane/src/posture/issues/counts.rs` (the counts beside the filters), the filters of `GET /api/v1/findings`, and in `web/src/lib/issues/` the filter grammar, the shared issue row and the overview that Home, Issues and Software use.
- Progress (Story 5.3 Build, 2026-12-24): the layout also misses `control-plane/src/triage/` (`POST /api/v1/findings/{id}/decisions`, the insert-only decisions with their ledger entry, and the SQL that the issue reads share) and migration `0034_triage.sql` (`triage.decisions`).

## DW-178: The CVE List baseline URL misses a baseline named after the day before

- Status: resolved
- Owner: Daniel (the fix belongs to `control-plane/src/enrichment/cve.rs::baseline_url`, Story 4.4 code; outside the Story 4.8 ACs)
- Source: Story 4.8, Build smoke run (2026-12-18)
- Severity: high
- Detail: `baseline_url` asks for `cve_<day>_0000Z/<day>_all_CVEs_at_midnight.zip.zip`, today's and then yesterday's. On 2026-12-18 both answered HTTP 404: the `cve_2026-12-18_0000Z` release holds `2026-12-17_all_CVEs_at_midnight.zip.zip`, and `cve_2026-12-17_0000Z` holds the 12-16 file (`cve_2026-12-15_0000Z` holds its own day's; the hourly releases of a day, such as `cve_2026-12-18_1100Z`, hold that day's baseline). So a connected first load of the CVE List fails, and `armoury bundle create` fails whole (`try_join!`), which blocks every air-gapped bundle: the `perf:reeval` bundle smoke run stopped in `bundle create` with "cve_list: the download: /cve-list/cve_2026-12-17_0000Z/2026-12-17_all_CVEs_at_midnight.zip.zip answered HTTP 404". Workaround in the perf harness only: the Story 4.8 feed gate (`perf/reeval/feed-gate.mjs::baselineAsset`) serves a baseline missing from the `0000Z` release from the day's other releases, and logs it. Settle: look the baseline asset up by name in the day's releases (or the release list), in both the online update and `bundle create` (`feeds/bundle/sources/records.rs`), with a test of the misnamed release.
- Progress (Story 4.8 Build, 2026-12-19): in the full online run the CVE List first load took 6m 01s with no baseline reroute (`perf/reeval/record.md` row 2026-12-19T06:22Z (online)): the 2026-12-19 release names its baseline correctly, so the defect depends on the day. Still open.
- Progress (Epic 4 trace, 2026-12-21): the trace counts Story 4.4 AC 2 (gap G6) and Story 4.5 AC 2 (gap G7) as PARTIAL (P1) for this defect. The stub and `enrichment/cve/tests.rs::the_release_urls_follow_the_cve_list_tags` hold the same URL rule, so CI cannot see it.
- Resolution (2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md, approved by Daniel): fixed in change `kuumwrml` (`fix(epic-4): find the CVE List baseline in each release of its day (DW-178)`). `enrichment::cve::baseline_candidates` gives each hourly release of today, then of yesterday, and the online update and `bundle create` take the first one that holds the baseline by name. Checked against the real releases: `cve_2026-12-18_0000Z` answers 404 for its own file and `_0100Z` answers 200. Tests: `enrichment::cve::tests::the_release_urls_follow_the_cve_list_tags`, `bundle_create_plans::a_baseline_in_a_later_release_of_its_day_is_found` and `enrichment_records::a_cve_baseline_then_daily_deltas_are_stored_attributed_and_ledgered` (the baseline in `_0100Z`); each fails with the old rule. `mise run check` passed; `check:test-db` 291 of 295 (the four failures are the load cases of DW-129 and DW-169). The CI run of the next push confirms it; the perf harness reroute (`perf/reeval/feed-gate.mjs::baselineAsset`) can go at the next change to the feed gate.

## DW-179: A delta re-evaluation leaves the current Grype DB with a bad checksum, so every rescan fails

- Status: resolved
- Owner: Story 4.8 (fixed in its Build; resolved at the close when the full `perf:reeval` runs re-evaluate without a checksum failure)
- Source: Story 4.8, Build smoke run `perf:reeval` bundle path (2026-12-18, namespace `armoury-perf-20261218121709-81120-22670`)
- Severity: high
- Resolution: Story 4.8 close (2026-12-19): `reeval/delta.rs::diff` diffs a copy of the current DB, so the live DB keeps its checksum (`delta/tests.rs::the_real_diff_leaves_the_current_database_valid` with the pinned Grype). Both full `perf:reeval` runs rescanned on B without a checksum failure. The run-finish part is DW-180.
- Detail: bundle B (Grype DB `v6.1.10_2026-12-16T06:19:50Z`) imported at 12:40:33Z; `computing the Grype DB delta` from A at 12:40:37Z; `re-evaluation started` at 13:01:43Z (keys 15,992, IDs 38,405, selected 46 of 50). No scan ran on B before the diff. From 13:02:04Z every scan failed: `Grype exited with status 1: Database checksum invalid ... failed to load vulnerability db: bad db checksum (/var/lib/armoury/feeds/grype/v6.1.10_2026-12-16T06:19:50Z/6/vulnerability.db): "xxh64:219a319751342473" vs "xxh64:a08c1d5d3065e866"`. The run then finished `delta` with `selected 46, not_reevaluated 46` at 13:09:43Z. `delta::diff` passes the two live version folders (`<version>/6`) to `grype db diff`, which appears to write to the SQLite files (for example indexes), so the current DB no longer matches its `import.json` checksum; the previous DB is likely changed too. Until the next DB, every new scan fails as well. Not reproduced outside the cluster. Settle: run the diff on copies (or read-only opens) of both DBs, and add a test that scans with the current DB after a diff; then run `perf:reeval` again (both paths).
- Progress (Story 4.8 Build, 2026-12-18): reproduced on the online path (namespace started 13:2xZ): B activated from the feed gate, `computing the Grype DB delta` 13:39:40Z, `re-evaluation started` 14:00:34Z (diff 20m 54s; keys 15,992, IDs 38,405, selected 46 of 50), then `fleet evaluated` 14:05:34Z with `not_reevaluated 46`. `perf/reeval/measure.mjs` counts such a run as a miss (`delta not re-evaluated`, `bundle not re-evaluated`).
- Progress (Story 4.8 Build, 2026-12-18): the failure carries over to the next DB. In the same online smoke run the restarted Pod activated C (fresh folder, 14:56:18Z) and started `full` with 50 selected; it finished 30 s later (14:57:09Z) with `not_reevaluated 46`, and only 4 artifacts were scanned on C in the next 10 minutes. The 46 artifacts whose B rescans failed still had scan jobs with errors (River retries), which `store::finish_ready` does not count as waiting, so C's run did not wait for them either. A fix of the diff alone may leave this second part: a new run should not finish while an older failed rescan of its selection is still retrying.
- Progress (Story 4.8 Build, 2026-12-18): the C scans did recover: the driver saw the whole fleet on C at 15:17:48Z (21 min after C's activation), after `fleet evaluated` had finished C's run at 14:57:09Z with 46 not re-evaluated. So the retried jobs succeed on a DB that no diff touched, which fits the diff as the cause, and the run's finish does not wait for retrying jobs. Record row 2026-12-18T15:18Z.
- Progress (Story 4.8 Build, 2026-12-18): reproduced on the workstation with the pinned Grype 0.122.1 and the real A and B archives: `grype db diff -o json a/6 b/6` exits 0 and changes both `vulnerability.db` files (same size, new mtime 20 s after the start), and `grype db status` then reports `bad db checksum` with the same xxh64 pair as the cluster. With both files and folders read-only the diff fails at once: "failed to hydrate database: failed to open db: unable to analyze DB: attempt to write a readonly database", so Grype runs `ANALYZE` on each DB it opens. Unattended: fixed in Story 4.8, because the delta path is broken for every user and the story cannot measure a re-evaluation whose rescans fail; this is a correctness fix, not tuning (spec Change Log). `reeval/delta.rs::diff` now copies both schema folders into its run folder under `/tmp` and diffs the copies (about 7.6 GB for two DBs while the diff runs, inside the `control-plane.sbom.scratchSizeLimit` emptyDir of 20Gi); the fake Grype of the database tests now writes to the DBs it diffs and refuses a scan of a written DB, and `reeval_runs.rs` checks that the live DBs stay as imported. The second part (a run finishes while failed rescans of its selection still retry) is DW-180.

- Progress (Story 4.8 Build, 2026-12-18, review 1): the online smoke run on the fix (two copies) evicted the control-plane Pod: "The node was low on resource: ephemeral-storage" (lab worker node, about 4 GB free) during the diff, so the new Pod ran `full` on B. Only the current DB is scanned again (`feeds::current`; the previous folder is only kept for this diff and then pruned), so `delta::diff` now copies the current DB only (about 3.8 GB in `/tmp`) and diffs the live previous folder, which keeps the diff's `ANALYZE` statistics. `delta/tests.rs::the_real_diff_leaves_the_current_database_valid` runs the pinned Grype on the fixture DB; `reeval_runs.rs` checks the paths and the current live DB.
- Progress (Story 4.8 Build, 2026-12-19): with the copy, both full runs rescanned on B without a checksum failure (1,945 rescans online in 2.6 h, 368 by bundle; `perf/reeval/record.md` row 2026-12-19T06:22Z (online), row 2026-12-19T06:54Z (bundle)), and the bundle smoke row 2026-12-18T19:46Z finished with `not_reevaluated` 0.

## DW-180: A re-evaluation run finishes while failed rescans of its selection still retry

- Status: resolved
- Owner: `control-plane/src/reeval/` (the next change to `store.rs` `WAITING_JOB`, or the DW-145 fallback work)
- Source: Story 4.8, Build smoke run (2026-12-18), split from DW-179
- Severity: medium
- Detail: `reeval/store.rs` `WAITING_JOB` counts a scan job as waiting only when it has no errors, so a run finishes as soon as each selected rescan has run once, also when they failed and River still retries them (`not_reevaluated` counts them). In the online smoke run the full run on C finished 51 s after its start with 46 of 50 not re-evaluated, while the retries succeeded over the next 21 minutes. `fleet evaluated` then claims a finished run for software that is still being checked. Settle: keep a run waiting while a failed rescan of its selection is retrying (up to its last attempt), and say so in `checking.reevaluating`.
- Resolution (Story 4.15 Build, 2026-12-23): `WAITING_JOB` counts an open scan job until its third failure (about 3 min of backoff), so a run waits for the retries and `checking.reevaluating` shows them (`reeval_fallbacks.rs::a_run_waits_for_the_retry_of_a_failed_rescan`, `a_rescan_that_fails_three_times_is_counted`). A rescan that fails longer counts as `not_reevaluated`.

## DW-181: Re-evaluation misses the one-hour bound at the scale anchor (a 7-day delta selects 93 % of the fleet)

- Status: open
- Owner: Daniel (NFR5; the first cluster with 8 or more cores for the control plane, or a decision on NFR5)
- Source: Story 4.8, Build (2026-12-19)
- Severity: high
- Detail: `mise run perf:reeval` on the 3,030-image scale-anchor fleet, default values plus the D2 feed gate. Online (`perf/reeval/record.md` row 2026-12-19T06:22Z (online)): B activated 02:14Z; diff 27m 48s; 2,828 of 3,030 selected (15,992 match keys, 38,405 IDs from the 7-day delta 2026-12-09 → 2026-12-16); 1,945 rescanned in 2.6 h, so activation → done projects 4.3 h; the full re-check on C projected 4.8 h (638 of 3,030 in 1 h), so ARCH6 keeps the delta (`architecture.md`). Bundle (row 2026-12-19T06:54Z (bundle)): import 4m 43s, diff 23m 31s, the same subset, but only 368 rescans in 2.6 h (Grype runs about 48 s on that node, likely page-cache misses: Grype checks the 3.8 GB DB's hash on each start), projected 20.5 h. Enrichment-only re-joins pass: KEV 30 s, EPSS 46 s, CVE List 6m 01s, OSV 32 s. R11 (online): diff 27m 48s + 2,828 × 11.5 s mean Grype run ÷ 2 scan workers = 5.0 h; a long-lived matcher sidecar saves 5.5 s per scan (spawn + DB open) → 2.8 h, so the sidecar alone does not reach 1 h, and it does not shorten the diff. Options, combinable: narrow the selection (match keys by ecosystem or distro, DW-146), more scan workers with CPU, the R11 sidecar, a shorter diff (`--packages` only, or a cached analysed DB), and a 1-day delta as the normal case (this run used a 7-day delta, the air-gapped weekly bundle). Settle: choose the fix, then run `mise run perf:reeval` both ways again.
- Progress (Story 4.8 close, 2026-12-19): DW-146 is superseded by this entry. The next `perf:reeval` run also records the object-store growth of the rescans (not measured by Story 4.8). DW-109 (read p95 misses on the same fleet) goes to Daniel with this entry.
- Progress (Story 4.9, Build, 2026-12-20): one more full online `perf:reeval` run (row 2026-12-20T00:23Z, revision `b87ad0d689d5`) misses the same gates: diff 24m 39s, 2,828 of 3,030 selected, 430 rescanned in 2.8 h (13.4 s mean Grype run), activation → done projected 18.6 h; full re-check on C projected 3.8 h, so the choice stays `delta`. The enrichment re-joins, the new end-of-life one included (4 s), stay within 1 h.
- Progress (Epic 4 trace, 2026-12-21): Story 4.8 AC 1 and AC 3 are PARTIAL (gaps G4 and G5, P1, criterion not met), and Story 4.13 AC 4 has no scale measure (gap G9, DW-194). The trace gate is FAIL (P1 coverage 67 %), so `main` does not move at the Epic 4 end until Daniel decides.
- Progress (2026-12-21, dev instance, change `kuumwrml` deployed): (1) the first real 1-day delta with the DW-179 fix: DB `v6.1.11_2026-12-21T06:26:26Z` against `2026-12-20`, 112 of 404 artifacts selected (28 %), about 40 min from activation (09:36Z) to the run start (copy and diff), 56 min 37 s of re-match with 2 workers (the full `check:test-db` ran on the same node, so both times are high). The 1-day deltas before the fix selected 57 % and 31 %. Six of the eight dev runs since 2026-12-11 were `full`, because a Pod restart empties the `feeds` emptyDir and loses the previous DB. (2) One Grype 0.122.1 run with the product's environment on a 1- to 3-package input took 48 to 51 s; `-vv` gave `loaded DB ... time=57.0s` and `found vulnerability matches time=38ms`. `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false` changed nothing (48.9 to 49.8 s). The run used 8.3 s of CPU in 48.7 s, so it waits for disk reads: the Pod has `memory.max` 6 GiB, its page cache was full (`file` 5.86 GiB), `memory.events max` was 208,591, and the `feeds` folder holds 8.1 GB (two DBs of 4.1 GB). So the 4.3 GB `vulnerability.db` cannot stay cached, and each scan reads it again. The node has 4 CPUs and about 22 GB of memory. This replaces the R11 estimate above ("a sidecar saves 5.5 s per scan"): where the DB is not cached, almost the whole per-scan cost is the DB load, and a matcher that keeps the DB open saves it. Next measurements: one Grype run with a memory limit that holds the DB (for example 12 GiB), then `perf:reeval` with that limit; more scan workers on a 4-CPU node cannot help while each run waits for the disk.
- Moved (2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md, approved by Daniel): `main` may move at the Epic 4 end with this entry open. The new backlog Story 4.15 owns the fix: choose it from the measured options, keep the previous Grype DB over a Pod restart, and pass `perf:reeval` online and by bundle. The next measurement is one `perf:reeval` run with a control-plane memory limit that holds the DB (about 12 GiB).
- Progress (2026-12-22): the `perf:reeval` run with `ARMOURY_REEVAL_MEMORY=12Gi` (revision `cf8f584ed59f`, started 2026-12-21T18:49Z) did not measure the re-evaluation. At 22:58Z, in the initial evaluation on A (1,822 of 3,030 checked, about 6 per minute), the `okteto` credential command of the kube context failed, so `kubectl` could not read the driver Pod; the row is `fail at driver` (`perf/reeval/record.md`, 2026-12-21T23:05Z). The keep-alive of `perf/namespace.sh` also uses `kubectl`, so Okteto then put the namespace and the dev namespace to sleep. The cluster answered again on 2026-12-22 at 06:31Z; the run's namespace was deleted by hand. The 12 GiB measurement is still to do.
- Progress (2026-12-22, isolated test; corrects the cause in the 2026-12-21 line): two Pods on the lab (Grype 0.122.1 from its release, SHA-256 checked; 2 CPUs; the current Grype DB, 4.18 GB) ran Grype on 3 packages. With a 6 GiB and with a 5 GiB memory limit (the chart default), each run took 3.9 to 4.2 s (DB load 3.6 to 3.9 s), and the DB stayed in the page cache (`memory.events max` +0). After reading two more 4 GB files (as `grype db diff` and its copy do), the runs still took 4.0 to 4.2 s; two runs at the same time took 4.3 to 4.5 s. The hash check made no difference. So a memory limit of 5 GiB holds the DB when nothing else fills the cache, and the 50 s runs of 2026-12-21 came from the dev Pod, whose cache was full of other files (a second DB and the Rust build of `cargo watch`). The 12 GiB `perf:reeval` run is not needed. Not explained yet: the mean Grype run of 11.5 to 14.4 s and the 48 s runs in the `perf:reeval` rows. Candidates: real SBOMs (hundreds of packages, not 3), the work around each run in the scan job, and other load on the node. Next: time one Grype run on a real fleet SBOM, then a short re-evaluation on an evaluated fleet (not a new 8-hour setup).
- Progress (2026-12-22, real SBOMs): one lab Pod with the chart's default limits (4 CPUs, 5 GiB), the pinned Syft 1.57.2 and Grype 0.122.1, the current DB (4.18 GB, held in the page cache throughout), SBOMs of six fleet bases. Grype per run, three runs each: alpine (16 packages) 6.4 to 6.5 s; node bookworm-slim (234) 7.3 to 7.4 s; python slim (96) 7.8 to 8.2 s; golang alpine (38) 8.5 to 8.9 s; podinfo 7.0.0 (122) 9.1 to 9.2 s; eclipse-temurin JRE (46) 10.1 to 10.8 s. Each run is about 3.8 s of DB load plus 2.5 to 6.7 s of matching; the matching time follows the ecosystems, not the package count. This agrees with the 11.5 to 14.4 s means of the `perf:reeval` rows (the scan job's own work and a shared node add the rest). Arithmetic, not a measurement: a 7-day delta (2,828 scans × about 8.5 s ÷ 2 workers) is about 3.3 h after the diff; a 1-day delta at the 28 % seen on dev (about 850 scans) is about 1 h with 2 workers and about 30 min with 4; the R11 matcher that keeps the DB open saves the 3.8 s load, not the matching. So the fix candidates are, in order: more scan workers (`control-plane.scan.workers`; the node CPUs are the limit), a narrower selection (after the DW-144 test), the R11 matcher, a shorter diff. Next measurement: a re-evaluation on an already evaluated fleet with 4 workers, not a new 8-hour setup (Story 4.15).
- Progress (Story 4.15, planning, 2026-12-22): the DB load is not a load. Grype 0.122.1 hashes the whole DB two times in each scan, also with `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false` (anchore/grype issue 3946; pull request 3947 is open; 0.123.0 and 0.124.0 have the same code). With that fix, 3,030 scans of the fleet's bases take 53 to 60 min on a lab Pod with 4 CPUs (171 min today with 2 workers), Grype only, with the same output documents. The CPU is then the limit. The diff costs 24 to 28 min whatever the size of the delta. One Grype run for several SBOMs loses matches and is rejected. Numbers: the Design Notes of the Story 4.15 spec.
- Progress (Story 4.15 Build, 2026-12-23): the fix is in the product: Grype built with pull request 3947, scan workers from the CPU limit, `GOMAXPROCS=1` and `GOGC=400`, and a full re-check at each new DB. Grype only, 4 cores, 5 GiB: 52 min for 3,030 scans (61 min without the two settings). **Not closed:** the proof needs a lab node with 8 or more cores. The three usable workers have 4 (`nproc`), and a Pod that asks for 4.5 CPU stays `Pending`. Then: `mise run perf:reeval` online and by bundle (Story 4.15 T7 to T9).
- Progress (Story 4.15 Build, 2026-12-23): smoke runs of 50 images on 4 cores pass on both paths (`perf/reeval/record.md`, rows 17:07Z and 17:42Z). Projection for 3,030 images: 77 to 97 min on 4 cores, 39 to 49 min on 8 cores if it scales linearly. The margin to one hour is small, so only the run on 8 cores closes this entry.
- Moved (Correct Course, 2026-12-23, `sprint-change-proposal-2026-12-23-no-8-core-node.md`): the lab cannot get a node with 8 cores, so Story 4.15 closes with smoke runs and a projection. **NFR5 at 3,030 images is not proven; 4 cores are projected to miss it.** To settle: (a) `mise run perf:reeval` online and by bundle on 8 cores; or (b) Daniel changes the bound or the scale anchor in the PRD. A full run on 4 cores needs no new hardware and would replace the projection for 4 cores.

## DW-182: The CI `e2e` test container sometimes runs no command for 10 minutes

- Status: open
- Owner: `mise-tasks/ci/e2e` and the `test.e2e` container of `okteto.yaml` (the next change to `ci:e2e`)
- Source: Story 4.9 close (2026-12-20)
- Severity: low
- Detail: In the `e2e` job, `okteto test` prints "Executing test container 'e2e'" and then, 10 minutes later, "Error executing test container 'e2e'", with no `npm ci` or Playwright output. The air-gap container that follows in the same job passes (3/3). Seen on `develop` in CI run 50254867934 attempt 1 (Story 4.7 close, 2026-12-18), run 50465969405 attempt 1 (Story 4.8 close, 2026-12-19) and run 50561285516 attempt 1 (Story 4.9 close, 2026-12-20, 01:01:54Z to 01:12:05Z). Each time a re-run of the failed jobs passed `e2e`, so `ci-gate` goes red without a product defect. Find why the container does not start its command (image pull, Pod scheduling or the Okteto test timeout), then fix it or add a bounded retry with the reason logged.

## DW-183: The Sigstore trusted root is not refreshed

- Status: open
- Owner: `control-plane/src/signing/` (a later `signing` story: an online refresh in connected mode, or a bundle component for air-gapped instances)
- Source: Story 4.10, plan (2026-12-20)
- Severity: low
- Detail: The Story 4.10 amendment (O8) builds the public-good `trusted_root.json` into the binary, with the Helm value `control-plane.signatures.trustedRoot` as a replacement. When Sigstore rotates a Fulcio CA, a CT log or a Rekor key, keyless signatures made after the rotation are `failed` or `untrusted` until an upgrade or an admin-supplied root. Settle: a refresh owned by `signing` (TUF in connected mode) and/or an offline-bundle component, with the root's version in the result.

## DW-184: A digest signed after its check stays `not_signed`

- Status: open
- Owner: `control-plane/src/inventory/signatures/` (the next change to the signature triggers)
- Source: Story 4.10, plan (2026-12-20)
- Severity: low
- Detail: The amendment checks a digest at first discovery, at Check again and at each policy change. CI pipelines often push an image and sign it seconds later; if enumeration sees the digest in between, the result stays `not_signed` until one of those events. Settle: re-check `not_signed` results on re-enumeration at a bounded rate, or when the `.sig` tag or a referrer appears. Story 4.10 Build review (2026-12-20) adds the same gap for `failed`: after its 5 attempts (D4) a check of a registry that stayed down reads `failed` until Check again or the next policy change; the same bounded re-check on re-enumeration would settle both.

## DW-185: The cosign proxy guard breaks registries that redirect blobs to another host

- Status: resolved
- Owner: Daniel, through Correct Course (the guard keeps O8's guarantee, but `architecture.md` O8 and the frozen Story 4.10 bullet still name the closed port; the Build review's Acceptance Auditor routed this as an intent gap)
- Source: Story 4.10, Build, dev deployment check (2026-12-20)
- Severity: medium (the defect is fixed; the decision on the changed mechanism is open)
- Detail: Each `cosign verify` gets `HTTPS_PROXY`/`HTTP_PROXY` on a closed loopback port and `NO_PROXY` = the registry authority (amendment O8; `signature_cosign_calls.rs` asserts exactly that). GHCR (and Docker Hub, ECR, Artifact Registry) answer a blob `GET` with a redirect to another host (`pkg-containers.githubusercontent.com` for GHCR), so cosign cannot read a signature blob. On the dev deployment, with a keyless signer for `ghcr.io/stefanprodan/podinfo`: 7.0.0 (keyless-signed, bundle referrer) read `not_signed` (cosign says "no signatures found" when the bundle blob fails), and 6.9.4 read `failed` (`proxyconnect tcp: dial tcp 127.0.0.1:1: connect: connection refused`). The same cosign call in the Pod without the proxy variables verified 7.0.0 (exit 0) with `--trusted-root`, so the trusted root alone already keeps cosign from TUF. The registry stub of the tests serves blobs itself, so no test sees this. A wrong `not_signed` is a signature shown as missing. Options: (a) a loopback CONNECT proxy in the control plane that refuses the Sigstore hosts (`*.sigstore.dev` and any configured Fulcio/Rekor) and tunnels every other host; (b) `NO_PROXY` with the registry and the hosts it redirects blobs to (learnt from the redirect); (c) no proxy variables, relying on `--trusted-root`, `--insecure-ignore-tlog` for keys and the air-gapped egress NetworkPolicy. Settle: choose through Correct Course, change `cosign.rs` and the `cosign_reaches_only_the_registry` assertions, and add a stub route that redirects blobs to a second host. Build (2026-12-20, Unattended: option (a), the first listed and the one that keeps O8's guarantee): `inventory/signatures/guard.rs` is a loopback CONNECT proxy for each check, gone after it; it refuses `sigstore.dev` and its subdomains, the hosts that the trusted root names (Rekor, Fulcio, CT log, TSA) and every request that is not CONNECT, and tunnels other hosts. Unit tests in `guard.rs`; the 17 signature database tests pass. Dev deployment: with the podinfo 7.0.0 keyless signer, 7.0.0 reads `verified`, other signed tags `untrusted`, unsigned tags `not_signed`, none `failed`. No database test can show the redirect: Go never proxies the loopback stub. Build review (2026-12-20): the guard now reports each host it refused or could not reach, and the check turns a `not_signed` or `untrusted` verdict of that call into `failed` with the host; it logs only the host of a refused plain-HTTP request (a blob URL carries a signed query). `tests/signature_guard.rs` proves the live guard of a held check refuses Sigstore and a trusted-root host and tunnels the registry.
- Resolution (2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md, approved by Daniel): the Correct Course accepts the proxy guard. `architecture.md` O8 now describes the CONNECT proxy of each call, which refuses the Sigstore hosts and tunnels the blob hosts. The frozen Story 4.10 bullet stays as history in its spec.

## DW-186: A signature policy change enqueues every check while it holds the ledger chain lock

- Status: open
- Owner: `perf/scale-anchor/` (the next scale-anchor run) or the next change to `control-plane/src/inventory/signatures/policy.rs`
- Source: Story 4.10, Build review (2026-12-20)
- Severity: medium (unverified)
- Detail: `policy::change` takes `evidence::hold_chain` first (so a discovery during the change is never missed) and then `enqueue_all` reads every artifact in scope and inserts its check jobs in batches of 1000 before the commit. Every other ledger writer waits for that time, and each add or remove in the panel is one such change. At the dev fleet (147 registry artifacts) a change returned at once; no measurement exists at the 3,030-image scale anchor. Settle: time a policy change there; if it is not well under a second, insert the jobs with one `INSERT ... SELECT` or queue one fan-out job in the transaction.

## DW-187: No test shows that an older policy version's check never replaces a newer result

- Status: open
- Owner: `control-plane/tests/blackbox/signatures/watch.rs` (the next change that lets a test steer two held cosign calls)
- Source: Story 4.10, Build review (2026-12-20)
- Severity: low
- Detail: `record` writes only when the stored `policy_version` is not newer (`WHERE ... <= EXCLUDED.policy_version`), and a job of an older version skips. No test overlaps a running version-1 check with version 2: the watched cosign has one global `hold` flag, so a test cannot choose which held call ends first. Removing the `WHERE` would let a late version-1 result make the detail read `pending` until the next trigger. Settle: per-call hold files in the watched cosign, then a test that ends the version-1 call after the version-2 call.
- Progress (Story 4.10 code review, 2026-12-20): the Verification Gap layer filed the same gap (finding F24), and adds that the skip of a job queued for an older version (`job.rs`, `policy.version > args.policy_version`) has no test either: without it a queued job runs cosign again and appends a second entry.

## DW-188: A digest with many signatures can lose cosign's verdict in the stderr tail

- Status: open
- Owner: `control-plane/src/tools/mod.rs` (`read_tail`) and `control-plane/src/inventory/signatures/outcome.rs`
- Source: Story 4.10, code review (2026-12-20)
- Severity: medium (unverified)
- Detail: `tools::run` keeps the last 4,096 bytes of stderr, from the first whole line after the cut. cosign 3.1.6 writes "no matching signatures:" one time for each of its two error lines and then one line for each signature that did not verify. For a digest with many `.sig` signatures (a base image that each nightly build signs again), the tail can start after the prefix, and `verdict` then reads `failed` in place of `untrusted`: five attempts, then "Could not check the signature". The dev fleet (52 `untrusted`, 0 `failed`) did not show it. Settle: sign one digest 20 or more times with keys that the policy does not trust and read the result; if it is `failed`, keep the head of stderr as well as its tail for the classifier (a `tools` change that Syft and Grype callers also see).

## DW-189: A stored tool failure reason can carry a URL with a signed query

- Status: open
- Owner: `control-plane/src/inventory/signatures/job.rs` (`redacted`) and `control-plane/src/inventory/sbom/syft.rs` (`redact`)
- Source: Story 4.10, code review (2026-12-20)
- Severity: medium (unverified)
- Detail: a failed check stores cosign's last stderr line as its reason: in `inventory.signature_checks.reason`, its history, the append-only `artifact.signature_checked` entry, `GET /api/v1/artifacts/{id}` for every role and a warning log line. Redaction replaces the registry credentials and session tokens only. Registries redirect blobs to pre-signed URLs (S3, GHCR), and a Go error for such a read can print the whole URL with its signed query, a short-lived read credential. Not reproduced: in the review's probes cosign hid every blob failure ("no signatures found"), and go-containerregistry redacts URLs in most of its errors. `sbom::syft::redact` has the same gap for Syft. Settle: make a redirected blob read fail after the redirect and read the reason; if a query is in it, cut the query of each URL before the reason is stored.

## DW-190: cosign hides a failed read of one bundle among several, and the deleted-connection skip has no test

- Status: open
- Owner: `control-plane/src/inventory/signatures/job.rs` (the next change to the signature check)
- Source: Story 4.10, code review (2026-12-20)
- Severity: medium
- Detail: cosign 3.1.6 skips a Sigstore bundle that it cannot read and goes on with the others. The code review made `not_signed` stand only after the control plane's own read of the referrers (finding F1), which covers a digest whose every bundle read failed. A digest with two bundles, one of a trusted signer whose read fails and one of another signer, still reads `untrusted` ("no matching signatures"), with no retry; only a blob host that the proxy guard refused or did not reach is caught (R3). Check again corrects it. Also seen in the review's probe (cosign 3.1.6, a local registry): a digest that has only an attestation bundle (`cosign attest`, no signature) reads `untrusted`, because cosign says "no matching signatures exist" for a key signer and "no matching attestations" for a keyless signer; O7 has no words for "an attestation, but no signature". Settle: when the result is `untrusted`, compare the count of bundles that the registry lists with what cosign read (its verbose output), or read each listed bundle through the control plane's own client before the result is trusted. One more case from the review of the fix (F30): the control plane's read counts a Sigstore bundle in the `sha256-<hex>` tag also when the registry's referrers API answers with an index that lists none (a registry that got the API after the signature was pushed); cosign reads only the API then, so such a digest reads `failed` ("the registry lists a signature bundle of this digest, but cosign could not read it") and not `not_signed`. Also open from the Build review (R9): no test shows that a check of an artifact whose connection was deleted is skipped (`job.rs`, `connection_id.is_none()`); a test needs a held check, the deletion of its connection, and then no `failed` row.
- Progress (Story 4.10 third TEA test review, 2026-12-20): two more gaps of the same kind, both low and both tests only. (1) Finding TR11: `registry/referrers.rs::tests::a_read_that_fails_is_an_error_and_never_none` gives the 403 and the 429 of the referrers API with an OCI error body only. With `code: 400..=499` in `no_api` (`referrers.rs:64`) every unit test stays green (run), and a signed image behind a registry that refuses the referrers read with a plain 403 would read `not_signed`. Settle: add `(403, "<html>forbidden</html>".to_owned())` and `(429, "slow down".to_owned())` to `faults` in that test; with both rows the test fails under that change and passes on the current code (run). (2) The 18-minute budget of an attempt (`job.rs`, `CALLS_BUDGET`, Build review R2) has no test (by reading); a test needs a seam for the constants.

## DW-191: OSV findings: other ecosystems, `GIT` ranges and `versions` lists are not evaluated

- Status: resolved
- Owner: Story 4.14 (`control-plane/src/scan/osv/`)
- Source: Story 4.13, Build (2026-12-20)
- Severity: medium
- Detail: the local OSV evaluation (Story 4.13) covers npm, PyPI, Go and crates.io `SEMVER` and `ECOSYSTEM` ranges only. A record that names a Maven, NuGet, RubyGems or Packagist package, a `GIT` range, a `versions` list (not stored since Story 4.4) or a version or bound that does not parse makes no OSV finding; each pass counts such (package, record) pairs as `not_evaluated` in `scan.osv_fleet_evaluated`. Distribution ecosystems (Debian, Alpine and the others) are not even counted: their names carry a release that the purl's `distro` qualifier would have to give. Go `stdlib` versions (`go1.21.1`) do not parse as SemVer and are counted. Also from the Build review (2026-12-20): a record without a CVSS vector or an `Ubuntu` word is `unrated` (Not rated yet), which includes the malicious-package records (`MAL-`) and records whose severity is only in `database_specific` (not stored); they never count toward Needs attention. Settle: decide a rule for `MAL-` IDs, or store `database_specific.severity`. Settle: per ecosystem, a version order (Maven's ComparableVersion, NuGet, RubyGems, Composer) and the purl mapping, each with its own tests; then decide whether distributions are in scope, since Grype's distribution data is usually complete.
- Moved (Epic 4 trace, 2026-12-21): the trace decision is made. Story 4.13 AC 2 is PARTIAL (gap G8, P1) for this scope and for the bundle path (DW-194). The AC says each OSV record that holds a package version; the v1 scope is in `architecture.md`, not in the AC. A story or an AC change needs Daniel, so he is the owner now.
- Moved (2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md, approved by Daniel): the Correct Course accepts the v1 scope in Story 4.13 AC 2 (npm, PyPI, Go and crates.io; the other pairs counted as `not_evaluated`). The other ecosystems, the `MAL-` and `database_specific` rule and the decision on distribution packages are the ACs of the new backlog Story 4.14.
- Progress (Story 4.14, Build, 2026-12-22): the four ecosystems, the `MAL-` and `database_specific` severity rule and the decision on distribution packages (out of scope) are built and recorded in `architecture.md`. What stays not evaluated has its own entry, DW-200. The close of Story 4.14 sets this entry to `resolved`.
- Resolution (Story 4.14 close, 2026-12-23): the four ecosystems, the severity rule and the distribution decision are delivered (CI run 51270618768 on `c0ec9425`). `GIT` ranges, records with only a `versions` list and Go `stdlib` versions move to DW-200 (owner: Daniel).

## DW-192: Four Epic 4 acceptance criteria have words that differ from the product

- Status: resolved
- Owner: Daniel, through Correct Course (`bmad-correct-course`; with DW-170 and DW-185)
- Source: Epic 4 trace, 2026-12-21
- Severity: medium
- Detail: the trace counts an AC as PARTIAL when the product does not do what a clause says. (1) Story 4.10 AC 3 (`epics.md:1590`; ARCH40 at `epics.md:168`): "credentials in per-invocation env (never argv)". The product writes a 0600 `config.json` into a per-call 0700 folder, and the environment only names that folder (`DOCKER_CONFIG`, `control-plane/src/inventory/signatures/cosign.rs`). `architecture.md` "Credentials" decides this, because cosign 3.1.6 reads no credential variable. The AC is P0, so this item and DW-170 keep the P0 coverage below 100 % (gap G3). (2) Story 4.13 AC 4 cites NFR4 for the one-hour bound; the bound is NFR5. (3) Story 4.9 AC 6 names `GET /api/v1/artifacts/{id}` for each package; the package rows are on `/api/v1/artifacts/{id}/packages` (spec decision D7). (4) Story 4.4 AC 4 lists a "check time" in the technical-details block; the block has no such line (gap G11). Settle: Daniel accepts each product behaviour and Correct Course changes the AC words, or a story changes the product.
- Resolution (2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md, approved by Daniel): the Correct Course changes the four AC words: Story 4.10 AC 3 and ARCH40 (a per-call Docker config, never argv), Story 4.13 AC 4 (NFR5), Story 4.4 AC 4 (the block on the Home issue overview; the check time in Story 5.4). Item (3), Story 4.9 AC 6: the AC names the artifact API, and the package rows are on its `/packages` resource; the Correct Course keeps the AC words, and the trace counts this as a weak spot of a FULL criterion.

## DW-193: The technical-details block and the Actively exploited pill are only on Home's issue overview

- Status: resolved
- Owner: Story 5.4 (the pill, the KEV tag and the block with its check time in the Issues detail); was Stories 5.2 and 5.4
- Source: Epic 4 trace, 2026-12-21
- Severity: medium
- Detail: Story 4.3 AC 3 and Story 4.4 AC 4 name Home, Issues and Software detail. `web/src/lib/design/TechnicalDetails.svelte` is used only in `web/src/routes/(app)/IssueOverview.svelte` (Home). The issue rows of the Software detail show the Actively exploited marker and the Found by line, but no pill, no KEV tag and no block. Issues is an empty surface until Epic 5 (Story 4.3, unattended decision). No Playwright spec asserts the marker, the pill, the tag or the block (gaps G10 and G11). Settle: Stories 5.2 and 5.4 render the marker, the pill and the block and add a test for each surface; decide if the Software detail opens the same issue overview.
- Moved (2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md, approved by Daniel): Story 4.3 AC 3 and Story 4.4 AC 4 now name the Home issue overview. Story 5.2 gains one AC: a Software detail issue row opens the issue in the Issues detail, with the pill, the tag and the block. Story 5.4 already lists them.
- Progress (Story 5.2 Build, 2026-12-24): the Issues detail shows the pill, the KEV tag and the block, and a Software detail issue row opens it (`web/e2e/issues.spec.ts`). The rest is Story 5.4.
- Owner change (Story 5.2 close, 2026-12-24): Story 5.2 delivered its part (its AC 8), so Story 5.4 alone owns the entry: the review panel keeps the pill, the tag and the block, and shows the check time.
- Progress (Story 5.4 Build, 2026-12-24): the Review tab shows the pill, the KEV tag and the block with its check time (`checked_at`) beside the review panel (`issues-list.test.ts`, `web/e2e/review.spec.ts`).
- Progress (Story 5.4 Build review, 2026-12-24): `web/e2e/review.spec.ts` reads the check time in a browser. The close of Story 5.4 can set this entry to `resolved`.
- Resolution (Story 5.4 close, 2026-12-24): the Review tab shows the pill, the KEV tag and the technical-details block with its check time beside the review panel. `web/e2e/review.spec.ts` and `issue_detail::the_check_time_is_that_of_the_place_checked_longest_ago` passed in CI run 51664857598 on `8eb0b433`.

## DW-194: OSV findings have no bundle test and no scale-anchor measure, and the fleet bundle size is not recorded

- Status: open
- Owner: `perf/reeval/` (the next `perf:reeval` run, with DW-181) for the two measures; `control-plane/tests/osv_passes.rs` (the next change to the OSV pass) for the bundle path
- Source: Epic 4 trace, 2026-12-21
- Severity: medium
- Detail: (1) Story 4.13 AC 2 says "(connected, or by bundle)". No test makes an OSV finding or an OSV pass from an imported bundle; the path holds by construction, because the import writes the snapshot table that the follower reads (gap G8; Build review finding VO1 was rejected). (2) Story 4.13 AC 4 says "within the same one-hour bound as a feed delta". The only evidence is the assertion in `osv_passes.rs::a_new_osv_snapshot_is_evaluated_and_recorded` on one artifact under a 120 s poll. `perf:reeval` never sets the `fleet` or `full` mode and never reads `scan.osv_fleet_evaluated`, and the pass reads each in-scope artifact one by one (`scan/osv/follow.rs`, `ponytail`) (gap G9). (3) Story 4.5 AC 2 says that a routine fleet-scoped bundle stays in the low hundreds of MB. The only evidence is a manual run (225.6 MB, Story 4.5 Change Log); `perf/reeval/record.md` records no bundle size (gap G7). Settle: a served test that imports a bundle in `fleet` mode and reads the OSV finding and its pass entry; `perf:reeval` runs one path in `fleet` mode, times the OSV pass from the snapshot activation to `scan.osv_fleet_evaluated`, and records the size of bundle B.
- Progress (2026-12-22): item (1) is settled. `control-plane/tests/bundle_import_osv.rs::an_imported_osv_snapshot_makes_findings_only_in_the_instances_own_mode` imports a real signed bundle air-gapped in `fleet` mode and reads the OSV finding, its source in the findings API and the pass of the imported snapshot; then `ids` mode on the same data removes them, so the instance's own mode decides, never the bundle's. It fails when the follower ignores the mode and when it ignores the imported snapshot. Items (2) and (3), the scale-anchor time of the OSV pass and the bundle size in the record, stay open for the next `perf:reeval` run (Story 4.15).
- Progress (Story 4.15 Build, 2026-12-23): `perf:reeval` now runs online in `fleet` mode and times the OSV pass from its snapshot's activation (a gate), and the bundle path records the size of bundle B. The numbers at the scale anchor come with the runs of DW-181.
- Progress (Story 4.15 Build, 2026-12-23): first values from the smoke runs of 50 images: OSV pass 16 s in `fleet` mode, bundle B 231 MB.

## DW-195: The air-gap egress probe can pass its 5-second bound on a host with two addresses

- Status: open
- Owner: `web/e2e/airgap.spec.ts` (the next change to the air-gap spec or to `ci:e2e`)
- Source: Epic 4 trace, epic end push (2026-12-21)
- Severity: medium
- Detail: CI run 50709381868, attempt 1, on `601a67fad4e3` (a commit with documents only): the `e2e` job failed in the `e2e-airgap` container. `airgap.spec.ts:111` failed at line 153 with `tuf-repo-cdn.sigstore.dev:443 fails within 5 seconds` (expected 6 or less, received 10). The state assertion at line 152 passed for each target, so the control-plane Pod reached no blocked host and the egress policy held. The probe is `nc -z -w 5`: `-w` bounds one connect, not the name lookup and not a second address. On 2026-12-21 the host has one A and one AAAA record, and `fulcio.sigstore.dev` and `rekor.sigstore.dev` have one A record each, so two tries of 5 s are the likely cause (not verified in the CI Pod). The same test passed two hours before (run 50696758793, 38.0 s) and in attempt 2 of this run (35.8 s) after one rerun of the failed job. Story 4.10 added the three Sigstore hosts to `BLOCKED`; the control of the test also needs the public hosts from the CI container (DW-158 progress line). A red `ci-gate` with no product defect costs a rerun, and a rerun is Daniel's decision. Settle: bound the whole probe of one target (`timeout 6 nc ...`), or assert the state and one total time, or probe the Sigstore hosts by one fixed address.
- Progress (Story 4.14 close, 2026-12-23): the lab loses about 0.5 to 1 % of the DNS lookups, and each one costs 5.0 s (measured, DW-201). One lost query and one 5 s connect make the 10 s of this entry, so this cause fits better than a second address (not verified in the CI Pod).

## DW-196: The Grype DB schedule test can see the staging folder of the update that just finished

- Status: resolved
- Owner: `control-plane/tests/feed_updates.rs`
- Source: CI run 50873461477, attempt 3 (2026-12-22)
- Severity: low
- Detail: `feed_updates::the_schedule_activates_a_newer_db_and_keeps_the_previous` failed once: after the second DB folder appeared, the folder list also held `.staging-01a29c96-…`. `Feeds::update` renames the imported DB into place and removes its `staging` run folder only when it returns, so for a short time both folders exist. The test listed the folders as soon as the DB folder existed; its third step already waited for the exact list. No product defect: the staging folder goes at the end of the same update.
- Resolution (2026-12-22): the second step now waits (`becomes_true`) until the folder list is exactly the first and the second DB, as the third step does. The assertion is unchanged: a staging folder that stays, or a missing DB folder, still fails it.

## DW-197: A served test can take its own agent port for its HTTP port

- Status: resolved
- Owner: `control-plane/tests/blackbox/mod.rs`
- Source: CI run 51109662965 (2026-12-22)
- Severity: low
- Detail: `evidence_verification::sessions_in_another_time_zone_keep_utc_hashes_and_months` failed once ("0 checkpoint entries ... after 90s"). The harness releases a free port for `ARMOURY_LISTEN_ADDR`; the server's agent port (port 0) then got the same number (43861), so its HTTP bind failed with "Address already in use" and the process ended. The harness has a retry for this, but it saw a successful connect (to the agent port) and waited only 100 ms; the bind failed 350 ms after it. No product defect. The faster runs without the tunnel (DW-129) use ports faster, so it can happen more often.
- Resolution (2026-12-22): `Settings::start` waits for the server's own line `control plane listening`, which it logs after the bind, so a process that lost its port is always seen as exited and the retry starts another.

## DW-198: An OSV test published its records before its software

- Status: resolved
- Owner: `control-plane/tests/osv_modes.rs`, `control-plane/tests/osv_passes.rs`
- Source: CI run 51136833126 (2026-12-22, a documents-only commit)
- Severity: low
- Detail: `osv_modes::pypi_go_and_crates_packages_meet_their_records` published its OSV records before the server started and inserted its artifact after it. In this run the snapshot was active before the follower's first tick, so the pass ran with 0 artifacts and ended the evaluation of that snapshot; the fixture artifact has no scan job, so nothing evaluated it. Reproduced: a 40 s delay before the insert makes the old order fail each time. `osv_passes::a_new_osv_snapshot_is_evaluated_and_recorded` published three records one by one while the server polls each second, so they could land in two snapshots.
- Resolution (2026-12-22): both tests insert the software first and publish all records in one step (`RecordsStub::publish_osv_together`). The new order passes with the same 40 s delay.

## DW-199: A scan that commits during an OSV activation can miss the new OSV snapshot until the next one

- Status: resolved
- Owner: Story 4.15 (`control-plane/src/scan/osv/follow.rs`, `control-plane/src/scan/store.rs`)
- Source: reading, during DW-198 (2026-12-22); not reproduced
- Severity: low
- Detail: `store::done` evaluates OSV in its own transaction. If its read of `enrichment.osv_records` comes before the commit of a new OSV snapshot, and its own commit comes after the follower listed the `done` scans, then neither evaluates that artifact on the new snapshot. It needs an artifact whose scan was not `done` before, and a follower tick inside the transaction (it can wait there for the ledger chain lock). The next scan of the artifact or the next OSV snapshot corrects it, so a finding is late and not lost. Nothing shows it in the meantime.
- Fix idea: store the OSV snapshot ID that each scan evaluated, and let the follower take the artifacts whose ID is older.
- Resolution (Story 4.15 Build, 2026-12-23): reproduced (`osv_passes.rs::a_pass_waits_for_a_scan_that_read_the_older_records` fails without the fix: the pass has 0 artifacts). A scan takes a shared advisory lock before it reads the OSV records, and a pass takes the same lock exclusively before it lists the artifacts, so it waits for the scans that started before it. No snapshot ID for each scan was needed.

## DW-200: OSV findings: records with only a `versions` list, `GIT` ranges and some versions stay not evaluated

- Status: open
- Owner: Daniel (decide on a backlog story that stores the `versions` lists of `MAL-` records; `control-plane/src/enrichment/osv/ranges.rs`)
- Source: Story 4.14, Build and review pass 1 (2026-12-22); the rest of DW-191
- Severity: medium
- Detail: a pass counts these (package, record) pairs as `not_evaluated`: (1) a record with only a `versions` list, which Armoury does not store since Story 4.4. Most malicious-package records are of this kind: in the exports of 2026-12-22, 4,326 of 6,395 RubyGems and 842 of 9,353 NuGet `affected[]` entries have no range, so the `critical` rule for `MAL-` records seldom applies there. (2) `GIT` ranges. (3) Go `stdlib` versions (`go1.21.1`), which are not SemVer. (4) A RubyGems bound with a `-` (`7.0.0-rc3`, 7 records): the platform rule (`1.13.10-java`) also applies to bounds, where a `-` is a prerelease. Not counted: a version that the record lists but that its range does not hold (2,155 Packagist and 44 Maven pairs, mostly a prerelease of the `introduced` bound, `4.0.0-beta` with `introduced: 4.0`), because OSV's own order differs there from Composer's and Maven's.
- Fix idea: store `versions` only for `affected[]` entries without a `SEMVER` or `ECOSYSTEM` range, and hold a package when its version equals a listed one; parse a RubyGems bound with the full `Gem::Version` rule.

## DW-201: One lost connect to a public host fails the control of the air-gap test

- Status: resolved
- Owner: `web/e2e/airgap.spec.ts`
- Source: CI run 51210762739 (Story 4.14 close, 2026-12-23)
- Severity: low
- Detail: `airgap.spec.ts:111` failed at its control (`the test container reaches fulcio.sigstore.dev:443`), before the probe of the control-plane Pod started. The control tried each host one time with a 5 s limit. About 15 minutes later the host answered 10 of 10 connects from the cluster in 24 to 50 ms, so a short network fault is the likely cause (not verified in the CI Pod).
- Progress (Story 4.14 close, 2026-12-23): a likely cause, measured from a Pod on the lab: 200 requests by IP had no slow answer (maximum 17 ms), but 1 of 200 lookups of a Service name and 1 of 100 lookups of `fulcio.sigstore.dev` took 5.0 s, the retry time of a lost DNS query. The control's connect limit is also 5 s, so one lost query ends it.
- Resolution (2026-12-23): the control tries each host again for up to 60 s. The assertions on the control-plane Pod did not change. DW-195 (the 5 s bound of the probe itself) stays open.

## DW-202: The control plane refused connections for some seconds in one `ci:e2e` run

- Status: resolved
- Owner: `mise-tasks/ci/e2e` (print the Pod state on a failure); then the control plane, when the cause is known
- Source: CI run 51218814174, job `e2e` 158203476605, on `d9d1ab4e` (Story 4.14 close, 2026-12-23)
- Severity: medium
- Detail: 4 of 61 specs failed (`a11y.spec.ts:101`, `agent.spec.ts:212` and `:220`, `connections.spec.ts:22`) and 7 did not run, each failure with `connect ECONNREFUSED` on the Service address, from about 01:38:52Z for less than 30 s. That is 2 minutes after the first deployment was ready. The other 50 specs passed, and `e2e-airgap` passed 3 of 3. Unknown: whether the container restarted (a crash) or the Pod only lost readiness; the task prints no Pod state, events or log before it deletes the namespace. The product code is the same as in run 51210762739, where all 61 specs passed. Not reproduced: two full local `mise run ci:e2e` runs passed (2026-12-23), the second beside `check:test-db`; the control plane had 0 restarts and did not lose readiness during the specs.
- Progress (Story 4.14 close, 2026-12-23): `ci:e2e` now prints the Pods, the events and the current and previous control-plane log directly after a failed test, before the redeploy replaces the Pod (`pod_state`). The cause is still unknown; the next failure of this kind shows it.
- Progress (Story 4.14 close, 2026-12-23): the cause is known. CI run 51233095451 on `ff5a5e6e` failed in the same way, and `pod_state` printed it: the Pod was `Evicted` from `worker-2` ("The node was low on resource: ephemeral-storage", request 0), not crashed; the new Pod started 6 s later on `worker-4`. The dev control plane, with a 3.9 GB Grype DB, ran on `worker-2` too, and the root disk has 26 GB. Fix: the chart and the dev container request `ephemeral-storage: 12Gi` (two Grype DBs and a staging import, about 11 GB), so the scheduler counts them. Open until a CI run on the fix passes.
- Resolution (Story 4.14 close, 2026-12-23): the `ephemeral-storage` request. CI run 51244267248 on `b6ede13e` passed the whole `e2e` job (61, durability 1, air-gap 3) with no eviction. One run is not a proof for each node state; `pod_state` prints the reason if it comes back.

## DW-203: The test databases of a full `check:test-db` run fill the node disk, and the kubelet evicts the Pod

- Status: resolved
- Owner: Story 4.14 (close stage; `control-plane/tests/blackbox/database.rs`, `mise-tasks/check/test-db.yaml`)
- Source: CI run 51254700623 on `cd772e6d` (Story 4.14 close, 2026-12-23)
- Severity: medium
- Detail: 213 of 301 database tests failed after 05:26:40Z ("terminating connection due to administrator command", then `PoolTimedOut`). The events of the namespace `armoury-gate` name the cause: `Evicted ... The node was low on resource: ephemeral-storage ... request is 0` on `worker-4`. `Database::create` made a database for each test and nothing dropped it: a partial run on the workstation grew from 228 MB to 1,047 MB in 63 tests, so a full run needs about 4 GB (estimate). Same class as DW-202.
- Fix: each `Database` is dropped at the end of its test (`impl Drop`), and the test Pod requests `ephemeral-storage: 2Gi`. In a run of 21 tests only the databases of the running tests existed. The drop does not use `WITH (FORCE)`: a connection that the server cuts ends the workstation's `kubectl port-forward`, and all later tests fail (tried). A struct that holds a server and its store must declare the server first (`Plane`, `Fleet`, `Signer`).
- Resolution (Story 4.14 close, 2026-12-23): change `wxkmwnsl`. CI run 51270618768 on `c0ec9425`: `check:test-db` 301 of 301 in 795 s, no eviction.

## DW-204: Each new Grype DB stores a new, uncompressed scan result for each image

- Status: open
- Owner: `control-plane/src/blob/` (the next change to stored scan results; decide with Daniel before Epic 9, because it changes how evidence objects are stored)
- Source: Story 4.15, planning (2026-12-22) and Build review pass 1 (2026-12-23)
- Severity: medium
- Detail: `scan/mod.rs` puts Grype's whole JSON output into the object store for each scan. It holds the DB version, so each re-check gives a new object for each image: 308 KiB on average, about 0.9 GB for each update at 3,030 images (estimate from the lab SBOMs), or about 50 daily updates in the default 50 Gi volume, SBOMs not counted. The delta of Story 4.2 selected 93 to 97 % of that fleet, so its growth was almost the same. gzip gives about 90 MB for each update. `perf:reeval` does not record the growth of the object store (asked for in DW-181). Settle: compress the results (and read both forms), or a retention rule for results that a newer scan replaced; add the size of the object store to the `perf:reeval` row.

## DW-205: The delta code of the re-evaluation has no caller

- Status: open
- Owner: Daniel (decide: remove it, or keep it until DW-181 is settled); `control-plane/src/reeval/delta.rs`
- Source: Story 4.15 T8, moved by Correct Course (2026-12-23)
- Severity: low
- Detail: since Story 4.15 each new Grype DB re-checks every stored SBOM. `reeval/delta.rs`, the match-key part of `reeval/store.rs::select`, `feeds::latest_two`, the writes of `inventory.sbom_match_keys` and their unit tests stay without a product caller, marked `expect(dead_code, reason = "Story 4.15 T8")`. The plan removed them only after a measurement on 8 cores projected 45 min or less. That measurement cannot run in the lab. Recommendation: remove them, because the delta was slower than the full re-check in each measurement; the version control keeps the code.

## DW-206: The status and licence filters of the Issues list are only tested at 0

- Status: open
- Owner: Story 7.4 (licence rows) and Story 5.8 (a Mixed issue); Story 5.3 closed its part
- Source: Story 5.2, Build review (2026-12-24), findings V5, A3 and B9
- Severity: medium
- Detail: `control-plane/src/posture/issues/store.rs` fixes the status to `untriaged` and the kind to `vulnerability` in SQL, so no row can show that `status=not_affected`, `mitigated`, `accepted` or `fix_planned`, or `kind=licence`, returns it and that `page.matching` counts it. `control-plane/tests/issue_filters.rs` tests them at 0 only. A wrong arm of the status `CASE` would pass. Settle: when decisions exist, add one issue in each status and one Mixed issue to `issue_filters.rs`; when licence findings exist, add a violation and a warning.
- Progress (Story 5.3 Build, 2026-12-24): `control-plane/tests/issue_filters.rs::each_review_status_filters_and_counts` has an issue in each review status, for the filter, `page.counts` and `page.matching`. Still open: the licence rows (Story 7.4) and a Mixed issue (Story 5.8).

## DW-207: The close stage checks a `readyz` path that the web app answers

- Status: open
- Owner: `.pi/extensions/bmad-flow/extensions/bmad-orchestrator/router.ts` (the close prompt) and `_bmad/custom/story-lifecycle.md` "Dev environment" (Daniel or the steward, `bmad-agent-steward`)
- Source: Story 5.2, close (2026-12-24)
- Severity: medium
- Detail: the close prompt and the lifecycle name `localhost:8080/readyz`. The server has no such route: the SPA fallback answers 200 with `text/html`, also when the database is down. The readiness endpoint is `/api/v1/readyz`, which answers `{"status":"ready","schema_version":33}`. So the stop rule only finds a missing port forward. At this close the agent checked `/api/v1/readyz` too. Also, no `mise run dev` runs when the close stage starts, because the Build session stops it: the closes of Stories 4.15, 5.1 and 5.2 each stopped one time for this. Settle: name `/api/v1/readyz` in both files and in `mise-tasks/check/bmad-flow.test.mjs`, and let the prompt tell the agent to start `mise run dev` when no `okteto up` runs.
- Progress (Story 5.3 close, 2026-12-24): the same again: no `okteto up` ran at the start of the stage. The agent started `mise run dev` itself and checked `/api/v1/readyz` (`schema_version` 34).
- Progress (Story 5.4 close, 2026-12-24): the same again: no `okteto up` ran at the start of the stage. The agent started `mise run dev` itself and checked `/api/v1/readyz` (`schema_version` 34).

## DW-208: A client cannot see that another person decided first

- Status: resolved
- Owner: Story 5.4 (the review panel; EXPERIENCE Open item 30 sets the rule first)
- Source: Story 5.3, Build review (2026-12-24), finding B8
- Severity: medium
- Detail: `POST /api/v1/findings/{id}/decisions` (`control-plane/src/triage/`) takes no "decision I saw", and the answer does not name the decision that it superseded. Two people who review the same issue at once both get 201, the later decision applies, and neither is told. A second click or a retry also records a second, permanent decision with the same content. Nothing is lost: both decisions are in `decisions` and in the ledger. Settle: when UX has the rule for Open item 30, add an optional field with the current decision's ID and answer 409 when it is not the current one, or show the change after the save.
- Progress (Story 5.4 Build, 2026-12-24): the body takes an optional `supersedes`; another current decision gives 409 `decision_changed` and stores nothing (`decision_refusals.rs::a_decision_on_a_changed_issue_stores_nothing`). The review panel always sends it, says who changed the issue, and counts a repeated save after a lost answer as saved.
- Progress (Story 5.4 Build review, 2026-12-24): `decisions.rs::of_decisions_at_once_that_saw_none_only_the_first_is_stored` sends four decisions at once: one 201, three 409, one stored row. The close of Story 5.4 can set this entry to `resolved`.
- Resolution (Story 5.4 close, 2026-12-24): `supersedes` and 409 `decision_changed`. `a_decision_on_a_changed_issue_stores_nothing` and `of_decisions_at_once_that_saw_none_only_the_first_is_stored` passed in CI run 51664857598 on `8eb0b433`.

## DW-209: `main.rs` has two lines left before the 500-line limit

- Status: open
- Owner: the next story that wires a capability in `control-plane/src/main.rs` (Story 5.5 at the latest)
- Source: Story 5.3, Build review (2026-12-24), finding B11
- Severity: low
- Detail: `control-plane/src/main.rs` has 498 lines and `check/lob` fails above 500 (the same as DW-159, resolved in Story 4.11). Settle: move one wiring group, for example the command dispatch or the job client, to a named module before the next capability is wired.

## DW-210: A new decision cannot supersede one whose ledger entry is archived

- Status: open
- Owner: Story 9.7 (retention with archiving)
- Source: Story 5.3, Build (2026-12-24)
- Severity: medium
- Detail: `evidence.append` (migration 0004) refuses a `supersedes` that is not in `evidence.ledger`. Story 9.7 drops ledger partitions older than the retention after it archives them. A decision that is older than that still applies (`triage.decisions` keeps it), so a new decision on the same issue would fail with 500. Settle: when the archive exists, let `evidence.append` accept an entry of an archived segment, or check it against `triage.decisions`; add a test with an archived decision.

## DW-211: `issue_detail` can lose its OSV issues to the 30 s OSV follower

- Status: resolved
- Owner: `control-plane/tests/blackbox/enrichment_rows.rs` (Story 5.4, which runs these tests again)
- Source: Story 5.3, Build (2026-12-24)
- Severity: low
- Detail: `issue_detail::the_detail_explains_the_order` failed one time in a run of 96 tests over the port-forward and passed in the next run: a High issue was in the list and not in the detail that the test read after it. The likely cause, not proven, is in the test data. `scan/osv/follow.rs::pass` reads the newest OSV snapshot and, in a second statement, the newest finished pass. The test writes three snapshots, each with its finished pass. When the follower's tick falls between two of them, the two answers do not match, so it starts a pass in `ids` mode, which removes every OSV finding. The product then only does one pass too many. Settle: hold the pass lock (`osv_pass`) in the test while it reads, or write the three snapshots in one transaction.
- Progress (Story 5.3 close, 2026-12-24): `the_detail_explains_the_order` passed in CI run 51614403428. Owner unchanged.
- Progress (Story 5.4 Build, 2026-12-24): `enrichment_rows::osv` writes all the snapshots and their finished passes in one transaction, so the follower cannot read between two of them.
- Progress (Story 5.4 Build review, 2026-12-24): `the_detail_explains_the_order` passed in a run of 26 database tests over the port-forward. The close of Story 5.4 can set this entry to `resolved`.
- Resolution (Story 5.4 close, 2026-12-24): the test writes its OSV snapshots and their finished passes in one transaction. `the_detail_explains_the_order` passed in CI run 51664857598. The cause was likely and not proven, so open the entry again if the test fails in the same way.

## DW-212: A cluster sign-in secret is in a local agent session file

- Status: open
- Owner: Daniel (only he can change the secret)
- Source: Story 5.4, Build (2026-12-24)
- Severity: high
- Detail: while the Build subagent looked for the cause of a slow cluster link, it printed the workstation's kubeconfig. The output holds the OIDC client secret of the `tsidp-vcluster` entry. The text is in `~/.config/pi/aio/subagents/runs/658c4604-40f5-4183-ae5a-3097b9034a83/child-0/session.jsonl`, and it went to the model provider as part of that session. It is not in this repository (the story diff was searched) and not in Linear. Settle: change the client secret, update the kubeconfig, then delete that session file. To prevent it, agents can use `kubectl config view` without `--raw`, which hides secret values, or a guard can block reads of the kubeconfig.
