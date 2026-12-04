---
title: 'Story 1.4: Declarative OIDC sign-in and role-based access'
type: 'feature'
created: '2026-12-04'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '1-4-declarative-oidc-sign-in-and-role-based-access'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Only the bootstrap admin can sign in, and every signed-in caller can call every route. Teams need company SSO, and every later surface needs a server-side role check that the contract declares.

**Approach:** Extend the `auth` capability with an OIDC code flow (`openidconnect`, PKCE, nonce) configured only by Helm values, which creates the same Postgres session with a role mapped from one ID-token claim. Add an RBAC layer that reads `x-armoury-role`, `x-armoury-role-setting` and `x-armoury-ci-token` from a policy table that `gen:api` derives from `api/openapi.yaml`, and a read-only `GET /api/v1/auth/config`.

## Boundaries & Constraints

**Always:**
- Every operation in `api/openapi.yaml` declares `x-armoury-role`. Public operations (`security: []`) declare `auditor`; anonymous callers pass only there.
- Role order admin > analyst > auditor. When the named role setting is `true`, a route also admits the next lower role. A setting that is missing counts as `false`.
- Any `Authorization: Bearer` request is a CI-token caller and never a user, also when a cookie is present. It gets 403 on every route that is not marked `x-armoury-ci-token: true`, public routes included.
- RBAC fails closed: a matched route without a policy gets 403 and an error log. A role below the policy gets 403 `forbidden` with the envelope. No session on a secured route gets 401 `unauthenticated`.
- OIDC: authorization code flow with PKCE (S256), `state` and `nonce`. The ID token signature (JWKS), `iss`, `aud`, `exp` and `nonce` are verified. The HTTP client follows no redirects and has a 10 s timeout.
- `serve` never contacts the IdP at start. It fetches discovery and JWKS at each OIDC step, so an IdP outage affects only OIDC sign-in.
- The flow state (`state`, `nonce`, PKCE verifier) is in the cookie `__Host-armoury-oidc`: `HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=600`. Each callback answer clears it.
- The role comes from one top-level ID-token claim (a string or a string array). The highest mapped role wins. No mapped value means the user is denied, no session is created, and the redirect goes to `/sign-in?error=no_role`.
- An OIDC session row has `user_id` `<issuer>#<sub>` and the username from `usernameClaim`, then `email`, then `sub`. The role is fixed at sign-in.
- `GET /api/v1/auth/config` gives every role the resolved settings. Each secret shows as `"redacted"` and its value never appears. There is no method to change it.
- `GET /api/v1/auth/oidc/authorize` counts against the sign-in address limit.
- Logs never hold a token, an authorization code, `state`, `nonce`, the verifier, the client secret or the cookie value.

**Never:**
- No UI wizard and no API that changes the auth configuration. No Settings → Access panel (later Settings stories).
- No CI-token store, issuance or verification (Story 11.1). Until then, a Bearer request on a marked route gets 401. No real `x-armoury-role-setting` route or Helm setting (Story 9.5).
- No test-only route in a release binary: test routes exist only under `#[cfg(test)]`.
- No edit of generated code and no new generator template override. No `user_preferences` (1.5).
- No OIDC client secret in values or the settings ConfigMap: an existing Secret only, read by the control plane and never by the migration Job.
- No RP-initiated logout at the IdP: sign-out ends only the Armoury session.

