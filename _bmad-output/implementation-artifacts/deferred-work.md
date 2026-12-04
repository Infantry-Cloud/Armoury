# Deferred work

- source_spec: `_bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`
  summary: CodeQL does not scan script blocks in `.svelte` components, so UI surfaces bypass the SAST gate.
  evidence: An injected `eval(location.hash)` in a `.svelte` file produced no result (Decision 12); a compensating ESLint rule or a CodeQL workaround is needed before UI stories (1.5+).
- source_spec: `_bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`
  summary: `ci:e2e` deploys the PR preview from the branch tip, not the checked-out `GITHUB_SHA`, so a push during the run tests other code.
  evidence: `mise-tasks/ci/e2e` passes `--branch "$GITHUB_HEAD_REF"`; AC-13 specifies the branch, so a SHA-pinned deploy needs a contract change.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`
  summary: The generated rust-axum server crate (`armoury-httpapi`) is outside the workspace lints and calls `.unwrap()` on the request path.
  evidence: `control-plane/src/httpapi/server/generated/src/server/mod.rs:71,98,108`; generated code cannot be edited, so R2 needs a recorded generated-code exemption in AGENTS.md or a different generator template.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`
  summary: Resolved 2026-12-04 (retro AI-1, change `ukqpknlw`): the step counts the analysed databases and fails below one per language (`codeql.test.mjs`). `check/codeql` may pass when a language database is missing, because it skips folders without `codeql-database.yml`.
  evidence: Unverified (maybe-false, medium if true); settle it by forcing one extractor to fail under `--db-cluster` and checking whether the step still prints "no results".

## Deferred from: code review of spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md (2026-11-30)

- `docs/agent-readiness.md` CI design and Aggregate gate tables state phase 3 items (`contracts` job, report uploads, gitleaks full history, `cargo deny`, `npm audit signatures`) as current. Owner: Vera, at the RV hand-over or in AR phase 3.
- The nextest database group is `package(armoury) & kind(test)`, so any non-database integration test in `control-plane/tests/` runs only in `test-db`. Story 1.2 chooses the database-test selector with its first database tests.
- `ci.yml` has no `concurrency` group, so two runs can deploy and test the same `pr-<n>` preview. Correct Course r2 deferred it; the fix adds YAML logic that Boundaries limit to job `if:` conditions.
- Resolved 2026-12-04 (retro AI-1, change `ukqpknlw`, `mise-tasks/check/codeql.test.mjs`): no automated test proves that a CodeQL result fails `check/codeql` (VAL-17 is manual). Add `mise-tasks/check/codeql.test.mjs` with a `codeql` shim that writes one SARIF result when the step next changes.
- `AGENTS.md:74` and `project-context.md` let agents push non-`main` bookmarks (change `volrxxvv`), but the STORY-1.1 Assumption says "The user pushes; the agent never pushes." Needs a Correct Course or a recorded project decision.

## Deferred from: code review of spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md (2026-12-02)

Owner for the AR mechanisms: Vera, at the RV hand-over of this review.

- Resolved 2026-12-02 (Vera RV, change `lvxlnqov`): `mise-tasks/ci/contracts` and `mise-tasks/check/contracts` have no tests. A masked validator exit or a removed missing-report check keeps every test green (R23, L13).
- Resolved 2026-12-02 (SD-14, change `zztozmxk`): `mise-tasks/check/workflows` reads YAML line by line. A block-form `runs-on:`, 4-space indentation or a multi-line `if:` escapes the R13 fork-code check, and `workflow_run` is not banned.
- `mise-tasks/check/lob` misses `#[expect(clippy::unwrap_used)]` outside `main.rs` (R2). R8 checks only direct agent dependencies, without a separator in the path test. It skips any folder named `build` and files of 2 MB or more.
- The Pi guards fail open. An unreadable `.pi/readiness.rules.json` gives no rules. `contract-guard.ts` allows an `apply_patch` whose paths it cannot read. A `file_path` input, a subdirectory cwd or a symlinked missing folder can skip a check. The guard tests (`_bmad/custom/scripts/tests/test_edit_guard.py`) do not run in this repository. `readiness-rules.test.mjs` does not cover the `*** Update File:` patch form.
- Partly resolved 2026-12-02 (SD-13, change `kspmonyw`): `--bookmark main`, patterns and non-forward moves are refused, and the comment names `push.test.mjs`. Still open: `mise-tasks/push` checks the working copy, not the pushed bookmark revision.
- `mise-tasks/ci/contracts` reads `ARMOURY_JUNIT_DIR`, but the gate steps write to `ARMOURY_REPORT_DIR`.
- `docs/agent-readiness.md` still says `cluster`/`ci:cluster` runs CodeQL (L17, R12, CI design) and keeps leftover instruction text after "Done". `SECURITY.md` says every change runs `mise run check`, but fork pull requests run only `fast`.
- `mise-tasks/push` (`jj git push`) and `mise-tasks/ci/contracts` (`jj git init --colocate`) issue jj Git commands. This conflicts with the STORY-1.1 Never rule "git commands issued by a task" and the Assumption "the agent never pushes". It extends the 2026-11-30 deferral and needs Correct Course or a recorded project decision.

