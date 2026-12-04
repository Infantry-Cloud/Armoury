---
title: 'Story 1.3: Sign in with the bootstrap admin'
type: 'feature'
created: '2026-12-04'
status: 'done'
route: 'dispatch'
risk: 'high'
code_review: 'passed'
review_loop_iteration: 0
baseline_commit: 'ccd238da46de78148ed6953f27cc972074481f9e'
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
- [x] T1 `api/openapi.yaml` + `mise run gen:api` -- security scheme and the 3 operations -- contract first
- [x] T2 `control-plane/migrations/0002_sessions.sql`, `control-plane/src/postgres/migrate.rs` -- table and app grants -- session store
- [x] T3 `control-plane/src/auth/` -- config, credential check, sessions, limiter, with unit tests (limiter windows, block, reset, refused not counted; cookie attributes; constant-time check) -- the capability
- [x] T4 `control-plane/src/httpapi/mod.rs`, `control-plane/src/main.rs`, `Cargo.toml` -- handlers, middleware, 401 mapper, `ConnectInfo`, with router tests (public versus secured, envelope, `X-Forwarded-For` ignored) -- wiring
- [x] T5 `control-plane/tests/` -- database tests: sign-in creates a hashed row, idle and maximum expiry give 401, sign-out deletes, the session survives a `serve` restart, app-login grants -- `check:test-db`
- [x] T6 `charts/armoury/` + chart tests -- values, Secret, env on the plane only, `existingSecret`, NOTES without a secret value, README -- install path
- [x] T7 `web/src/lib/auth/`, `web/src/routes/` + vitest -- sign-in page, guard, sign-out -- UI
- [x] T8 `web/e2e/`, `web/playwright.config.ts`, `okteto.yaml` -- sign-in, cookie flags, no web storage, generic failure, sign-out, 401 envelope; session survives a Pod restart in `durability.spec.ts`. Read the credential through `kubectl`. Sign in at most a few times per run (address limit 20 per 15 min) and test lockout only with an unknown username -- e2e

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
- 2026-12-04 -- Build: the generated `Auth` and `CookieAuthentication` traits are implemented in `auth/api.rs`, as `health` and `instance` implement theirs; `httpapi` holds the address middleware, the 401 mapper and a 500 envelope for handler errors. The address middleware puts the peer address in a `sign_in` span, so the handler's logs carry it.
- 2026-12-04 -- Build: `sign_in.rs` `PEER` now matches the log field `"address":"127.0.0.1"`. Reason: the start-up line holds `127.0.0.1` too, so the old check could not fail.
- 2026-12-04 -- Build: `e2e/cluster.ts` `bootstrapAdmin()` resolves only its two variables and `sign-in.spec.ts` allows 90 s per test. Reason: each kubectl call takes about 5 s against the remote dev cluster, and resolving every variable took 32 s, over the 30 s default.
- 2026-12-04 -- Build: the Chromium headless shell ignores `--unsafely-treat-insecure-origin-as-secure`, so non-localhost runs use `channel: 'chromium'` (new headless). Checked: the pinned Playwright image has `chromium-1255`, and a Secure cookie sticks on a mapped `http://armoury.test:8080` only with the flag and the full build.
- 2026-12-04 -- Build: the generated `SignIn` validation rejects a value that holds an HTML tag (`check_xss_string`, for example `<b>`) with 400. The generated password is alphanumeric; the README warns `existingSecret` users. Generated code is not changed.
- 2026-12-04 -- Build review: a missing body field now answers 400 `invalid_request`, as in the frozen matrix. The 422 entry above is superseded: `httpapi` maps the generated plain-text 400/422 to the envelope, because the text echoed the password. `sign_in.rs` expects 400 (test corrected to the matrix).
- 2026-12-04 -- Build review: `validator =0.20.0` (already in `Cargo.lock`) moved to the workspace pins, so `auth` applies the generated `SignIn` rules to the configured credential at start.
- 2026-12-04 -- Unattended: review findings 6 (rotation) and 8 (IPv6 key) go to `deferred-work.md` with their recommended fixes, because each changes the captured intent.
- 2026-12-04 -- Code Review (fresh session, change `wvxuoslu`, `fix(story-1.3)`): 4 layers on the full story range, 18 patches applied, 2 deferred, 11 rejected; see "Code Review". Verdict `code_review: 'passed'`.
- 2026-12-04 -- Unattended: the review ran on one diff of 3,491 lines, not in chunks. Reason: a chunked review needs follow-up runs, and the loop has none.
- 2026-12-04 -- Unattended: "Apply every patch" (the first option). The sign-out finding had two possible fixes; the recommended one is applied: only a 401 answer to `DELETE /api/v1/sessions/current` clears the cookie, so a short database failure does not end every browser session.
- 2026-12-04 -- Code Review: the sign-in 400 has the `Error` body in `api/openapi.yaml` (`mise run gen:api`). `httpapi` gives 404, 405, 413 and 415 the envelope (codes `not_found`, `method_not_allowed`, `payload_too_large`, `unsupported_media_type`), sends `Cache-Control: no-store` on every API answer, and puts the peer address in the span of every API request. The web `signIn` asks for the current user after a 201 and reports a dropped cookie.
- 2026-12-04 -- Code Review: `sign_in.rs` `the_sign_in_limits_follow_their_settings` uses a 2 s window and a 4 s block (tests corrected: the old 1 s values were equal and timing-sensitive). `serve_refuses_to_start_with_unusable_settings` requires the variable name or the credential message. `sessions.rs` reads the log of a sign-in and a sign-out and keeps a second session through a sign-out.
- 2026-12-04 -- Closed (change `xozvywou`): CI run 47256716740 green for `1d20f5b8`; sprint status and Linear INF-25 set to `done`. See "Closure".