**Decisions (unattended, 2026-12-04):**
- `openidconnect =4.1.0` without default features, over the workspace `reqwest` through its async HTTP-client interface. `deny.toml` ignores `RUSTSEC-2023-0071` (`rsa`, Marvin attack) with a reason and an expiry. Reason: Armoury only verifies RS256 signatures with public keys and does no RSA decryption or signing.
- An `http://` issuer is accepted only for a loopback host (tests). Every other issuer must be `https://`.
- The role changes in the IdP apply at the next sign-in, at most one maximum session lifetime later.
- The OIDC round trip is proven by black-box tests with an in-process fake IdP. There is no browser e2e of OIDC, because no IdP runs in the dev cluster.
- `serve` resolves the caller once in the RBAC layer, and the generated handler resolves the session again. Ceiling: two session reads per request. Upgrade path: a per-request cache.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Start OIDC | `GET /api/v1/auth/oidc/authorize`, OIDC on | 303 to the IdP authorize URL with `code_challenge`, `state`, `nonce`; flow cookie set | IdP down: 303 `/sign-in?error=idp_unavailable` |
| OIDC off | `authorize` or `callback` without `ARMOURY_OIDC_ISSUER` | 404 `not_found`; `GET /api/v1/instance` has `oidc_sign_in: false` | N/A |
| Callback OK | `code`, matching `state`, flow cookie; claim maps to a role | session row, `Set-Cookie armoury_session`, 303 `/` | N/A |
| No role | the claim value maps to no role, or the claim is absent | 303 `/sign-in?error=no_role`; no row, no session cookie | warn log with username and claim values |
| Bad callback | `state` mismatch, no flow cookie, IdP `error`, bad token or signature, nonce mismatch | 303 `/sign-in?error=oidc_failed`; no session | warn log without secrets |
| Bootstrap during outage | OIDC on, issuer unreachable, `POST /api/v1/sessions` | 201 as in Story 1.3; no IdP call | N/A |
| Below role | auditor or analyst session on an admin route | 403 `{error:{code:"forbidden",message}}` | N/A |
| Role setting | auditor on an analyst route with the setting `true` / `false` | allowed / 403 | N/A |
| CI token | `Authorization: Bearer x` on an unmarked route / a marked route | 403 `forbidden` / 401 until Story 11.1 (route test: allowed) | N/A |
| Auth config | any role, `GET /api/v1/auth/config` | 200 with bootstrap username, session lifetimes, sign-in limits, OIDC settings or `null`; secrets `"redacted"` | no session: 401 |

</frozen-after-approval>

## Code Map