## Deferred from: TEA ATDD of spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md (2026-12-03)

- Bundled SeaweedFS (`weed mini` 4.56) serves its filer (8888), WebDAV (7333), master, volume and admin ports without authentication on every interface. A probe Pod read a stored S3 object through ports 8888 and 7333 without keys, while the S3 port returned 403. The S3 keys therefore do not protect stored SBOMs or evidence from other Pods in the cluster. Daniel deferred the hardening (security.toml JWT, loopback binds or an ingress NetworkPolicy) to a later story. Owner: product (Daniel); decide before Story 2.1 stores evidence.
- The default DNS egress rule (`k8s-app=kube-dns` in `kube-system`, port 53) is proven by render only (STORY-1.2 VAL-16). The dev vCluster serves DNS on backend port 1053 from Pods that the rule does not select, so `ci:e2e` uses `networkPolicy.extraEgress`. Prove the default rule on a standard cluster in the air-gap journey (Stories 10.3 and 10.4).
- The migration Job under the egress policy is proven by render only (selector and rules, VAL-16). `ci:e2e` upgrades to `airGapped: true`, and a `pre-upgrade` hook runs before the policy exists. A fresh air-gapped install must prove it (Stories 10.3 and 10.4).
- STORY-1.2 AC-2 "in that order" has no direct oracle: Daniel declined order evidence for VAL-2. Code Review checks the order by inspection.

## Deferred from: Build of spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md (2026-12-03)

- The migration Job is a `pre-upgrade` hook, so it runs before the upgrade creates new objects. An upgrade that adds a Secret or the database the Job needs deadlocks until `helm` times out. This happened in `danielboothcloud` when the Story 1.1 release was upgraded (`evidence/1-2/dev-loop-upgrade-from-1-1.log`); Daniel reset the namespace once. Daniel deferred a switch to `post-install,post-upgrade` (with `readyz` holding the rollout). Owner: product (Daniel); decide before a story adds a Secret or other object that the Job reads.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md`
  summary: The `pre-upgrade` migration hook deadlocks an upgrade that adds a Secret or the database that the Job reads (Build review R20, Edge Case Hunter).
  evidence: `charts/armoury/templates/migrate-job.yaml` runs before the upgrade creates objects; seen in `evidence/1-2/dev-loop-upgrade-from-1-1.log`. Same item as the B2 entry above, which Daniel deferred.

## Deferred from: code review of spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md (2026-12-03)

- Air-gapped installs from a private registry: the chart has no `imagePullSecrets`, and the README does not list the bundled image values (`postgres-age.image`, `seaweedfs.image`) for a mirror. New public surface; decide in the air-gap journey (Epic 10).
- The application login cannot create new AGE labels: a Cypher `CREATE` with a new label needs `CREATE` on schema `armoury` and writes to `ag_catalog.ag_label`. Decide in the first story that stores graph data (labels created by migrations, with a test as the application login).
- `lookup` returns nothing under `helm template` (Argo CD, Flux post-render), so each sync generates new passwords that the kept volume rejects. Needs `existingSecret` values for the bundled credentials and a README note.
- Unverified, medium if true: `ensure_bucket_until` retries only connection errors. If `weed mini` answers 5xx while it starts, the migration Job (`backoffLimit: 0`) fails and the install needs a second command. Settle by probing the S3 port during a SeaweedFS start; AWS also documents 500/503 as retryable.
- TEA Test Review of STORY-1.2 (score 70, Request Changes): 4 HIGH findings in locked tests: the VAL-16 external loop runs zero times (`mise-tasks/check/chart.test.mjs:302`), VAL-9 checks messages in loops over empty lists (`control-plane/tests/migrate.rs:265`), VAL-8 selects the Ingress result with `if`/`continue` (`chart.test.mjs:245`), VAL-5 waits a blind 5 s (`control-plane/tests/queue.rs:92`). Daniel chose recorded test debt at Code Review (2026-12-03): all tests pass, and `chart-external.test.mjs` closes the VAL-16 external gap. Owner: TEA; fix at the next Correct Course that touches these files.

## Deferred from: planning of spec-1-3-sign-in-with-the-bootstrap-admin.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md`
  summary: Trusted-proxy support for the sign-in address limit: behind an ingress, a proxy or SNAT, all clients share one address bucket (20 tries per 15 min).
  evidence: The plan keys the limit on the TCP peer address and ignores `X-Forwarded-For`, because a client can spoof that header. A `trustedProxies` CIDR value is new public surface; decide when the chart exposes the web app through an ingress.