## Review Triage Log

Review range: `6d9313bf..@` (ATDD and implementation), without generated code, `Cargo.lock` and `_bmad-output/`. Layers: Blind Hunter (BH), Edge Case Hunter (ECH), Verification Gap (VG), Acceptance Auditor (AA), all on `anthropic/claude-fable-5-2`. The step-03 worker could not be continued, so Build applied the patches.

| # | Finding (layers) | Verdict | Route | Evidence and outcome |
|---|---|---|---|---|
| 1 | Sign-in 400/422 bodies are plain text, echo the password, and a missing field gives 422, not the matrix's 400 (BH, ECH, AA, VG) | medium | patch | Generated `create_session` returns `validation.unwrap_err().to_string()`; AA saw the password in the body. `httpapi::error_envelopes` now gives a non-JSON 400/422 the 400 `invalid_request` envelope; `sign_in.rs` asserts 400, the code and no echo. |
| 2 | `signIn` shows "The server did not answer" for a text error body (BH, ECH, AA) | medium | patch | openapi-fetch gives a text body as a string, so `error.error.message` threw. Fixed with a `typeof` guard. |
| 3 | The web session client has no unit test (VG, AA) | medium | patch | Added `web/src/lib/auth/session.test.ts`: 201, 401, 429, text 400, empty 500, network error, `currentUser` and `signOut` statuses. |
| 4 | `serve` starts with a credential that can never sign in (HTML tag, too long, final line break) (BH, ECH) | medium | patch | `from_env` did not apply the `SignIn` rules. `auth::check_usable` refuses them at start, with a unit test and a black-box case. |
| 5 | A large numeric sign-in limit renders as `1e+06` and stops `serve` (BH) | low | patch | Reproduced with `helm template --set-json`. `_helpers.tpl` now uses `int64`; `chart.test.mjs` covers it. |
| 6 | A new bootstrap password does not end existing sessions (BH) | medium | defer | Real; rotation is outside the captured intent. Unattended: deferred with the recommended fix. |
| 7 | The username limit uses separate lock scopes, so parallel attempts can pass the block (BH, ECH, AA) | medium | patch | `Auth::sign_in` locked three times. One guard now covers check, compare and record (no `await` inside). |
| 8 | IPv6 clients get one bucket per address; the maps have no hard cap (BH, ECH) | medium | defer | Real. The frozen intent keys on "the TCP peer address"; a /64 key needs Daniel. Unattended: deferred with the recommended fix. |
| 9 | On a plain-http non-localhost origin, sign-in bounces back with no message (BH, ECH) | medium | patch | The browser drops the Secure cookie (the e2e run needed a flag). The sign-in page now shows an alert when `!window.isSecureContext`. |
| 10 | Anyone can block the known `admin` username, and this is not documented (BH) | low | patch | The AC requires the block. README now says so and recommends another username. |
| 11 | Every authenticated request updates the row (BH) | low | reject | The frozen matrix requires `last_seen_at` to move to now on each valid request. |
| 12 | `parse_timeout` reads a bare number as seconds (BH) | low | reject | Shared Story 1.2 parser; the values document a unit and a wrong unit still fails the start. |
| 13 | The env wiring of windows, block and username is tested only at default values, with no start-up refusal tests (VG, BH) | medium | patch | Swapped names would pass. `the_sign_in_limits_follow_their_settings` now uses 1 s windows and a custom username; `serve_refuses_to_start_with_unusable_settings` added. |
| 14 | The binary's fallback defaults are never exercised (BH, AA) | low | patch | `serve_command` always set `AUTH_DEFAULTS`. Removed, so the default-limit tests use the binary's own defaults. |
| 15 | `httpapi` unit tests leak temp web roots (BH, ECH) | low | patch | 155 `armoury-httpapi-*` directories seen. A `WebRoot` guard removes each one. |
| 16 | `leave()` has no error handling (BH, ECH) | medium | patch | A failed sign-out was an unhandled rejection. It now shows an alert. |
| 17 | A non-401 `currentUser` failure shows the bare SvelteKit error page (BH) | low | reject | Default framework page; the shell and error pages are Story 1.6. |
| 18 | A repeated identical failure is not announced again (BH) | low | patch | `error` is now cleared at submit. |
| 19 | A signed-in user who opens `/sign-in` sees the form (BH, ECH) | low | patch | The layout now redirects to `/`; `layout.test.ts` covers it. |
| 20 | A deep link is lost after sign-in (BH) | low | reject | Needs a return-path parameter and an open-redirect guard; rare in this placeholder app. |
| 21 | Repeated `mise run e2e` runs hit the address limit (BH) | low | reject | About 6 runs per 15 min; the plan limited e2e sign-ins for this reason. |
| 22 | `AGENTS.md` layout lacks the auth capability (BH) | low | defer | Agent-context file. |
| 23 | Comments longer than two lines (BH) | low | patch | Shortened in `sessions.rs`, `sign_in.rs` and `playwright.config.ts`. |
| 24 | `const HOUR: i32 = 60` counts minutes (BH) | low | patch | Renamed `HOUR_IN_MINUTES`. |
| 25 | `Session` and `User` are identical schemas (BH) | false | reject | No harm named; they are separate operations' results (Story 1.4 may extend `User`). |
| 26 | No upper bound on durations (ECH) | low | reject | Needs an absurd operator value; adding a bound is new validation. |
| 27 | `getInstance` is public although AC3 lists only sign-in and health (ECH) | false | reject | The frozen Always list makes `getInstance` public (Story 1.2 decision). |
| 28 | Expired-session cleanup at sign-in is never observed (VG) | medium | patch | `idle_and_old_sessions_get_401_at_the_default_limits` now signs in again and asserts the expired rows are gone and the live one stays. |
| 29 | The 500 `internal` envelope has no test (VG) | medium | patch | Added `a_failing_session_store_gets_the_500_envelope_and_no_cookie`. |
| 30 | No test that `helm upgrade` keeps the bootstrap password (VG) | medium | defer | Filed as defer by VG; the helper predates this story. |
| 31 | "Address is logged" assertions cannot fail for the refusals they name (AA) | low | patch | Both rate-limit tests now assert one log line with the refusal and the address. |