- `api/openapi.yaml` -- add `x-armoury-role` to the 6 operations (all `auditor`). New public operations: `startOidcSignIn` `GET /api/v1/auth/oidc/authorize` and `finishOidcSignIn` `GET /api/v1/auth/oidc/callback` (query `code`, `state`, `error`, all optional). Each answers 303 with `Location` and `Set-Cookie` headers, or 404 `Error`. New secured operation: `getAuthConfig` `GET /api/v1/auth/config` (200 `AuthConfig`). Add `Instance.oidc_sign_in` (required boolean). Then run `mise run gen:api`.
- `mise-tasks/gen/api`, `mise-tasks/check/api` -- `gen:api` also writes `control-plane/src/auth/generated/operations.json` with `yq`: one entry per operation (`method`, `path`, `operation_id`, `role`, `public`, `role_setting`, `ci_token`). `check:api` compares this file too. `api.cluster.test.mjs` may list the generated paths.
- `mise-tasks/check/api.test.mjs` -- the spec test: every operation has a valid `x-armoury-role`, `x-armoury-role-setting` is a non-empty string and `x-armoury-ci-token` is `true` when present, `/api/v1/auth/config` has only `get`, and `PUBLIC` gains the 2 OIDC operations.
- New `control-plane/src/auth/rbac.rs` -- `Policies` from `include_str!("generated/operations.json")` (serde_json), validated at start. `Caller` (anonymous, user role, CI token), a pure `decide(policy, caller, settings)`, and two `route_layer` middlewares keyed by `MatchedPath` and method: `resolve_caller` (Bearer header, else session cookie through `Auth::session`) puts the `Caller` in the request extensions, and `authorize` reads it. The route test replaces `resolve_caller` with a layer that sets the caller directly, so it needs no database.
- New `control-plane/src/auth/oidc.rs` -- the config from `ARMOURY_OIDC_*`, the role mapping, the flow cookie, and authorize and callback over `openidconnect` (`CoreClient`, `CoreProviderMetadata::discover_async`). Reuse `session::create` and `SessionId` from `auth/session.rs`, and `same_digest` from `auth/mod.rs` for `state`.
- `control-plane/src/auth/mod.rs`, `auth/api.rs` -- `Config` gets `oidc: Option<oidc::Config>`. `Auth` gets the OIDC handlers and the `AuthConfig` view. Implement the new generated trait methods. `Claims::new` stays the only role parser.
- `control-plane/src/httpapi/mod.rs` -- `router()` takes the policies and settings, and applies the RBAC `route_layer` before the `/api` 404 routes. Add a `forbidden` envelope. Extend `SIGN_IN_PATH` to the authorize path. Clear the flow cookie on each callback answer (the pattern of `sign_out_clears_the_cookie`, with `append`). Its unit tests hold the route test with `#[cfg(test)]` routes: admin, analyst, analyst with a role setting, and analyst marked for CI tokens.
- `control-plane/src/instance/mod.rs` -- `oidc_sign_in` from the auth config.
- `control-plane/src/main.rs` -- wire the policies, the empty role settings (Story 9.5 adds the first) and the OIDC config.
- `Cargo.toml`, `control-plane/Cargo.toml`, `deny.toml` -- `openidconnect = { version = "=4.1.0", default-features = false }`, and `serde_json` as a normal dependency. Add `reqwest` features only if the adapter needs them. Add the advisory ignore.
- `control-plane/tests/blackbox/` -- new `idp.rs`: a fake IdP (axum on 127.0.0.1) with discovery, JWKS, authorize and token endpoints. It signs ID tokens with a key that the test generates, so no private key file is committed (gitleaks). `serve()` gets an optional OIDC environment.
- `charts/armoury/values.yaml` -- `global.auth.oidc`: `issuer: ""` (empty: off), `clientId`, `existingSecret` (key `client-secret`; empty: public client with PKCE only), `redirectUrl` (`https://<host>/api/v1/auth/oidc/callback`), `scopes: [openid, profile, email]`, `usernameClaim: preferred_username`, `roleClaim: groups`, `roles: {admin: [], analyst: [], auditor: []}`.
- `charts/armoury/templates/_helpers.tpl` `armoury.settings` -- `ARMOURY_OIDC_ISSUER`, `_CLIENT_ID`, `_REDIRECT_URL`, `_SCOPES` (space-separated), `_USERNAME_CLAIM`, `_ROLE_CLAIM` and `_ROLES` (`toJson`), only when the issuer is set. Use `required` for `clientId` and `redirectUrl`. `_storage.tpl` `armoury.secretEnv`: `ARMOURY_OIDC_CLIENT_SECRET` only when `owner=false` and `existingSecret` is set.
- `charts/armoury/README.md`, `charts/armoury/ci/` -- the values rows, the IdP redirect URI, and "with the egress policy on, add the issuer to `networkPolicy.extraEgress`". Add a new `ci/oidc-values.yaml` render case.
- `web/src/lib/auth/session.ts` -- `signInOptions(fetch)` from `GET /api/v1/instance`, and the messages for `no_role`, `idp_unavailable` and `oidc_failed`. `web/src/routes/sign-in/+page.svelte`: a "Sign in with SSO" link to the authorize path, shown only when `oidc_sign_in` is true, and the `?error=` message with `role="alert"`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `api/openapi.yaml`, `mise-tasks/gen/api`, `mise-tasks/check/api`, `mise-tasks/check/api.test.mjs` -- extensions, the 3 operations, `oidc_sign_in`, the `operations.json` generation and the spec test -- contract first
- [ ] T2 `control-plane/src/auth/rbac.rs`, `control-plane/src/httpapi/mod.rs` -- policies, `decide`, both layers, the 403 envelope; unit tests: `decide` table, policy validation, and the route test (every route × anonymous, auditor, analyst, admin, CI token; the role-setting route with both values) -- RBAC
- [ ] T3 `control-plane/src/auth/oidc.rs`, `auth/mod.rs`, `auth/api.rs`, `instance/mod.rs`, `main.rs`, Cargo manifests, `deny.toml` -- the OIDC config (unit tests: validation, `http` only for loopback, role mapping with string or array, highest wins, absent claim), the flow, auth config, and wiring -- OIDC
- [ ] T4 `control-plane/tests/` -- database tests with the fake IdP: a mapped user gets a session with the right role, `no_role` denial, bad `state` and bad nonce, unreachable IdP (bootstrap still signs in, `authorize` gives `idp_unavailable`), an auditor session on `getAuthConfig` gets 200 with secrets redacted, a Bearer request on `getMe` gets 403 -- `check:test-db`
- [ ] T5 `charts/armoury/` and `mise-tasks/check/chart.test.mjs` -- OIDC values, env and Secret on the plane only, the default render has no OIDC, README -- install path
- [ ] T6 `web/src/lib/auth/`, `web/src/routes/sign-in/` and Vitest -- the SSO link only when on, and the error messages -- UI
- [ ] T7 `web/e2e/sign-in.spec.ts` -- the default install offers only the bootstrap sign-in (no SSO link, `oidc_sign_in: false`), and the admin reads `GET /api/v1/auth/config` with `oidc: null` -- e2e

