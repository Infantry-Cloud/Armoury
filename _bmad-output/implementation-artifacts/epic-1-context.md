# Epic 1 Context: Install, sign in, and the Armoury shell

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Give a SecOps engineer a working, self-hosted Armoury in minutes: one `helm install` brings up the control plane with durable bundled storage, the engineer signs in with a bootstrap admin (OIDC and the three roles optional, set only through Helm values), and lands in the Armoury shell (labelled black sidebar, ⌘K palette, Light default and Dark themes) on an honest empty Home page. The epic delivers no product FRs. It lays the API spine, storage, job queue, auth/RBAC and the UI floor (tokens, accessibility, message catalogue, banned-pattern guards) that every later epic inherits. Story 1.1 (scaffold, gate, CI, Okteto dev loop) is done; Agent Readiness must pass before Stories 1.2+ start Build.

## Stories

- Story 1.1: Monorepo scaffold with an aggregate local gate and CI
- Story 1.2: Install the control plane with one Helm command, durable storage included
- Story 1.3: Sign in with the bootstrap admin
- Story 1.4: Declarative OIDC sign-in and role-based access
- Story 1.5: Design tokens and the Light and Dark themes
- Story 1.6: App shell, sidebar navigation and the empty Home page
- Story 1.7: Accessibility, message catalogue and responsive baseline
- Story 1.8: Command palette and keyboard map
- Story 1.9: Banned-pattern guards

## Requirements & Constraints

- **Install path is sacred:** one `helm install` (Helm 4) with default values and no required configuration; fully air-gap capable, no phone-home. Anything that would break "install to first posture view in < 30 min" stays out of the install path.
- **Durability:** single-instance control plane (no HA), but losing the pod never loses data; Postgres and the object store sit on persistent volumes.
- **Access control:** OIDC configured declaratively only (Helm values/env, never a UI wizard, no API to change it) and optional at install; bootstrap admin always works, including during an IdP outage; roles admin / analyst / auditor; claims that map to no role are denied, never defaulted. Scoped CI tokens are not a role.
- **Options with smart defaults:** where several valid approaches exist (session lifetimes, rate limits, agent port exposure), make them Helm values with a default, so a default install needs nothing. Config comes only from env/Helm values; secrets via k8s Secret refs.
- **Dev loop:** keep `mise run dev` (`okteto up`) running during every step; verify against that deployment plus `mise run check`; fix an unhealthy loop before writing code. No local container runtime, cluster or database; images build on Okteto; every `okteto`/`kubectl` call uses the explicit context (see `AGENTS.md`).
- **UI floor:** WCAG 2.2 AA in both themes, full keyboard operability, reflow to 400% zoom, reduced motion, all copy externalised in British English, retired labels banned. Automated checks enforce all of it, and later routes are covered automatically.

## Technical Decisions

- **Gate and CI:** `mise run check` is the handoff gate (Rust fmt/clippy/nextest incl. `#[sqlx::test]` against digest-pinned `apache/age:release_PG18_1.8.0` run as a Pod in the Okteto namespace via port-forward; web lint, `svelte-check`, Vitest; generated-code drift). Every CI step is a mise task (CodeQL, gitleaks, Renovate too); workflows only call `mise run ci:<tier>`. Install/durability/egress tests run in `mise run ci:e2e` against a fresh Okteto preview or namespace with real images.
- **Data and queue:** Postgres 18 + AGE 1.8 is the source of truth, with separate schemas per capability; SeaweedFS for blobs (only via the `blob` module); external DB/S3 opt-in (docs state the exact rights; migration fails clearly when one is missing). Two logins: `armoury_owner` owns all tables and is used only by the migration Job (and later the maintenance CronJob); `armoury_app` owns nothing and is the only Secret the control-plane pod mounts. Migration Job `armoury migrate` (post-install/pre-upgrade hook, retries the DB up to 10 min) runs River migrations, then forward-only `sqlx` migrations, creates the AGE graph and grants. The control plane is not ready until the schema version is current; the documented install must not use `--wait`/`--atomic`. Jobs use `riverqueue =0.5.0` (needs `sqlx` 0.9 + `jiff`) with transactional enqueue; if the commit/rollback proof fails, switch to `graphile_worker` in Story 1.2.
- **History coverage:** a test requires every application table to have a history table or an explicit "not evidence" marker; `sessions` and `user_preferences` are "not evidence". Logs (`tracing` JSON) never contain credentials.
- **API spine:** `api/openapi.yaml` is the contract; `mise run gen:api` regenerates Rust server types and the TS client; generated code is never hand-edited, and handlers live in their capability module (`httpapi` only mounts). Conventions: `/api/v1/<plural-noun>`, snake_case JSON and query params, unwrapped resources, `{items, page}` cursor lists, `{error:{code,message,details}}` envelope with HTTP status semantics, UUIDv7, RFC 3339 UTC, `X-Armoury-*` headers. SPA and API are served from one origin.
- **Auth and RBAC (`auth` module):** OIDC code flow (`openidconnect`); the OIDC issuer is an admin-configured endpoint called only by `auth`. httpOnly Secure SameSite cookie, no tokens in JS. Sessions in Postgres `sessions` (cookie holds a random ID, table stores its hash; survive restart; sign-out deletes the row; 8 h idle / 24 h max defaults). Sign-in rate limits: 5 failures per username per 15 min → 15 min block; 20 tries per IP per 15 min. Every operation declares `x-armoury-role` (spec test fails without it); `x-armoury-role-setting` opens a route to the next lower role when the named setting is true; `x-armoury-ci-token: true` marks routes a Bearer CI token may call (403 elsewhere; cookies never count). `GET /api/v1/auth/config` returns the resolved config with secrets redacted.
- **Preferences:** `user_preferences` keyed by OIDC issuer + `sub` (fixed ID for the bootstrap admin) via `GET`/`PUT /api/v1/me/preferences`: theme (`light` default | `dark`) and the single-key-shortcut switch (default on). Every role edits its own.
- **Air gap and agent port:** `airGapped: true` means zero outbound connections (proved by an egress test on a CNI that enforces NetworkPolicy) and is exposed read-only via the API. The chart renders a separate agent port and Service (`LoadBalancer` default, `NodePort`, or TLS-passthrough ingress; a TLS-terminating ingress is unsupported because the control plane ends mTLS itself; the listener arrives in Story 3.1).
- **Frontend:** svelte-query over the generated client for server state, Svelte 5 runes for local state, surface components co-located with routes. shadcn primitives in `lib/components/ui`, shared brand-layer components in `lib/design/`, palette in `lib/command/`, tokens and fonts in `lib/theme/`. API enums stay locked; UI labels map from them in one place in the message catalogue. Shortcuts and palette actions compose into one registry.