## Deferred from: Build review of spec-1-3-sign-in-with-the-bootstrap-admin.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md`
  summary: A new bootstrap admin password or username does not end the sessions that already exist; they stay valid up to the maximum lifetime (24 h).
  evidence: `session::touch` checks only the ID hash and the times. The control plane reads the Secret only at start. Recommended fix: store a credential fingerprint in each row and match it in `touch`, or document "restart, then delete the rows". The intent does not cover rotation, so Daniel decides.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md`
  summary: The address limit keys on the full IPv6 address, so one client with a /64 range can spread its attempts, and the limiter maps can grow inside a window.
  evidence: `httpapi::limit_sign_in_by_address` uses `peer.ip().to_canonical()`; `Limiter::prune_if_large` drops only expired keys. Recommended fix: key IPv6 by its /64 prefix and cap the number of keys. The frozen intent says "the TCP peer address", so the key change needs Daniel.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md`
  summary: `AGENTS.md` "Layout" does not list the new `control-plane/src/auth/` capability or `web/src/lib/auth/`.
  evidence: `AGENTS.md` lists `src/{postgres,blob,health,instance}/` and `src/lib/{command,design,theme}/`. Agent-context files change only with Daniel's agreement.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md`
  summary: No test shows that `helm upgrade` keeps the generated bootstrap admin password.
  evidence: `chart.test.mjs` uses `helm template`, where `lookup` is empty; e2e signs in before the air-gapped upgrade and not after it. The test needs state across the two `okteto test` containers; the `keepOrGenerate` helper predates this story.

