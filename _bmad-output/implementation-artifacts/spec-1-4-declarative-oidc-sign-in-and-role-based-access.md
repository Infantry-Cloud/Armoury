---
title: 'Story 1.4: Declarative OIDC sign-in and role-based access'
type: 'feature'
created: '2026-12-04'
status: 'done'
baseline_commit: '22299ae7865627a798a36a729ff318dd7cc3b77a'
route: 'dispatch'
risk: 'high'
code_review: 'passed'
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
- [x] T1 `api/openapi.yaml`, `mise-tasks/gen/api`, `mise-tasks/check/api`, `mise-tasks/check/api.test.mjs` -- extensions, the 3 operations, `oidc_sign_in`, the `operations.json` generation and the spec test -- contract first
- [x] T2 `control-plane/src/auth/rbac.rs`, `control-plane/src/httpapi/mod.rs` -- policies, `decide`, both layers, the 403 envelope; unit tests: `decide` table, policy validation, and the route test (every route × anonymous, auditor, analyst, admin, CI token; the role-setting route with both values) -- RBAC
- [x] T3 `control-plane/src/auth/oidc.rs`, `auth/mod.rs`, `auth/api.rs`, `instance/mod.rs`, `main.rs`, Cargo manifests, `deny.toml` -- the OIDC config (unit tests: validation, `http` only for loopback, role mapping with string or array, highest wins, absent claim), the flow, auth config, and wiring -- OIDC
- [x] T4 `control-plane/tests/` -- database tests with the fake IdP: a mapped user gets a session with the right role, `no_role` denial, bad `state` and bad nonce, unreachable IdP (bootstrap still signs in, `authorize` gives `idp_unavailable`), an auditor session on `getAuthConfig` gets 200 with secrets redacted, a Bearer request on `getMe` gets 403 -- `check:test-db`
- [x] T5 `charts/armoury/` and `mise-tasks/check/chart.test.mjs` -- OIDC values, env and Secret on the plane only, the default render has no OIDC, README -- install path
- [x] T6 `web/src/lib/auth/`, `web/src/routes/sign-in/` and Vitest -- the SSO link only when on, and the error messages -- UI
- [x] T7 `web/e2e/sign-in.spec.ts` -- the default install offers only the bootstrap sign-in (no SSO link, `oidc_sign_in: false`), and the admin reads `GET /api/v1/auth/config` with `oidc: null` -- e2e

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

### Review Findings

Code review (fresh session, 2026-12-04). Range: `a0320148d654..9350ad2c73a5` (plan `oulvvllm`, ATDD `nyluxwun`, Build `mpxvxtwx`); fixes in change `nuwwnrlw`. Layers: blind hunter (BH), edge-case hunter (ECH), verification gap (VG), acceptance auditor (AA); each hunter ran on three file groups.