## Code Review (fresh session, 2026-12-04)

Review range: `d08f7260..d51adc91` (planning `olxxmnml`, ATDD `vpnlvnwl`, implementation `kzrnxolz`); review fixes are in change `wvxuoslu`. The layers read the range without generated code, `Cargo.lock`, `_bmad-output/` and the Linear state file (3,491 lines). Layers: Blind Hunter (BH), Edge Case Hunter (ECH), Verification Gap (VG), Acceptance Auditor (AA). No layer failed. AA found no violated acceptance criterion or matrix row.

### Review Findings

- [x] [Review][Patch] Sign-out during a session-store error answers 401, the client counts it as success, and the cookie stays valid after the database returns (ECH, medium) [control-plane/src/httpapi/mod.rs:114]
- [x] [Review][Patch] The sign-in page shows "Enter a username and a password." for a server failure (empty 500, proxy 502) (BH, ECH, VG, AA, medium) [web/src/lib/auth/session.ts:34]
- [x] [Review][Patch] A browser that drops the session cookie returns the user to the sign-in page with no message (BH, medium; the Safari-on-localhost case is not verified) [web/src/lib/auth/session.ts:32]
- [x] [Review][Patch] The start-up refusal test accepts "bootstrap admin", which every `from_env` error holds, so "the message names the setting" cannot fail (BH, VG, medium) [control-plane/tests/sign_in.rs:68]
- [x] [Review][Patch] No test uses different values for the username window and the username block, so swapped settings pass (VG, AA, medium) [control-plane/src/auth/rate_limit.rs:131, control-plane/tests/sign_in.rs:275]
- [x] [Review][Patch] The settings test needs consecutive requests inside 1 s windows, so a slow runner turns a 429 into a 401 (BH, ECH, medium) [control-plane/tests/sign_in.rs:270]
- [x] [Review][Patch] No test shows that sign-out ends only the caller's session (BH, medium) [control-plane/tests/sessions.rs:266]
- [x] [Review][Patch] No test reads the log of a successful sign-in or sign-out, so a logged cookie value or ID hash passes (AA, medium) [control-plane/tests/sessions.rs:92]
- [x] [Review][Patch] The NOTES test accepts any template expression as the Secret name (VG, medium) [mise-tasks/check/chart.test.mjs:354]
- [x] [Review][Patch] API answers 404, 405, 413 and 415 have no error envelope (BH, ECH, low) [control-plane/src/httpapi/mod.rs:75]
- [x] [Review][Patch] The contract gives the sign-in 400 no body, but the server sends the `invalid_request` envelope (BH, AA, low) [api/openapi.yaml:86]
- [x] [Review][Patch] The tab title stays "Sign in · Armoury" after sign-in (BH, low) [web/src/routes/+page.svelte:1]
- [x] [Review][Patch] The sign-out log and the session-lookup error log have no source address (BH, AA, low) [control-plane/src/httpapi/mod.rs:141]
- [x] [Review][Patch] The 429 message says "Wait a few minutes", but the default block is 15 minutes and a Helm value (BH, low) [control-plane/src/auth/mod.rs:32]
- [x] [Review][Patch] API answers have no `Cache-Control: no-store` (BH, low) [control-plane/src/httpapi/mod.rs:89]
- [x] [Review][Patch] The role names are written by hand next to the generated `Role` conversions (BH, low) [control-plane/src/auth/api.rs:28]
- [x] [Review][Patch] `mise run e2e` says its specs only read, but the sign-in spec creates sessions and one failed attempt (BH, low) [mise-tasks/e2e:2]
- [x] [Review][Patch] Two header comments are three lines long (AA, low) [web/e2e/sign-in.spec.ts:1, mise-tasks/check/chart.test.mjs:1]
- [x] [Review][Defer] The insecure-origin warning and the sign-out failure alert have no test (VG) [web/src/routes/sign-in/+page.svelte:36, web/src/routes/+page.svelte:11] — deferred: both are placeholder-page branches that Story 1.6 replaces
- [x] [Review][Defer] The chart test cannot read the rendered NOTES (VG) [mise-tasks/check/chart.test.mjs:412] — deferred: Helm 4.3.1 `template` has no NOTES output, and `helm install --dry-run=client` is outside the helm commands that `AGENTS.md` allows