## Deferred from: code review of spec-1-3-sign-in-with-the-bootstrap-admin.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md`
  summary: The insecure-origin warning on the sign-in page and the sign-out failure alert on the home page have no test.
  evidence: No test names `isSecureContext` or "Sign-out did not work"; the e2e run is always a secure context and Vitest has no component tests. Both pages are placeholders that Story 1.6 replaces. Fix there: `page.route('**/api/v1/sessions/current', …)` with a 500 for the sign-out alert.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md`
  summary: The chart test reads the NOTES template text, not the rendered NOTES.
  evidence: Helm 4.3.1 `helm template` prints no NOTES. `KUBECONFIG=/dev/null helm install … --dry-run=client` prints them without a cluster, but `AGENTS.md` allows only `lint`, `template` and `package`. The test now requires the `armoury.bootstrapAdmin.secret` helper in the command, and the rendered value of that helper is tested through the control-plane env. Daniel decides on the helm rule.

## Deferred from: Build review of spec-1-4-declarative-oidc-sign-in-and-role-based-access.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md`
  summary: With OIDC on behind an ingress, SSO starts share the 20-per-15-minute address budget with the bootstrap admin, so an IdP outage with many retries can lock the bootstrap admin out (medium).
  evidence: The frozen constraint says `authorize` "counts against the sign-in address limit", and `track_peer_address` keys on the TCP peer (one address behind a proxy). This conflicts with AC 3 (bootstrap sign-in during an outage). Recommended fix: give OIDC starts their own bucket, or add trusted-proxy support (the Story 1.3 deferral). Daniel decides, because the frozen intent changes.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md`
  summary: The OIDC callback has no rate limit, and its flow cookie is not authenticated, so an anonymous client can make the control plane call discovery, JWKS and the token endpoint for each request (medium).
  evidence: A forged `__Host-armoury-oidc=s.n.v` with `state=s` and any `code` passes the pre-checks in `Oidc::finish`; two review layers confirmed IdP requests after `authorize` answered 429. Options: count the callback against the address limit (makes the deferral above worse), or MAC the flow cookie with a key (needs a shared key for several replicas). The spec limits only `authorize`, so Daniel decides.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md`
  summary: A browser that starts SSO over the address limit gets the raw JSON 429 page, not the sign-in page with a message (low to medium).
  evidence: `track_peer_address` answers 429 with the envelope before the handler; `startOidcSignIn` documents the 429. Recommended fix: a 303 to `/sign-in?error=too_many_attempts` and a message in `OIDC_ERRORS`. This changes the contract of `startOidcSignIn`, so it goes with the address-limit decision above.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md`
  summary: The generated policy table `control-plane/src/auth/generated/operations.json` is not in the generated-code guards (readiness rule R20, `GENERATED` in `mise-tasks/check/lob`), and `AGENTS.md` "Layout" does not list it.
  evidence: `check:api` regenerates and compares the file, so CI catches a hand edit, but the write-time guard does not. The guards and `AGENTS.md` are agent-context and mechanism files that change only with Daniel's agreement.

## Deferred from: code review of spec-1-4-declarative-oidc-sign-in-and-role-based-access.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md`
  summary: OIDC sign-in cannot use an IdP whose certificate comes from a private CA, which is the usual IdP of an air-gapped install (medium).
  evidence: The IdP client trusts only the public CA roots, and the chart has no CA bundle value (`charts/armoury/README.md`, issuer row). The object store and `sslMode: verify-full` have the same limit. Recommended fix: one `global.tls.caBundle` value (an existing ConfigMap or Secret) that the control plane adds to its trust roots for the IdP, the object store and the database. New public surface, so Daniel decides; the air-gap journey (Epic 10) is the natural place.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md`
  summary: An OIDC session keeps its role after `global.auth.oidc.roles` changes, the issuer changes or OIDC is turned off, up to the maximum session lifetime (24 h) (medium).
  evidence: `session::touch` checks only the ID hash and the times; the frozen intent fixes the role at sign-in. The README now states this. Same class as the Story 1.3 item about a new bootstrap password. Recommended fix for both: store a configuration fingerprint in each row and match it in `touch`, or document "delete the rows of `public.sessions` after the change".
- source_spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md`
  summary: No test sends a real session below a route's role through the served router and expects 403, because every operation declares `auditor` (low).
  evidence: The unit test of `caller_of` pins the role and the Bearer rule, and the `#[cfg(test)]` routes pin the 403 with an injected caller. `control-plane/tests/roles.rs` is table-driven and asserts 403 for `rank(role) < rank(operation.role)`, so the first operation above `auditor` closes the gap with no new test. Check this in the review of that story.


## Deferred from: closure of spec-1-4-declarative-oidc-sign-in-and-role-based-access.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md`
  summary: CodeQL is red on `develop` with 25 results, so the Epic 1 end (green `codeql`) is blocked. Fix them in the next change (story-lifecycle.md "Gate and CI") (high).
  evidence: Run 47274170333 (`528e5d45`) and run 47256716795 (`1d20f5b8`, Story 1.3) fail in `mise run ci:codeql`. Results: `rust/hard-coded-cryptographic-value` at `control-plane/src/auth/api.rs:160`, `auth/mod.rs:355,373-377,382,384-387` and `httpapi/tests.rs:39`; `rust/cleartext-logging` at `auth/mod.rs:390`, `tests/blackbox/mod.rs:320`, `tests/blackbox/auth.rs:98,99` and `tests/oidc_sessions.rs:69,72,83,91,98,128,159`; `rust/weak-sensitive-data-hashing` at `auth/mod.rs:167`. Fix each real result, or dismiss a false result with a reasoned `query-filters` entry in `.github/codeql/codeql-config.yml`.

