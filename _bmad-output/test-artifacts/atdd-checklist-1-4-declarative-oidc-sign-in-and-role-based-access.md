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
storyId: '1.4'
storyKey: 1-4-declarative-oidc-sign-in-and-role-based-access
storyFile: _bmad-output/implementation-artifacts/spec-1-4-declarative-oidc-sign-in-and-role-based-access.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-1-4-declarative-oidc-sign-in-and-role-based-access.md
change: nyluxwun (test(story-1.4): add acceptance tests)
detectedStack: fullstack (Rust control plane, SvelteKit SPA, Helm chart, mise task tests)
generationMode: AI generation from the spec ACs and the I/O matrix (unattended)
executionMode: sequential (one writer)
tddPhase: RED (real failing tests, no test.skip or #[ignore]; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - control-plane/tests/oidc.rs
  - control-plane/tests/oidc_sessions.rs
  - control-plane/tests/roles.rs
  - mise-tasks/check/api.test.mjs
  - mise-tasks/check/chart.test.mjs (four new tests)
  - web/src/lib/auth/session.test.ts (two new tests)
  - web/e2e/sign-in.spec.ts (three new tests)
supportFiles:
  - control-plane/tests/blackbox/idp.rs (fake IdP)
  - control-plane/tests/blackbox/auth.rs (cookie helpers)
  - control-plane/tests/blackbox/database.rs (Store moved from sessions.rs, role session rows)
  - control-plane/tests/sessions.rs (uses the shared Store)
  - charts/armoury/ci/oidc-values.yaml
  - .config/nextest.toml (oidc runs without a database)
  - Cargo.toml, control-plane/Cargo.toml (dev-dependencies aws-lc-rs and base64, already in the graph)
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'OIDC values set: a user signs in by the code flow and gets a cookie session with the mapped role; no mapped role means denial with a clear message' }
  - { id: AC-2, idSource: generated, text: 'OIDC values absent: install succeeds and only bootstrap-admin sign-in is offered' }
  - { id: AC-3, idSource: generated, text: 'IdP unreachable: the bootstrap admin still signs in' }
  - { id: AC-4, idSource: generated, text: 'RBAC: 403 envelope above the role on every route; x-armoury-role on every operation with a spec test; route test with every role; role setting; CI tokens' }
  - { id: AC-5, idSource: generated, text: 'Any role: GET /api/v1/auth/config gives the resolved configuration with secrets redacted; no API changes it' }
---

# ATDD checklist: Story 1.4, declarative OIDC sign-in and role-based access

The tests use the cheapest level that can fail. They run the binary as a black box against an in-process
fake IdP (`blackbox/idp.rs`: discovery, JWKS and token endpoint; RS256 tokens signed with a key made at run
time). Tests that need no session row run without a database; the others use the `test-db` Pod. Chart
renders, a contract read of `api/openapi.yaml`, two Vitest tests and three Playwright specs complete the set.

## Acceptance criteria and tests

