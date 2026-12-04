---
title: 'Story 1.3: Sign in with the bootstrap admin'
type: 'feature'
created: '2026-12-04'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '1-3-sign-in-with-the-bootstrap-admin'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Every `/api/v1/*` route is open and nobody can sign in. Story 1.4 (OIDC, RBAC) and every later surface need a server-side session first.

**Approach:** Add an `auth` capability. A bootstrap admin comes from a chart-generated or existing Secret. Sessions are rows in a Postgres `sessions` table that hold only a SHA-256 hash of the cookie ID. The cookie security scheme in `openapi.yaml` makes the generated server enforce sessions. Sign-in rate limits are in process. The web app gets a minimal sign-in page and sign-out; the chart gets values and a NOTES retrieval command.

## Boundaries & Constraints

**Always:**
- Cookie `armoury_session`: 32 bytes from the OS RNG, hex-encoded; `HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=<max lifetime>`. `Secure` is on in every environment, dev and e2e included.
- Check the username and the password on every attempt, each as a constant-time compare of SHA-256 digests, with no early exit. Both wrong-credential cases return the same 401.
- Logs hold the username, source address and outcome. Never the password, cookie value, session ID or its hash.
- Rate-limit key: the TCP peer address (`ConnectInfo`). `X-Forwarded-For` and `Forwarded` are ignored.
- Public operations (`security: []`): `getHealthz`, `getReadyz`, `getInstance` (Story 1.2 decision) and `createSession`. Every other operation inherits the global session scheme, so a new operation is secured by default.
- A database error during the session lookup gives 401 (fail closed) and an error log.
- `armoury serve` exits at start with a message naming `ARMOURY_BOOTSTRAP_ADMIN_PASSWORD` when it is missing or empty.

**Never:**
- No token or session data in `localStorage`, `sessionStorage` or a JS-readable cookie.
- No edit of generated code and no generator template override.
- No OIDC, roles other than admin, RBAC middleware or `x-armoury-role` (1.4); no `user_preferences` (1.5); no shell or user menu (1.6); no message catalogue (1.7); no svelte-query yet.
- No Helm value that turns `Secure` off. No password hashing crate: the Secret holds the plaintext so that the admin can retrieve it.
- No new Secret read by the migration Job (pre-upgrade deadlock, `deferred-work.md`).

**Decisions (unattended, 2026-12-04):**
- Rate limits live in process memory. Ceiling: one replica, and a restart resets the counters. Upgrade path: a Postgres table.
- Behind a proxy or SNAT, all clients share one address bucket. Trusted-proxy support is deferred.
- Bootstrap username default `admin` (Helm value).

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Sign in | `POST /api/v1/sessions` with the right username and password | 201 `Session {username, role: admin}`, `Set-Cookie`, one new row; the username's failure count resets | N/A |
| Wrong credential | wrong username or wrong password | 401 `invalid_credentials`, one generic message; one failure counted for that username | warn log without the credential |
| Username blocked | 5 failures for one username in 15 min | every attempt for that username, even a correct one, gets 429 `too_many_attempts` for 15 min after the 5th failure | address is logged |
| Address limit | 21st attempt from one peer address in 15 min | 429 `too_many_attempts`; refused attempts do not count; a spoofed `X-Forwarded-For` changes nothing | address is logged |
| No valid session | no cookie, unknown ID, idle > 8 h or age > 24 h, on a secured route | 401 `{error:{code:"unauthenticated",message}}` | N/A |
| Valid session | cookie of a live row | request runs; `last_seen_at` moves to now | N/A |
| Sign out | `DELETE /api/v1/sessions/current` | 204, row deleted, `Set-Cookie` with `Max-Age=0`; the old cookie then gets 401 | N/A |
| Bad body | missing field, username > 256 or password > 1024 characters | 400 from the generated validation | N/A |

</frozen-after-approval>

## Code Map