- [x] [Review][Patch] An IdP outage log names no cause: `%error` prints only "Request failed", so a DNS, TLS or refused connection looks the same (BH, medium) [control-plane/src/auth/oidc/mod.rs:117]
- [x] [Review][Patch] No test fails if the RBAC layer gives a session the wrong role, or a Bearer request a user (VG, AA, BH, medium) [control-plane/src/auth/rbac.rs:219]
- [x] [Review][Patch] The "no ConfigMap holds a client secret" assertion cannot fail: the pattern never matches `ARMOURY_OIDC_CLIENT_SECRET` in JSON (BH, ECH, medium) [mise-tasks/check/chart.test.mjs:459]
- [x] [Review][Patch] No test renders the "Sign in with SSO" link, so a wrong `href` or a deleted block passes every gate (BH, VG, AA, medium) [web/src/routes/sign-in/+page.svelte:83]
- [x] [Review][Patch] A final line break in the client secret, client ID, issuer or redirect URL is used as it is, so every sign-in fails after a clean start (BH, ECH, low) [control-plane/src/auth/oidc/config.rs:111]
- [x] [Review][Patch] An empty claim value in `ARMOURY_OIDC_ROLES` gives its role, possibly admin, to a user with an empty role claim (ECH, low) [control-plane/src/auth/oidc/config.rs:99]
- [x] [Review][Patch] The authorize path uses the sign-in address budget also when OIDC is off and the answer is 404 (BH, ECH, low) [control-plane/src/httpapi/mod.rs:201]
- [x] [Review][Patch] The "access refused" log line does not name the user (BH, low) [control-plane/src/auth/rbac.rs:262]
- [x] [Review][Patch] A refused Bearer request gets the message "Your role does not allow this action." (BH, low) [control-plane/src/auth/rbac.rs:282]
- [x] [Review][Patch] The double session read has no `ponytail:` comment with its ceiling and upgrade path (AA, low) [control-plane/src/auth/rbac.rs:203]
- [x] [Review][Patch] No test sends an unresolved session cookie to a public operation (VG, low) [control-plane/src/httpapi/mod.rs:444]
- [x] [Review][Patch] A token-endpoint outage (`idp_unavailable`, Build patch 9) has no test (BH, VG, AA, low) [control-plane/src/auth/oidc/mod.rs:216]
- [x] [Review][Patch] A session-store failure after a verified callback has no test (VG, low) [control-plane/src/auth/mod.rs:308]
- [x] [Review][Patch] No callback fault signs an HS256 ID token with the client secret (algorithm confusion) (BH, low) [control-plane/tests/oidc.rs:374]
- [x] [Review][Patch] An empty username claim that falls back to `email` has no test (VG, low) [control-plane/src/auth/oidc/mod.rs:236]
- [x] [Review][Patch] No test shows that the IdP client ignores `HTTP_PROXY` (VG, low) [control-plane/src/auth/oidc/mod.rs:105]
- [x] [Review][Patch] `user_id` is not asserted for the bootstrap admin row or in the "signed in" log line (VG, low) [control-plane/tests/sessions.rs:140, control-plane/tests/oidc_sessions.rs:174]
- [x] [Review][Patch] The flow-cookie unit test does not compare the nonce (BH, low) [control-plane/src/auth/oidc/mod.rs:298]
- [x] [Review][Patch] The route test counts every `role_setting` as on, but the app enables only its own (BH, low) [control-plane/src/httpapi/route_test.rs:95]
- [x] [Review][Patch] The session test keeps its red-phase import and guards (BH, VG, low) [web/src/lib/auth/session.test.ts:5]
- [x] [Review][Patch] README gaps: token and JWKS hosts for the egress rule, RS256 and `client_secret_basic` only, the `groups` scope, a quoted numeric client ID, a mapping change at the next sign-in, no forwarded Bearer header (BH, ECH, low) [charts/armoury/README.md:76]
- [x] [Review][Patch] Stale or long comments: `armoury.secretEnv`, `settings.yaml`, `blackbox/database.rs`, the RBAC comment in `api/openapi.yaml`, two test file headers (BH, low) [charts/armoury/templates/_storage.tpl:66]
- [x] [Review][Patch] `callback_query` has three copies, and `tests/oidc.rs` and `blackbox/idp.rs` are at 494 and 496 lines (BH, low) [control-plane/tests/oidc.rs:64]
- [x] [Review][Defer] An IdP with a private CA cannot be used: the chart has no CA bundle value (BH) [charts/armoury/README.md:76] — deferred: a CA value is new public surface; the object store has the same limit
- [x] [Review][Defer] An OIDC session keeps its role after the mapping changes or OIDC is turned off, up to the maximum session lifetime (BH) [control-plane/src/auth/session.rs:99] — deferred: the frozen intent fixes the role at sign-in; same class as the Story 1.3 bootstrap-password deferral
- [x] [Review][Defer] A real session below a route's role is not shown to get 403 through the served router (VG, AA) [control-plane/tests/roles.rs:147] — deferred: every operation declares `auditor`; `roles.rs` is table-driven, so the first operation above `auditor` asserts it
- [x] [Review][Defer] The shared address budget can lock out the bootstrap admin during an IdP outage (AC 3), the callback has no limit, and a browser gets a raw JSON 429 (AA, BH, ECH) [control-plane/src/httpapi/mod.rs:199] — deferred: already in `deferred-work.md` from the Build review (rows 15 to 17); Daniel decides, because the frozen intent changes

**Rejected:**