**Acceptance tests (ATDD, change `nyluxwun`; checklist `_bmad-output/test-artifacts/atdd-checklist-1-4-declarative-oidc-sign-in-and-role-based-access.md`):**
- `control-plane/tests/oidc.rs` (no database): start-up validation, OIDC off (404, `oidc_sign_in: false`), authorize redirect and flow cookie with no IdP contact at start, IdP unreachable / silent / redirecting, the address limit, `no_role`, 11 callback faults -- AC 1, 2, 3
- `control-plane/tests/oidc_sessions.rs` (`test-db`): mapped user gets the highest role, string claim and username fallback, public client, bootstrap admin during an IdP outage -- AC 1, 3
- `control-plane/tests/roles.rs` (`test-db`): route test (every route in `operations.json` x anonymous, auditor, analyst, admin, CI token); auth config for every role with secrets redacted and no write method -- AC 4, 5
- `mise-tasks/check/api.test.mjs`: six public operations, `x-armoury-role` spec test with a self-check, read-only auth config and OIDC operations, policy table equals the spec -- AC 4, 5
- `mise-tasks/check/chart.test.mjs` (4 tests) and `charts/armoury/ci/oidc-values.yaml`: no OIDC by default, OIDC env and the client Secret on the plane only, required values, README -- AC 1, 2
- `web/src/lib/auth/session.test.ts` (2 tests): `signInOptions`, `signInErrorMessage` -- AC 1, 2
- `web/e2e/sign-in.spec.ts` (3 tests): bootstrap-only default install, `no_role` message, admin reads the auth config with `oidc: null` -- AC 1, 2, 5
- Build writes with T2 and T3: the `#[cfg(test)]` route test (admin route, role setting, CI-token route), the `decide` table, policy validation and the OIDC config unit tests -- AC 4, 1

**Acceptance Criteria:**

**Given** OIDC issuer, client and role-claim mapping set in Helm values
**When** a user signs in via the OIDC code flow
**Then** they get a cookie session with the role mapped from their claims: admin, analyst or auditor (NFR6, ARCH16)
**And** a user whose claims map to no role is denied with a clear message, not given a default role.

**Given** OIDC values are absent
**When** the chart is installed
**Then** install succeeds and only bootstrap-admin sign-in is offered — OIDC never blocks the install path.

**Given** the IdP is unreachable
**When** the bootstrap admin signs in
**Then** sign-in still succeeds (IdP-outage recovery).

**Given** RBAC middleware
**When** an auditor or analyst calls an endpoint above their role
**Then** the API returns 403 with the error envelope, enforced server-side for every route
**And** every operation in `openapi.yaml` declares `x-armoury-role: admin | analyst | auditor`, which the middleware reads; a spec test fails on any operation without it (ARCH12)
**And** a route test calls every route with every role and expects 403 below the declared role and no 403 at or above it
**And** the middleware supports `x-armoury-role-setting: <setting>`: when the named setting is `true`, the route also accepts the next lower role; the route test calls such a route with both setting values (a test-only route proves it here; Story 9.5 adds the pack route)
**And** the middleware supports CI tokens (`Authorization: Bearer`): the route test adds a "CI token" caller that succeeds only on routes marked `x-armoury-ci-token: true` and gets 403 on every other route; this story proves it with a test-only marked route, and Story 11.1 adds the real CI routes, which the same test then covers.

**Given** any role
**When** `GET /api/v1/auth/config` is called
**Then** it returns the resolved auth configuration with secrets redacted; there is no API to change it (no UI wizard).

## Implementation Notes

## Spec Change Log