## UX & Interaction Patterns

- **Tokens and themes:** semantic roles mapped onto shadcn CSS variables with the exact DESIGN.md values, Light (unsuffixed) and Dark (`-dark`), plus `--paper`, `--dq`, `--dq-muted`, `--dq-wash`. Components never use raw hex or theme-suffixed variables. Theme switches instantly, persists server-side, new users get Light, no OS-preference detection. `print-*` tokens are Typst-only. No red anywhere; lime only for the active nav item, one primary per view and the agreed exceptions.
- **Type and shape:** self-hosted IBM Plex Sans (variable), Bold Italic (22px wordmark only) and Plex Mono 400 (IDs, commands, keys). Nine sizes only (12·13·14·15·17·20·24·30·40), weights 400/500/600, `tabular-nums` in data, sentence case. One density; flat tonal depth with 1px rules; the only shadow is the ⌘K dialog. Opacity on text only for disabled controls (0.45). Automated AA contrast check (field edges and focus ring ≥ 3:1).
- **Shell:** 252px black sidebar with wordmark, "Search or jump to… ⌘K", Home · Software · Issues · Exposure · Reports, divider, Settings · Help, and the user menu (avatar, name, role → Personal settings, Sign out) at the foot. No top nav or page header; each surface has a title equal to its nav label, one summary line and the three-column master-detail layout. Empty surfaces show a calm "nothing here yet" line. Pre-setup Home states that no sources are connected (setup actions arrive in Stories 2.2 and 3.2). Settings is a panel list (Connections, Sources, Policy, Access, Signals, Personal) at `/settings/<panel>`; this epic fills Personal and Access. Help opens a placeholder.
- **Roles in the UI:** auditor mutation controls are absent from the DOM, not disabled.
- **Loading and errors:** layout-mirroring skeletons; errors show the envelope `message` in plain words. A failed save (e.g. a Settings panel) shows an inline error with Try again in that panel, keeping entered values. Never a bare spinner or a toast.
- **Responsive:** ≥1280 full sidebar; 1024–1279 icon rail with list and detail side by side; <1024 icon rail with list and detail stacked and a Back link at the same URL. No horizontal page scroll (tested at 1440/1100/900/320px and 200% text).
- **⌘K and keyboard:** shadcn `Command` in a 660px dialog, groups Issues · Software · Exposure · Actions. It traps focus, returns focus on `Esc`, never navigates on its own, announces results politely and shows fixed no-match copy. Every shortcut must have a palette entry. Single-key shortcuts work only outside text fields and can be switched off; `⌘K`/`⌘↵` always work; `?` opens the palette's Keyboard shortcuts view; no custom bindings.
- **Banned patterns:** one modal only (⌘K), no drawers, no toasts, no second lime primary, no compact density, no data-quality grade in list rows, no celebratory animation. Lint and tests enforce all of them.

## Cross-Story Dependencies

- 1.2 builds on 1.1's `ci:e2e` Okteto deployment; 1.3 needs 1.2's database; 1.4 extends 1.3's sessions with OIDC and RBAC middleware (test-only routes prove the role-setting and CI-token paths; Stories 9.5 and 11.1 add the real ones).
- 1.5's preferences API feeds 1.6's theme picker and 1.8's shortcut switch; 1.7's and 1.9's checks apply to 1.6's shell and automatically cover later routes.
- Before Story 1.8 starts Build, the UX spec must set the `g`-letters for the renamed surfaces, any new meanings for `t`/`e`, and the layout of the Keyboard shortcuts view. ⌘K routing to Exposure activates with Story 6.3.
- Story 2.1 later extends the migration Job with monthly partitions and adds the maintenance CronJob.