## Deferred from: code review of spec-1-5-design-tokens-and-the-light-and-dark-themes.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-5-design-tokens-and-the-light-and-dark-themes.md`
  summary: The shadcn variables outside the DESIGN.md mapping table (`--sidebar-accent-foreground`, `--destructive-foreground`, `--chart-4`, `--chart-5`) are undefined, so stock shadcn-svelte primitives that use them get no colour; decide their roles when Story 1.6 installs the sidebar (low).
  evidence: `web/src/lib/theme/theme.css` resets `--color-*` and maps only the table rows; DESIGN.md says unlisted shadcn tokens "inherit", which no longer has a value to inherit.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-5-design-tokens-and-the-light-and-dark-themes.md`
  summary: The `mise run dev` container runs `cargo watch` without `armoury migrate` and serves the web build baked into the image, so a new migration or a web change needs a manual step until the next `okteto up --deploy` (medium).
  evidence: Story 1.5 verification needed `armoury migrate` and a copy of `web/build` into the dev container (spec Change Log); `okteto.yaml` `dev.control-plane.command` runs only `cargo run`.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-5-design-tokens-and-the-light-and-dark-themes.md`
  summary: The AGENTS.md layout lists `control-plane/src/{postgres,blob,health,instance}/` and not the new `preferences/` capability (low).
  evidence: Story 1.5 adds `control-plane/src/preferences/mod.rs`; agent-context files change only with Daniel's agreement.

## Deferred from: closure of spec-1-5-design-tokens-and-the-light-and-dark-themes.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-5-design-tokens-and-the-light-and-dark-themes.md`
  summary: CodeQL is still red on `develop` (26 results), so the Epic 1 end stays blocked. The 25 Story 1.3/1.4 results are open (see the Story 1.4 closure entry); the new Story 1.5 result is fixed locally in change `pnsnvzzn` and needs CodeQL confirmation at the next push (high).
  evidence: Run 47284668567 (`9364fac9`) fails in `mise run ci:codeql`. New result: `js/identity-replacement` at `web/src/lib/theme/tokens.test.ts:13` (a `.replace` of `0.` with itself). The 25 Rust results moved by a few lines in `auth/api.rs` (172) and `auth/mod.rs` (356-391); the rules and files are unchanged.


## Deferred from: Build review of spec-1-6-app-shell-sidebar-navigation-and-the-empty-home-page.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-6-app-shell-sidebar-navigation-and-the-empty-home-page.md`
  summary: No test proves that sign-out clears the svelte-query cache (`queryClient.clear()` in `web/src/routes/(app)/+layout.svelte`), so the first later query with role- or user-scoped data and a key without the username could show the previous user's answer (low).
  evidence: Deleting the `clear()` call fails no test. Nothing leaks in Story 1.6: preferences are keyed by username and `auth/config` is the same for every role. A proof needs a second sign-in in `shell.spec.ts` (sign in again without a page load, hold `auth/config`, expect the skeleton), which counts against the address limit of 20 attempts in 15 minutes.

## Deferred from: closure of spec-1-6-app-shell-sidebar-navigation-and-the-empty-home-page.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-6-app-shell-sidebar-navigation-and-the-empty-home-page.md`
  summary: CodeQL is still red on `develop` (26 results), so the Epic 1 end stays blocked. The 25 Story 1.3/1.4 results are open (see the Story 1.4 closure entry); the Story 1.5 result is confirmed fixed; the new Story 1.6 result is fixed locally in change `mrowspol` and needs CodeQL confirmation at the next push (high).
  evidence: Run 47295008515 (`ee35fec0`) fails in `mise run ci:codeql`. New result: `js/incomplete-multi-character-sanitization` at `web/src/routes/(app)/surfaces.test.ts:122` (a separate `<!--` replace in the test `text` helper). The 25 Rust results are at the same lines as in run 47284668567.