- 2026-12-04 -- Build planning (change `oulvvllm`, `docs(story-1.4)`). The epic 1 context is current (no planning artifact is newer). Continuity from Story 1.3 (`done`): the `auth` capability, `sessions`, the address limiter and the error envelopes are reused. Risk `high` (authentication and authorisation, story-lifecycle.md and `flow.json`).
- 2026-12-04 -- Probe: `openidconnect =4.1.0` without default features passes `cargo deny` bans, licences and sources. The only finding is `RUSTSEC-2023-0071` (`rsa` 0.9.10), hence the recorded ignore. It also pulls `chrono` transitively, and `deny.toml` does not flag it.
- 2026-12-04 -- Unattended: kept the full spec (about 4,000 tokens, above the 1,600 target). Reason: the ACs come from `epics.md`, and a split changes story scope, which needs Correct Course. Risk: a long spec for the implementation agent; the Code Map keeps it navigable.
- 2026-12-04 -- Unattended: no Open Questions. The OIDC crate, the `http` issuer rule, the role refresh at sign-in, the OIDC test level and the double session read are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop"). Status `ready-for-dev`. High risk: the next step is `bmad-testarch-atdd` with this spec path; Build resumes after it.
- 2026-12-04 -- Linear: tasks T1-T7 published under INF-26 (INF-142 to INF-148, Todo); INF-26 moved to In Progress. The local drift gate (`plan --check`) exits 3 for stories 1.1, 1.2, 2.12, 3.2 and 10.1 (managed-block refresh only, no identity step), so Reconcile is still pending for them.

- 2026-12-04 -- ATDD (change `nyluxwun`, `test(story-1.4)`): failing acceptance tests written; see the checklist. They fix these interfaces: `operations.json` is a JSON array of `{method (upper case), path (OpenAPI template), operation_id, role, public, role_setting (string or null), ci_token (bool)}`. `ARMOURY_OIDC_ISSUER`, `_CLIENT_ID`, `_CLIENT_SECRET`, `_REDIRECT_URL`, `_SCOPES`, `_USERNAME_CLAIM`, `_ROLE_CLAIM`, `_ROLES`; the binary defaults equal the Helm defaults; a refusal at start names the variable, also for an unknown role key in `_ROLES`. The chart default for `roles` renders `{"admin":[],"analyst":[],"auditor":[]}`; a missing `clientId` or `redirectUrl` fails the render with the value name; the Secret key is `client-secret`. Authorize redirects to the discovered endpoint with `response_type`, `client_id`, `redirect_uri`, `scope`, `state`, `nonce`, `code_challenge`, `code_challenge_method=S256` (`state`, `nonce` at least 22 characters). A callback answers `Location: /` or exactly `/sign-in?error=<code>` and always clears the flow cookie. `AuthConfig` has `bootstrap_admin.username`, `session` and `sign_in_limits` objects, and `oidc` (null, or `issuer`, `client_id`, `client_secret: "redacted"`). The OIDC operations take no query (authorize) or optional `code`, `error`, `state` (callback), and answer 303 with `Location` and `Set-Cookie`, or 404. Web: `signInOptions(fetch)` gives `{ oidc }`; `signInErrorMessage(code)` gives a message for the three codes and null for anything else; the link text is "Sign in with SSO".
- 2026-12-04 -- Unattended: kept real failing tests, without `#[ignore]` or `test.skip`. The advisor suggested them; the team override and the Story 1.3 precedent require tests that fail. All Rust tests compile; only the new tests fail.
- 2026-12-04 -- Unattended: the fake IdP signs with `aws-lc-rs` (RSA key made at run time) and encodes with `base64 =0.22.1`. Both were already in the control plane's dependency graph, so `Cargo.lock` gains no new package and cargo deny is unchanged. The RBAC route test uses session rows that the test stores, so it needs no IdP. `Store` moved from `sessions.rs` to `blackbox/database.rs` (its third use).

## Review Triage Log

## Design Notes

- The session cookie stays `SameSite=Strict`. The callback's 303 to `/` loads only the static SPA, and its same-site `GET /api/v1/me` sends the cookie. If a browser drops the cookie after the IdP redirect, answer the callback with a page that navigates to `/` instead.
- The route test builds the real router plus the `#[cfg(test)]` routes and policies. It asserts only the RBAC outcome: 403 below the role, and any other status at or above it. A handler that answers 401 because it found no cookie is correct here.
- In the unit tests, a lazy pool needs a short `acquire_timeout`, so that `getReadyz` fails fast.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0 (`api` included: the generated code and `operations.json` match the spec; `cargo deny` passes with the one ignore)
- `mise run check:test-db` -- expected: exit 0, the OIDC and RBAC database tests included
- `mise run check:test-tasks` -- expected: exit 0, the chart and spec tests included
- `mise run e2e` (against `mise run dev`) -- expected: the sign-in specs pass