| AC | Tests | Level |
| AC-1 OIDC sign-in with the mapped role; denial without a role | `oidc_sessions.rs` `a_mapped_user_signs_in_with_the_highest_mapped_role` (highest role wins, string or array claim, username fallback, row `user_id`, PKCE verifier and client secret at the IdP, no secret in the log), `a_public_client_signs_in_with_pkce_only`; `oidc.rs` start-up validation, authorize redirect (S256, state, nonce, flow cookie), `a_user_whose_claims_map_to_no_role_is_denied_without_a_session`, `a_tampered_or_failed_callback_is_refused_without_a_session` (11 faults), `authorize_counts_against_the_sign_in_address_limit`; `chart.test.mjs` OIDC values, required values, README; `session.test.ts` error messages; `sign-in.spec.ts` `an OIDC denial shows its message on the sign-in page` | integration, chart, unit, e2e |
| AC-2 no OIDC values: install succeeds, bootstrap only | `oidc.rs` `without_an_issuer_oidc_is_off_and_its_routes_are_not_found`; `chart.test.mjs` `the default install has no OIDC settings...`; `session.test.ts` `the sign-in options follow oidc_sign_in...`; `sign-in.spec.ts` `the default install offers only the bootstrap sign-in` | integration, chart, unit, e2e |
| AC-3 IdP outage: bootstrap admin signs in | `oidc_sessions.rs` `the_bootstrap_admin_signs_in_while_the_idp_is_unreachable`; `oidc.rs` `an_unreachable_idp_sends_the_browser_back_with_idp_unavailable` (refused, silent 10 s, redirect not followed) and no IdP contact at start | integration |
| AC-4 RBAC on every route, spec test, route test, CI tokens | `api.test.mjs` `every operation declares x-armoury-role...` (with a self-check that it fails on a broken spec), six public operations, policy table equals the spec; `roles.rs` `every_route_admits_its_role_and_above_and_refuses_every_other_caller` (every route in `operations.json` x anonymous, auditor, analyst, admin, CI token with a valid cookie) | contract, integration |
| AC-5 auth config for any role, secrets redacted, read-only | `roles.rs` `every_role_reads_the_auth_config_with_secrets_redacted` (3 roles, 401 without a session, 405 for POST/PUT/PATCH/DELETE); `api.test.mjs` `the auth configuration is read-only...`; `sign-in.spec.ts` `the admin reads the auth configuration, with OIDC off` | integration, contract, e2e |

Not covered here, and why (Build T2 and T3 write them with the code):

- AC-4 "403 below the role", the role-setting route with both values, and the CI-token-marked route.
  Every real operation of this story is `auditor`, and the spec allows these routes only under
  `#[cfg(test)]`. A black-box test cannot reach them, and a unit test against `rbac.rs` before it exists
  stops the crate from compiling. The T2 route test in `httpapi/mod.rs` covers them.
- The `decide` table, policy validation, and the OIDC config and role-mapping unit tests (T2, T3).

## Red-phase evidence (2026-12-04, before any implementation)

- `cargo nextest run -p armoury -E 'binary_id(armoury::oidc)'`: 7 of 7 fail. `oidc_sign_in` is absent
  (`Null` where `true`/`false` is expected), the OIDC routes answer 404, and `serve` starts with an `http`
  non-loopback issuer ("did not exit within 20s").
- `mise run check:test-db`: 5 new tests fail; the 17 earlier tests pass (the `sessions.rs` refactor
  included). The OIDC routes and `/api/v1/auth/config` answer 404, and `operations.json` does not exist.
  In the outage test the bootstrap sign-in already gives 201; the test fails at the authorize step.
- `node --test mise-tasks/check/api.test.mjs`: 4 of 4 fail (`getAuthConfig` missing, no `x-armoury-role`,
  no policy table).
- `node --test mise-tasks/check/chart.test.mjs`: 3 new tests fail, 10 pass. The default-install guard
  passes now and fails if a default ever adds OIDC settings.
- `vitest run`: the 2 new tests fail (`session.ts exports no signInOptions` / `signInErrorMessage`); 14 pass.
- `mise run e2e e2e/sign-in.spec.ts` against `mise run dev`: the 3 new specs fail (`oidc_sign_in`
  undefined, no alert, `/api/v1/auth/config` 404); the 6 earlier specs pass.
- `mise run check:rust` (rustfmt, clippy `-D warnings`, cargo deny), `check:pins`, `check:secrets`,
  `check:lob`, `svelte-check`, ESLint and Prettier: clean. `lob` warns that `chart.test.mjs` has 490 lines.
- The fake IdP was checked once by hand: its RS256 signature verifies against its JWKS (Python
  `cryptography`), and its token endpoint grants a code only for the matching PKCE verifier.

## Notes for Build

- The tests fix the interfaces listed in the spec Change Log (environment names, `operations.json` shape,
  redirects, `AuthConfig` fields, web exports). They are ordinary code: correct a test with a Change Log reason.
- `chart.test.mjs` is at 490 lines (lob R7 warns at 500). If T5 adds chart tests, move the Story 1.4 block
  to its own file, as `chart-external.test.mjs` does.
- The e2e auth-config spec signs in one more time: 4 sign-ins per run against the address limit of 20.
- Linear: INF-26 is already In Progress and the manifest has no ATDD item, so this stage made no Linear write.