- `api/openapi.yaml` -- add `securitySchemes.session` (apiKey, in cookie, `armoury_session`), global `security`, `security: []` on the 3 existing operations. New: `createSession` `POST /api/v1/sessions` (body `SignIn {username, password}`; 201 `Session` + `Set-Cookie` header; 400; 401 and 429 `Error`), `deleteCurrentSession` `DELETE /api/v1/sessions/current` (204 + `Set-Cookie`), `getMe` `GET /api/v1/me` (200 `User {username, role}`, role enum `admin|analyst|auditor`). Then `mise run gen:api`.
- Generated server (rust-axum v7.27.0): cookie apiKey emits `apis::CookieAuthentication::extract_claims_from_cookie(&CookieJar, key) -> Option<Claims>`, `type Claims` on tag traits and a `claims` parameter. Its 401 has an empty body (`server-operation.mustache` l.93), so `httpapi` maps an empty-body 401 to the envelope. One `Set-Cookie` per response (`insert`) is enough. Handlers cannot see `ConnectInfo`: the address limit is an axum middleware on `POST /api/v1/sessions`.
- New `control-plane/src/auth/` -- `mod.rs` (env config, `thiserror` enum, credential check), `session.rs` (create, lookup and touch, delete, cookie strings; time maths in SQL, as sqlx has no time feature), `rate_limit.rs` (limiter with an injected clock; prune old keys).
- `control-plane/src/httpapi/mod.rs` -- `Api` gets the auth state; implement `CookieAuthentication` and the new traits; add the address middleware and the 401 mapper. Existing tests add `MockConnectInfo` and the auth state.
- `control-plane/src/main.rs` -- wire auth config; `into_make_service_with_connect_info::<SocketAddr>()`.
- `Cargo.toml`, `control-plane/Cargo.toml` -- `sha2`, `getrandom` and `hex` at versions already in `Cargo.lock`, pinned exactly.
- New `control-plane/migrations/0002_sessions.sql` -- `public.sessions (id_hash bytea PK, user_id, username, role, created_at, last_seen_at, expires_at)`; `COMMENT` "operational, not evidence". `compiled_schema_version` follows by itself.
- `control-plane/src/postgres/migrate.rs` `grant()` -- add `SELECT, INSERT, UPDATE, DELETE ON public.sessions` for the app login; `tests/grants.rs` is the model test.
- `control-plane/tests/blackbox/mod.rs` `serve()` -- set the bootstrap env, or `serve` exits.
- `charts/armoury/values.yaml` -- `global.auth` (subcharts see only `global`): `bootstrapAdmin {username: admin, existingSecret: ""}`, `session {idleTimeout: 8h, maxLifetime: 24h}`, `signInLimits {usernameFailures: 5, usernameWindow: 15m, usernameBlock: 15m, addressAttempts: 20, addressWindow: 15m}`. Durations use `postgres::parse_timeout`.
- `charts/armoury/templates/_helpers.tpl` `armoury.settings` -- the non-secret `ARMOURY_BOOTSTRAP_ADMIN_USERNAME`, `ARMOURY_SESSION_*` and `ARMOURY_SIGN_IN_*` values.
- `charts/armoury/templates/_storage.tpl` `armoury.secretEnv` -- `ARMOURY_BOOTSTRAP_ADMIN_PASSWORD` only when `owner=false` (control plane, not the Job).
- New `charts/armoury/templates/bootstrap-admin-secret.yaml` -- `<rel>-bootstrap-admin`, key `password` via `armoury.keepOrGenerate`, `helm.sh/resource-policy: keep`; not rendered when `existingSecret` is set.
- `charts/armoury/templates/NOTES.txt`, `charts/armoury/README.md` -- a `kubectl get secret … -o jsonpath='{.data.password}' | base64 -d` command for the actual Secret name; values rows.
- `mise-tasks/check/chart.test.mjs`, `chart-external.test.mjs` -- VAL-6 `bundledSecrets` is unaffected (this Secret is read by the plane only); the "every Secret is kept" test covers the new one.
- New `web/src/lib/auth/session.ts` -- `openapi-fetch` client over `schema.d.ts`: `signIn`, `signOut`, `currentUser`. Keep logic in `.ts`, because CodeQL does not scan `.svelte`.
- `web/src/routes/+layout.ts` -- load `currentUser`; on 401, redirect to `/sign-in`, except on `/sign-in`. New `web/src/routes/sign-in/+page.svelte` (labelled fields, `autocomplete`, error with `role="alert"`). `web/src/routes/+page.svelte` -- signed-in username, role and a Sign out button. Keep the title and visible "Armoury" (`smoke.spec.ts`).
- `web/playwright.config.ts`, `okteto.yaml` `test.e2e` -- in-cluster runs use plain http to a service name. Chromium then rejects a `Secure` cookie, so add `--unsafely-treat-insecure-origin-as-secure=<baseURL origin>` when the host is not localhost. Fallback: `kubectl port-forward` to localhost in the test container. Add new spec files to the explicit list.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `api/openapi.yaml` + `mise run gen:api` -- security scheme and the 3 operations -- contract first
- [ ] T2 `control-plane/migrations/0002_sessions.sql`, `control-plane/src/postgres/migrate.rs` -- table and app grants -- session store
- [ ] T3 `control-plane/src/auth/` -- config, credential check, sessions, limiter, with unit tests (limiter windows, block, reset, refused not counted; cookie attributes; constant-time check) -- the capability
- [ ] T4 `control-plane/src/httpapi/mod.rs`, `control-plane/src/main.rs`, `Cargo.toml` -- handlers, middleware, 401 mapper, `ConnectInfo`, with router tests (public versus secured, envelope, `X-Forwarded-For` ignored) -- wiring
- [ ] T5 `control-plane/tests/` -- database tests: sign-in creates a hashed row, idle and maximum expiry give 401, sign-out deletes, the session survives a `serve` restart, app-login grants -- `check:test-db`
- [ ] T6 `charts/armoury/` + chart tests -- values, Secret, env on the plane only, `existingSecret`, NOTES without a secret value, README -- install path
- [ ] T7 `web/src/lib/auth/`, `web/src/routes/` + vitest -- sign-in page, guard, sign-out -- UI
- [ ] T8 `web/e2e/`, `web/playwright.config.ts`, `okteto.yaml` -- sign-in, cookie flags, no web storage, generic failure, sign-out, 401 envelope; session survives a Pod restart in `durability.spec.ts`. Read the credential through `kubectl`. Sign in at most a few times per run (address limit 20 per 15 min) and test lockout only with an unknown username -- e2e