- An explicit `head:` operation is not read, and `Allow` can list HEAD twice (BH, ECH) — low: the contract has no `head` operation, and a route without a policy stays refused.
- The yq step accepts `x-armoury-ci-token: "true"` and a null role (BH) — low: `api.test.mjs` refuses both in the same gate, and `serve` refuses a null role at start.
- `Policies::new` accepts a public CI-token operation, a role setting on an auditor operation and a lower-case method (BH) — low: no such entry exists, each one fails closed, and the fix adds guards.
- A registered method with no policy on a known path gets 405, not 403 with an error log (ECH, VG) — low: still refused; the router and the table come from one spec and `check:api` compares them (Build row 27).
- A public operation with a cookie reads the session, waits 3 s during a database outage and logs an error (ECH, VG) — low: recorded decision (double read, Build row 20); no probe or anonymous caller sends a cookie.
- 403 and 405 answers refresh the idle timeout (ECH) — low: the caller holds a live session in both cases.
- `httpapi/mod.rs` is 485 lines (BH) — resolved with the public-cookie test patch: its tests moved to `httpapi/tests.rs`.
- `MIGRATE_LIMIT` has five copies and `grants.rs` repeats `Store::create` (BH) — low: Story 1.2 test code outside this change.
- The issuer accepts userinfo, a query and a fragment (BH, ECH) — low: only a deliberate operator value; discovery then fails on every sign-in.
- `accept-string-booleans` is off (BH) — low: speculative; Armoury reads no boolean claim and the usual company IdPs send booleans.
- `payload_claims` decodes the verified token a second time (BH) — false: `IdToken::to_string` returns the signed input byte for byte (`openidconnect` 4.1.0, pinned), and the tampered-payload fault covers a difference.
- An IdP answer has no size limit (ECH) — low: the operator sets the issuer and the 10 s timeout bounds the read (Build row 23).
- A callback with `error=` is logged before the state check (ECH) — low: the flow cookie is not authenticated, so the order does not stop a forged line; the text is cut to 64 characters.
- Two SSO starts share one flow cookie (ECH) — low: rare, and a retry works (Build row 22).
- A callback with over-long or repeated parameters answers 400 JSON (ECH) — low: only a changed URL reaches it (Build row 21).
- The username from the IdP has no length or character check, and `sub` can be empty (ECH) — low: the IdP is trusted and OIDC requires `sub` (Build row 12).
- A confidential client that the IdP registers for `client_secret_post` only fails (BH, ECH) — low: `client_secret_basic` is the OIDC default; the README now states the limit.
- The chart does not check the role lists, the URL schemes, a numeric `existingSecret`, an empty mapping, `scopes: []` or the egress rule at render (BH, ECH) — low: the binary refuses a bad value at start and names the variable (Build row 24); the README now covers the numeric client ID.
- NOTES and the air-gap section do not mention OIDC (BH) — low: the issuer row holds the egress rule, and a test requires it.
- The `?error=` code stays in the URL (BH, ECH) — low: cosmetic; the text is fixed and the fix adds code.
- The sign-in loader hides a failed `GET /api/v1/instance` (BH) — low: deliberate, so that the bootstrap sign-in stays usable (Build row 26).
- The OIDC error codes are not an enum in the contract (BH) — low: a contract change for three fixed strings that both sides test.
- e2e details: a cookie pattern without the constant, no `try/finally` around sign-out, no guard for an OIDC-on target, no render case for `existingSecret` without an issuer (BH) — low: none changes a result on the default install that e2e targets.
- The missing-policy error log is not asserted (AA) — low: the status and the code are asserted; a log capture in the unit test adds a subscriber for one line.

### Closure (2026-12-04)

Closed under `_bmad/custom/story-lifecycle.md` step 5, in the unattended loop (change `onyrkumw`).