**Rejected:**

- IPv6 clients get one address bucket per address (ECH) — low: already deferred by the Build review (row 8).
- A new bootstrap password does not end existing sessions (ECH) — already deferred by the Build review (row 6).
- Durations have no upper bound (ECH) — low: only an absurd operator value triggers it (Build row 26).
- A 5xx from `GET /api/v1/me` shows the bare SvelteKit error page (ECH) — low: the error pages are Story 1.6 (Build row 17).
- Seven `mise run e2e` runs in 15 minutes reach the address limit (ECH) — low: CI uses a new namespace for each run (Build row 21).
- An empty `bootstrapAdmin.username` renders `""` and the binary uses `admin` (BH, ECH) — low: an operator must set the empty value on purpose, and the fix adds a guard.
- No operation declares a 500 response (BH) — low: every operation can answer 500, and a declared one adds generated variants with no caller.
- The 429 answers have no `Retry-After` header (BH) — low: a new contract surface; the message correction covers the wrong wait time.
- A request with an unknown session cookie leaves no log line (BH) — low: each expired session would add a line; the fix is new behaviour.
- `environment(container, only)` shadows the `only()` helper, and an `https` base URL also gets the insecure-origin flag (BH) — false: neither has a bad outcome; the compiler stops a wrong call and the flag does nothing for an `https` origin.
- A blocked username returns before the credential compare (AA) — false: the 429 already reveals the block, so the timing reveals nothing more.

**Checks after the last patch (2026-12-04, change `wvxuoslu`):** `mise run check` exit 0 (nextest 39/39, Vitest 14/14, `api`: generated code matches). `mise run check:test-db` 17/17. `mise run check:test-tasks` 33/33. `mise run e2e` against `mise run dev` 6/6, after the new web build was copied into the dev Pod (the dev image holds the web build). No CI run exists yet: the close stage pushes `develop`.

### Closure (2026-12-04)

Closed under `_bmad/custom/story-lifecycle.md` step 5, in the unattended loop (change `xozvywou`).

- Review: Build review layers (31 findings) and the fresh-session Code Review (`code_review: 'passed'`). No required finding is open; 7 items are in `deferred-work.md`.
- Local gate: `mise run check` exit 0 on the final patch `1d20f5b8` (2026-12-04, close stage).
- Push: `jj push --bookmark develop` moved `develop` forward from `85f45c47` to `1d20f5b8`; the pre-push fast checks passed.
- CI: run 47256716740 on `develop` commit `1d20f5b803bf`: `fast`, `cluster`, `e2e` and `ci-gate` succeeded (2026-12-04T03:17Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47256716740
- CodeQL: run 47256716795 was in progress at closure; a story does not wait for it.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0
- `mise run check:test-db` -- expected: exit 0, the new database tests included
- `mise run check:test-tasks` -- expected: exit 0, the chart tests included
- `mise run e2e` (against `mise run dev`) -- expected: the sign-in specs pass