**Acceptance tests (ATDD, change `vpnlvnwl`; red until Build):**
- AC1 sign-in, cookie, admin, no web storage -- `control-plane/tests/sessions.rs` `sign_in_issues_a_secure_cookie_and_stores_only_its_hash`; `web/e2e/sign-in.spec.ts` `the bootstrap admin signs in and signs out`; `web/src/routes/layout.test.ts` (guard: user, redirect to `/sign-in`, no redirect on `/sign-in`)
- AC1 password from the Secret -- `control-plane/tests/sign_in.rs` `serve_refuses_to_start_without_the_bootstrap_admin_password`; `mise-tasks/check/chart.test.mjs` `bootstrap admin password is a generated, kept Secret…`, `an existing bootstrap admin Secret replaces the generated one`
- AC2 generic failure, log without credential -- `sign_in.rs` `wrong_credentials_get_one_generic_401_and_a_log_without_the_credential`; `sign-in.spec.ts` `a wrong credential gets one generic message`
- AC2 rate limits -- `sign_in.rs` `five_failures_block_the_username_even_with_the_right_password`, `the_address_limit_counts_the_peer_address_and_ignores_forwarded_headers`, `the_sign_in_limits_follow_their_settings`; `sessions.rs` `a_successful_sign_in_resets_the_username_failures`; `chart.test.mjs` `bootstrap admin, session and sign-in settings follow their Helm values`. Window expiry and "refused attempts do not count" stay with the T3 limiter unit tests (injected clock).
- AC3 401 envelope -- `sign_in.rs` `secured_operations_without_a_session_get_401_and_public_ones_stay_open`, `a_session_lookup_without_the_database_fails_closed_with_an_error_log`; `mise-tasks/check/api.test.mjs` (only the 4 public operations override `security`); `sign-in.spec.ts` `the API answers 401…`
- AC4 sign-out -- `sessions.rs` `sign_out_deletes_the_row_and_clears_the_cookie`; `sign-in.spec.ts` (sign-out half)
- AC5 session store -- `sessions.rs` (hash-only row, `idle_and_old_sessions_get_401_at_the_default_limits`, `the_session_limits_follow_their_settings`, `a_session_survives_a_control_plane_restart`); `control-plane/tests/grants.rs` `migrate_grants_the_application_login_the_sessions_table`; `web/e2e/durability.spec.ts` (session survives the Pod deletion)
- AC6 NOTES -- `chart.test.mjs` `NOTES and README tell how to read the bootstrap credential without printing it`
- Bad body -- `sign_in.rs` `malformed_sign_in_bodies_are_rejected_before_the_credential_check`
- Support: `control-plane/tests/blackbox/{mod,auth,database}.rs` (bootstrap env, `serve_to_exit`, headers and bodies), `web/e2e/cluster.ts` (`servingControlPlane`, `bootstrapAdmin`), `.config/nextest.toml` (`sign_in` runs with the unit tests), `okteto.yaml` (`sign-in.spec.ts` in the e2e list). T8 still owns the Chromium flag in `playwright.config.ts`.

