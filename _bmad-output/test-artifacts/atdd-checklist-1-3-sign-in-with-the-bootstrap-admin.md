---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-04'
storyId: '1.3'
storyKey: 1-3-sign-in-with-the-bootstrap-admin
storyFile: _bmad-output/implementation-artifacts/spec-1-3-sign-in-with-the-bootstrap-admin.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-1-3-sign-in-with-the-bootstrap-admin.md
change: vpnlvnwl (test(story-1.3): add acceptance tests)
detectedStack: fullstack (Rust control plane, SvelteKit SPA, Helm chart, mise task tests)
generationMode: AI generation from the spec ACs and the I/O matrix (unattended)
executionMode: sequential (one writer)
tddPhase: RED (real failing tests, no test.skip; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - control-plane/tests/sign_in.rs
  - control-plane/tests/sessions.rs
  - control-plane/tests/grants.rs (one new test)
  - mise-tasks/check/api.test.mjs
  - mise-tasks/check/chart.test.mjs (four new tests)
  - web/src/routes/layout.test.ts
  - web/e2e/sign-in.spec.ts
  - web/e2e/durability.spec.ts (session survives the Pod deletion)
supportFiles:
  - control-plane/tests/blackbox/mod.rs
  - control-plane/tests/blackbox/auth.rs
  - control-plane/tests/blackbox/database.rs
  - web/e2e/cluster.ts
  - .config/nextest.toml
  - okteto.yaml
---

# ATDD checklist: Story 1.3, sign in with the bootstrap admin

The tests use the cheapest level that can fail. They use the binary as a black box (no database, or the
`test-db` AGE Pod), chart renders, a contract read of `api/openapi.yaml`, one Vitest guard test, and
Playwright only for the browser behaviour.

## Acceptance criteria and tests

| AC | Tests | Level |
| --- | --- | --- |
| AC1 sign-in gives an httpOnly, Secure, SameSite cookie; the user is admin; no token in web storage | `sessions.rs` `sign_in_issues_a_secure_cookie_and_stores_only_its_hash`; `sign-in.spec.ts` `the bootstrap admin signs in and signs out`; `layout.test.ts` (3 guard tests); `sign_in.rs` `serve_refuses_to_start_without_the_bootstrap_admin_password`; `chart.test.mjs` bootstrap Secret and `existingSecret` tests | integration, e2e, unit, chart |
| AC2 generic failure, log without the credential, 5 per username and 20 per address in 15 min | `sign_in.rs` wrong-credential, username block, address limit (with `X-Forwarded-For` and `Forwarded`), settings tests; `sessions.rs` `a_successful_sign_in_resets_the_username_failures`; `chart.test.mjs` settings test; `sign-in.spec.ts` generic message test | integration, chart, e2e |
| AC3 401 with the `{error:{code,message}}` envelope without a session | `sign_in.rs` secured versus public operations, and fail-closed lookup with an error log; `api.test.mjs`; `sign-in.spec.ts` API 401 test | integration, contract, e2e |
| AC4 sign-out invalidates the session and clears the cookie | `sessions.rs` `sign_out_deletes_the_row_and_clears_the_cookie`; `sign-in.spec.ts` sign-out half | integration, e2e |
| AC5 hash-only row, restart survival, idle 8 h and maximum 24 h from Helm values | `sessions.rs` hash, default limits, set limits, restart tests; `grants.rs` `migrate_grants_the_application_login_the_sessions_table`; `durability.spec.ts` | integration, e2e |
| AC6 NOTES tell how to retrieve the credential without printing it | `chart.test.mjs` NOTES and README test (static: `helm template` does not render NOTES) | chart |

Not covered here: the limiter window expiry and "refused attempts do not count". A black-box test
must wait 15 minutes for them, so they stay with the T3 limiter unit tests (injected clock).

## Red-phase evidence (2026-12-04, before any implementation)

- `cargo nextest run -E 'binary_id(armoury::sign_in)'`: 8 of 8 fail. 7 get 404 where 401, 422 or 429 is
  expected, because the routes do not exist. `serve` keeps running without the password ("did not exit within 20s").
- `mise run check:test-db`: 7 new tests fail; the 10 earlier tests pass. The sessions tests get
  "sign-in answered 404", and the grants test gets `relation "public.sessions" does not exist`.
- `mise run check:test-tasks`: 5 new tests fail; the 28 earlier tests pass. `securitySchemes.session` is
  undefined, the `ARMOURY_BOOTSTRAP_*` settings are missing, and NOTES has no retrieval command.
- `vitest run src/routes/layout.test.ts`: 3 of 3 fail (`+layout.ts exports no load function`).
- `playwright test e2e/sign-in.spec.ts` against `mise run dev`: 3 of 3 fail. The deployment has no bootstrap
  credential yet, and `GET /api/v1/me` gives 404 where 401 is expected.
- `cargo clippy --all-targets -D warnings`, `cargo fmt --check`, `svelte-check`, ESLint and Prettier: clean.

## Notes for Build

- The tests fix the environment names, the error codes, the `id_hash` rule and the web guard interface.
  The spec Change Log lists them. The tests are ordinary code: correct one with a Change Log reason.
- `playwright.config.ts` still needs the Chromium `--unsafely-treat-insecure-origin-as-secure` flag
  for the in-cluster run (T8). Without it the `Secure` cookie fails in `ci:e2e` only.
- The e2e specs sign in 3 times per run, and the durability spec signs in once.