- Review: Build review layers (28 findings) and the fresh-session Code Review (`code_review: 'passed'`). No required finding is open; 7 items are in `deferred-work.md`.
- Local gate: `mise run check` exit 0 on the final patch `528e5d45` (2026-12-04, close stage).
- Push: `jj push --bookmark develop` moved `develop` forward from `1d20f5b8` to `528e5d45` (with the Story 1.3 closure record `a0320148`); the pre-push fast checks passed.
- CI: run 47274170252 on `develop` commit `528e5d45880d`: `fast`, `cluster`, `e2e` and `ci-gate` succeeded (2026-12-04T05:50Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47274170252
- CodeQL: run 47274170333 failed with 25 results (`rust/hard-coded-cryptographic-value`, `rust/cleartext-logging`, `rust/weak-sensitive-data-hashing`) in `auth` and its tests. Run 47256716795 (`1d20f5b8`, Story 1.3) also failed. CodeQL is outside `ci-gate`, so the story does not wait; the defect is in `deferred-work.md` and blocks the epic end.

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
- 2026-12-04 -- Build (change `mpxvxtwx`): T1-T7 implemented. Deviations inside the plan: the `#[cfg(test)]` route test lives in `httpapi/route_test.rs` and OIDC in `auth/oidc/{mod,config}.rs`, because lob R7 fails a file over 500 lines. axum route layers also wrap the 405 fallback, so `authorize` answers another method of a known route with 405 and `Allow` from the policy table (a route with no policy at all stays 403 and an error log). A CI token on a marked route passes `decide` and then gets 401 in `authorize` until Story 11.1. `AuthConfig` adds `bootstrap_admin.password: "redacted"`, the durations in seconds (`*_seconds`), and an `oidc.client_secret` that is absent for a public client. `startOidcSignIn` also lists its 429. The IdP client ignores `HTTP(S)_PROXY`, like the object store client. The migration Job gets no `ARMOURY_OIDC_*` variable. The SSO link uses `rel="external"` (a full navigation, accepted by the `no-navigation-without-resolve` lint).
- 2026-12-04 -- Build review (iteration 0): 28 findings, no loopback; 14 patched, 4 deferred, 10 rejected (see the Review Triage Log). The tool cannot re-engage the build worker, so Build applied the patches. A Bearer request is now `Caller::UnverifiedCiToken` (403 unmarked, 401 marked); a verified `CiToken` passes a marked route in the route test, as the matrix says. ATDD tests made stricter, none weaker: `tests/oidc.rs` (HEAD start, refusal warning per fault, callback outage) and `tests/roles.rs` (whole auth config, public client); the public-client DB test now uses custom claim names. A redirect URL must be `https` (`http` only on loopback), like the issuer.
- 2026-12-04 -- Unattended: findings 15-17 (address budget shared with SSO, unlimited callback, JSON 429 page) touch the frozen address-limit constraint, so they are deferred to `deferred-work.md` for Daniel instead of a loopback.
- 2026-12-04 -- Code review (fresh session, change `nuwwnrlw`, `fix(story-1.4)`): 23 patches applied, 4 deferred, 24 rejected, no decision needed; see Review Findings. Inside the plan: a Bearer refusal has its own 403 message; an OIDC start with OIDC off no longer uses the address budget; a final line break in an OIDC setting and an empty value in `ARMOURY_OIDC_ROLES` are refused at start; IdP outage warnings hold the cause chain; the "access refused" line names the user. Tests: `tests/oidc.rs` was split (`tests/oidc_callback.rs` holds the callback tests, listed in `.config/nextest.toml`), `httpapi/mod.rs` tests moved to `httpapi/tests.rs`, form coding moved to `blackbox/form.rs`. No test was removed or made weaker; 11 mutations of the patched code each fail a test.
- 2026-12-04 -- Unattended: the diff has 8,673 lines (4,679 without generated code, `Cargo.lock` and planning files), above the 3,000-line limit, so the review used file groups (first option): the three hunters ran on each of three groups (RBAC and contract, OIDC, chart and web), and the acceptance auditor on the whole diff. All groups ran in this session.
- 2026-12-04 -- Unattended: checkpoint of step 1 confirmed; "Apply every patch" taken for the 23 patch findings (first option); verdict `code_review: 'passed'`. The story stays `review` in `sprint-status.yaml` until closure.
- 2026-12-04 -- Linear: no write in this stage (INF-26 stays In Review; Done belongs to closure). The local drift gate still exits 3 for stories 1.1, 1.2, 2.12, 3.2 and 10.1 (block refresh, no identity step), so Reconcile stays pending for them.
- 2026-12-04 -- Closed (change `onyrkumw`): CI run 47274170252 green for `528e5d45`; sprint status and Linear INF-26 set to `done`. CodeQL run 47274170333 is red (25 results), recorded in `deferred-work.md` as a defect for the next change. See "Closure".

## Review Triage Log

Build review, iteration 0 (layers: blind hunter, edge-case hunter, verification gap, acceptance auditor; model `anthropic/claude-fable-5-2`).

| # | Finding | Verdict | Route | Evidence |
| --- | --- | --- | --- | --- |
| 1 | `HEAD` on `authorize` bypasses the address limit (3 layers) | medium | patch | axum serves HEAD with the GET handler; `track_peer_address` counted GET only. Now `GET \| HEAD`; `tests/oidc.rs` sends both. |
| 2 | The CI-token caller never succeeds on a marked route; the route test pins 401 | medium | patch | Matrix says "route test: allowed". New `Caller::UnverifiedCiToken` (401 on marked, 403 elsewhere); the route test injects a verified `CiToken` and gets 200. |
| 3 | The callback fault test cannot tell a refusal from a session-store failure | high (pre-verified) | patch | Mutations of the state and signature checks passed. Each fault now must log its own `oidc_failed` warning; the header comment is corrected. |
| 4 | No binary test of custom `_SCOPES`, `_USERNAME_CLAIM`, `_ROLE_CLAIM` | medium (pre-verified) | patch | Unit test of custom values in `config.rs`; the public-client DB test now uses `email`, `roles` and an extra scope. |
| 5 | Auth config values unasserted; public client untested | medium (pre-verified) | patch | `roles.rs` sets distinct values and compares the whole JSON; a public-client read asserts no `client_secret`. |
| 6 | The sign-in loader and its fallback are untested | medium (pre-verified) | patch | New `sign-in/page.test.ts`. The link render needs a component test, which the repo has not got (deferred in Story 1.3). |
| 7 | Callback during an IdP outage (`idp_unavailable`) untested | low (pre-verified) | patch | One case in `an_unreachable_idp_sends_the_browser_back_with_idp_unavailable`. |
| 8 | The migration Job's OIDC exclusion is unasserted with OIDC values | low (pre-verified) | patch | `chart.test.mjs` asserts no `ARMOURY_OIDC_*` in the Job of the OIDC render. |
| 9 | Token-endpoint transport failure gives `oidc_failed` and drops the cause | low | patch | Direct correction: `RequestTokenError::Request` gives `idp_unavailable` with the error logged; other failures log their cause (no code or token in them). |
| 10 | `ARMOURY_OIDC_REDIRECT_URL` accepts `http` on any host | low | patch | The `__Host-` flow cookie is never sent back over `http`. The issuer rule (https, or http on loopback) now applies; one unit case added. |
| 11 | Bearer classification reads only the first `Authorization` value and needs `bearer ` | low | patch | Direct correction of `has_bearer`: every value, scheme `bearer` with or without a token; unit test added. |
| 12 | The "signed in" log line has no `user_id`, so an IdP user named like the bootstrap admin looks the same | low | patch | `user_id` added. The username length check is rejected: the IdP is trusted and the spec sets the fallback order. |
| 13 | README issuer row lacks the public-CA and no-proxy limits; `addressAttempts` row lacks OIDC | low | patch | Rows updated like the object-store row. |
| 14 | `main.rs` deferral comment lacks a `TODO(Story 9.5):` anchor | low | patch | AGENTS.md anchor rule; comment fixed. |
| 15 | SSO starts share the address budget, so an outage can lock out the bootstrap admin | medium | intent_gap -> defer | The frozen constraint makes `authorize` count against the sign-in address limit. Unattended: deferred to `deferred-work.md` for Daniel. |
| 16 | The callback has no limit and its flow cookie is unauthenticated (outbound amplification) | medium | intent_gap -> defer | Confirmed by two layers. The fix (limit vs. MAC) is not settled by the spec and interacts with #15. Unattended: deferred. |
| 17 | Raw JSON 429 page for a browser SSO start | medium | intent_gap -> defer | Fix changes the `startOidcSignIn` contract; tied to #15. Unattended: deferred. |
| 18 | `operations.json` outside R20 and lob `GENERATED`; AGENTS.md layout | low | defer | `check:api` already catches drift; the fix edits agent-context and rule files. |
| 19 | No `403` response declared in `api/openapi.yaml` | low | reject | No caller handles a typed 403 yet; each later route story with a role below admin declares it. Fix is a contract change, not a direct correction. |
| 20 | `resolve_caller` reads and touches the session on public routes | low | reject | The double read is a recorded decision; on a DB outage a public route degrades to anonymous after the acquire timeout. Fix needs the policy in the caller layer. |
| 21 | Callback 400 (over-long or duplicate parameters) answers JSON, not 303 | low | reject | Only a tampered URL reaches it; the flow cookie is still cleared. Fix adds a branch. |
| 22 | Two SSO starts in two tabs: the first callback clears the shared flow cookie | low | reject | Rare; the latest start works after a retry. Fix needs per-flow cookie names. |
| 23 | IdP responses read without a size cap | low | reject | The issuer is set by the operator; the 10 s timeout bounds the read. |
| 24 | Empty role mapping, a string role value, `scopes: []` are not checked at render | low | reject | An empty mapping denies with a warning per sign-in, as the spec says; a bad `_ROLES` fails loudly at start naming the variable. |
| 25 | The route test passes a wrong `Unauthenticated` for an admitted user | false | reject | The `decide` table pins that a user is never `Unauthenticated`, and `authorize` maps only that decision to 401. |
| 26 | The sign-in loader hides a failed `/api/v1/instance` | low | reject | Deliberate: the bootstrap sign-in must stay usable; the same failure also stops OIDC. |
| 27 | Another method on a known route gets 405 without an error log | false | reject | The router has no handler for that method, so no matched route lacks a policy; `check:api` keeps the table and the router from one spec. |
| 28 | Spec `in-review` while `sprint-status.yaml` says `in-progress` | false | reject | Step 5 of Build syncs the sprint status. |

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