**Acceptance Criteria:**

**Given** a bootstrap admin credential supplied through Helm values / a referenced k8s Secret
**When** the user signs in with it on the sign-in page
**Then** an httpOnly, Secure, SameSite session cookie is issued and the user lands in the app as admin (NFR6, ARCH16)
**And** no token is stored in JavaScript-accessible storage.

**Given** wrong credentials
**When** the user signs in
**Then** sign-in fails with a generic message, the attempt is logged without the credential, and repeated failures are rate-limited: after 5 failed sign-ins for one username in 15 min, sign-in for that username is blocked for 15 min, and each source IP address can try 20 times in 15 min (Helm values, PROC2).

**Given** no session
**When** any `/api/v1/*` endpoint other than sign-in/health is called
**Then** it returns 401 with the uniform `{error:{code,message,details}}` envelope (ARCH13).

**Given** a signed-in user
**When** they sign out
**Then** the session is invalidated server-side and the cookie cleared.

**Given** the session store
**When** a session is created
**Then** it is a row in the PostgreSQL `sessions` table that stores only a hash of the random session ID held in the cookie; sessions survive a control-plane restart; sign-out deletes the row (ARCH16)
**And** the idle timeout and maximum lifetime come from Helm values (defaults 8 h idle, 24 h maximum, PROC2), and an expired session returns 401

**Given** the install output / chart NOTES
**When** the install completes
**Then** it tells the user how to retrieve the bootstrap credential, without printing a secret into logs.

## Implementation Notes

## Spec Change Log

- 2026-12-04 -- Build planning (change `olxxmnml`, `docs(story-1.3)`). The epic 1 context was recompiled because the 2026-12-03 proposals were newer. Risk `high` (authentication, story-lifecycle.md and `flow.json`).
- 2026-12-04 -- Unattended: kept the full spec (about 3,100 tokens, above the 1,600 target). Reason: the ACs come from `epics.md`, and a split changes story scope, which needs Correct Course. Risk: a long spec for the implementation agent; the Code Map keeps it navigable.
- 2026-12-04 -- Unattended: no Open Questions. The rate-limit store, the source-address key and the default username are recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop"). Status `ready-for-dev`. High risk: the next step is `bmad-testarch-atdd` with this spec path; Build resumes after it.
- 2026-12-04 -- ATDD (change `vpnlvnwl`, `test(story-1.3)`): failing acceptance tests listed under Tasks. Contract details that the tests fix:
  - Env names: `ARMOURY_BOOTSTRAP_ADMIN_{USERNAME,PASSWORD}`, `ARMOURY_SESSION_{IDLE_TIMEOUT,MAX_LIFETIME}` and `ARMOURY_SIGN_IN_{USERNAME_FAILURES,USERNAME_WINDOW,USERNAME_BLOCK,ADDRESS_ATTEMPTS,ADDRESS_WINDOW}`.
  - `id_hash = sha256(<32 raw bytes>)`, which is the hex cookie decoded. `expires_at` = creation plus the maximum lifetime. The idle check uses `last_seen_at`.
  - Error codes are `unauthenticated`, `invalid_credentials` and `too_many_attempts`. The web module `$lib/auth/session` exports `currentUser(fetch)`, which returns `User | null`. The layout `load` returns `{ user }`.
- 2026-12-04 -- Unattended: a missing body field expects 422, not the 400 in the matrix. Reason: the generated rust-axum `Json` extractor (v7.27.0 template, checked) answers 422, and generated code must not change. An over-length field expects 400.
- 2026-12-04 -- Unattended: the tests are real failing tests, not the stock `test.skip()` scaffolds. Reason: the team ATDD override requires that every test can fail and shows a failing result.

## Review Triage Log

## Verification

**Commands:**
- `mise run check` -- expected: exit 0
- `mise run check:test-db` -- expected: exit 0, the new database tests included
- `mise run check:test-tasks` -- expected: exit 0, the chart tests included
- `mise run e2e` (against `mise run dev`) -- expected: the sign-in specs pass