## Deferred from: Build review of spec-1-7-accessibility-message-catalogue-and-responsive-baseline.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-7-accessibility-message-catalogue-and-responsive-baseline.md`
  summary: The shadcn `cn()` merge drops an Armoury type size beside a colour role (`text-13 text-text-2` becomes `text-text-2`), so the Story 1.6 dropdown label and content may render at the body size instead of 13px and 14px (medium).
  evidence: The Story 1.7 tooltip skips `cn()` for this reason (`tooltip-content.svelte`); running `cn` on the `dropdown-menu-label.svelte` and `dropdown-menu-content.svelte` base strings shows the size class removed. The fix teaches the tailwind-merge configuration the nine size tokens and adds a unit test; it touches Story 1.6 primitives.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-7-accessibility-message-catalogue-and-responsive-baseline.md`
  summary: Resolved 2026-12-04 (Story 1.9, change `yxyznkmm`). Svelte `transition:`, `in:`, `out:` and `animate:` directives run through the Web Animations API, which the global reduced-motion rule in `theme.css` does not stop (low). The `celebratory animation` guard in `web/src/lib/theme/guards.ts` now bans the directives, `svelte/transition`, `svelte/animate` and `svelte/motion` imports, `element.animate()` and the CSS `animation` property.
  evidence: No component uses them today. `animation: none !important` affects CSS animations only. Story 1.9 (banned-pattern guards) is the natural home for a rule that bans the directives or routes them through one shared setting.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-7-accessibility-message-catalogue-and-responsive-baseline.md`
  summary: The Rust test `armoury::sign_in the_address_limit_counts_the_peer_address_and_ignores_forwarded_headers` failed once with `Connection reset by peer` (os error 54) in `mise run check:test-rust`, then passed on the next run with no change (low).
  evidence: Observed during the Story 1.7 Build verification on macOS; Story 1.7 changes no Rust code. A repeat run of `mise run check:test-rust` in a loop would show the flake rate; the likely cause is the test client reading after the server closes a refused connection.

## Deferred from: closure of spec-1-7-accessibility-message-catalogue-and-responsive-baseline.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-7-accessibility-message-catalogue-and-responsive-baseline.md`
  summary: CodeQL is still red on `develop` (26 results), so the Epic 1 end stays blocked. The 25 Story 1.3/1.4 results are open (see the Story 1.4 closure entry). The Story 1.6 test-helper result survived its fix `mrowspol`; change `ttzomkrw` fixes it locally and needs CodeQL confirmation at the next push (high).
  evidence: Run 47310444816 (`f4e2ccd4`) fails in `mise run ci:codeql`. `js/incomplete-multi-character-sanitization` at `web/src/routes/(app)/surfaces.test.ts:124` (the one-pass `<[^>]*>` replace). A local JavaScript CodeQL analysis of `ttzomkrw` gives no result. The 25 Rust results are at the same lines as in run 47295008515.

## Deferred from: closure of spec-1-8-command-palette-and-keyboard-map.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-8-command-palette-and-keyboard-map.md`
  summary: CodeQL is still red on `develop` (25 results), so the Epic 1 end stays blocked. All 25 are the known Story 1.3/1.4 Rust results (see the Story 1.4 closure entry). The Story 1.6 test-helper result is gone, so the Story 1.7 closure item for `ttzomkrw` is resolved. Story 1.8 adds no result (high).
  evidence: Run 47325460005 (`bdb632e4`) fails in `mise run ci:codeql` with `codeql: 25 result(s)`: `rust/hard-coded-cryptographic-value`, `rust/cleartext-logging` and `rust/weak-sensitive-data-hashing` in `control-plane/src/auth`, `control-plane/src/httpapi/tests.rs` and `control-plane/tests`. No JavaScript result.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-9-banned-pattern-guards.md`
  summary: The repository layout block in `AGENTS.md` does not name the new frontend guide `web/README.md`, so an agent may miss the banned-pattern list (low).
  evidence: Build review finding (Story 1.9); the fix edits an agent-context file, which the Build triage rules defer.

## Deferred from: closure of spec-1-9-banned-pattern-guards.md (2026-12-04)

- source_spec: `_bmad-output/implementation-artifacts/spec-1-9-banned-pattern-guards.md`
  summary: CodeQL is still red on `develop` (25 results), so the Epic 1 end (the `main` move) is blocked. All 25 are the known Story 1.3/1.4 Rust results (see the Story 1.4 closure entry). Story 1.9 adds no result. Fix them, or dismiss each with a reasoned `query-filters` entry, before `main` moves (high).
  evidence: Run 47335848050 (`a94d510f`) fails in `mise run ci:codeql` with `codeql: 25 result(s)`: `rust/hard-coded-cryptographic-value` at `auth/api.rs:172`, `auth/mod.rs:356,374-378,383,385-388` and `httpapi/tests.rs:39`; `rust/cleartext-logging` at `auth/mod.rs:391`, `tests/blackbox/mod.rs:320`, `tests/blackbox/auth.rs:98,99` and `tests/oidc_sessions.rs`; `rust/weak-sensitive-data-hashing` at `auth/mod.rs:167`. No JavaScript result.
