# Epic 1 Context: Install, sign in, and the Armoury shell

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Give a SecOps engineer a working, self-hosted Armoury in minutes. One `helm install` brings up the control plane with durable bundled storage. The engineer signs in with a bootstrap admin (OIDC and the three roles are optional and set only through Helm values) and lands in the Armoury shell: a labelled black sidebar, the ⌘K palette, Light (default) and Dark themes, and an honest empty Home page. The epic delivers no product FRs. It lays the foundations that every later epic inherits: auth and RBAC, preferences, design tokens, accessibility, the message catalogue and the banned-pattern guards. Stories 1.1 (scaffold, gate, CI, Okteto dev loop) and 1.2 (chart, storage, migrations, job queue, air-gap egress) are done.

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

- **Install path:** one `helm install` with default values and no required setup. It is fully air-gap capable, with no phone-home and nothing that needs the internet, so fonts and assets are self-hosted. Nothing may break the "install to first posture view in < 30 min" goal.
- **Access control:** OIDC is configured declaratively only (Helm values, no UI wizard, no API to change it) and is optional at install. The bootstrap admin always works, including during an IdP outage. Roles are ordered admin > analyst > auditor. Claims that map to no role are denied, never given a default role. CI tokens are not a role.
- **Options with smart defaults:** session lifetimes, rate limits and similar tunables are Helm values with defaults, so a default install needs no configuration.
- **UI floor:** WCAG 2.2 AA in both themes, full keyboard operability, reflow to 400% zoom and 200% text, reduced motion, British English copy from one message catalogue, and no retired labels. Automated checks enforce each rule and cover later routes automatically.
- **Lean lifecycle:** each spec holds the Intent, the ACs from `epics.md`, a Code Map and Tasks. Tests are written with the code and are not locked. **1.3 and 1.4 are high risk** (authentication and authorisation): ATDD before the code, then a fresh-session `bmad-code-review`. Other stories use only the Build review layers. A story is done when CI `ci-gate` is green.
- **Gate and dev loop:** `mise run check` is the fast handoff gate and needs no cluster. Run `mise run check:test-db` yourself when a story touches the database. CI runs the cluster tier and e2e, and CodeQL runs on `develop`/`main` pushes. Keep `mise run dev` (`okteto up`) running and verify against it.
- **Known gap:** CodeQL does not scan `.svelte` script blocks. A compensating ESLint rule or a CodeQL workaround is needed before the UI stories (1.5+).

## Technical Decisions

- **API spine:** `api/openapi.yaml` is the contract. Run `mise run gen:api` after every spec change, and never hand-edit generated code. Paths are `/api/v1/<plural-noun>`. JSON and query params are snake_case. Resources are returned unwrapped, and lists are `{items, page}` with cursor pagination. Errors use the `{error:{code,message,details}}` envelope. IDs are UUIDv7, times are RFC 3339 UTC and custom headers are `X-Armoury-*`. The SPA and API share one origin.
- **Auth (`auth` capability):** OIDC code flow via the `openidconnect` crate. The issuer is an admin-configured endpoint, and only `auth` calls it. The session cookie is httpOnly, Secure and SameSite, and no token is ever in JS-accessible storage. Sessions live in Postgres `sessions`: the cookie holds a random ID and the table stores its hash. Sessions survive restarts, and sign-out deletes the row. Lifetimes and sign-in rate limits are Helm values. Unauthenticated `/api/v1/*` calls (except sign-in and health) return 401 with the envelope.
- **RBAC middleware:** every operation declares `x-armoury-role: admin | analyst | auditor`, and a spec test fails on any operation that does not. `x-armoury-role-setting: <setting>` also admits the next lower role when that setting is true. `x-armoury-ci-token: true` marks the only routes where a CI token (`Authorization: Bearer`) is accepted, and every other route returns 403 to a CI token. A session cookie never counts as a CI token. A route test calls every route with every role and with a CI token. Test-only routes prove the role-setting and CI-token paths. `GET /api/v1/auth/config` returns the resolved config with secrets redacted.
- **Preferences:** `user_preferences` is keyed by OIDC issuer + `sub`, or a fixed ID for the bootstrap admin. `GET`/`PUT /api/v1/me/preferences` holds the theme (`light` default | `dark`) and the single-key-shortcut switch (default on). Every role can edit its own preferences. `sessions` and `user_preferences` are marked "not evidence" for the history-coverage test.
- **Data access:** the control plane runs as `armoury_app`, which owns no tables. New tables arrive through forward-only `sqlx` migrations that the migration Job runs as `armoury_owner`, with grants to `armoury_app`. Logs are `tracing` JSON and never contain credentials.
- **Frontend:** server state uses TanStack `svelte-query` over the generated TS client, and local state uses Svelte 5 runes. Surface components live with their routes. Only shadcn primitives go in `lib/components/ui`. Shared brand-layer components (shell, list row, inline error, code block…) go in `lib/design/`. Locked API enums (such as `untriaged`) map to plain UI labels in one place in the catalogue. Palette actions and keyboard shortcuts register into one registry, and a test checks that every shortcut has a palette entry.

## UX & Interaction Patterns

- **Tokens:** semantic roles map onto shadcn CSS variables with the exact DESIGN.md values. Light uses unsuffixed keys and Dark uses `-dark` keys, plus `--paper`, `--dq`, `--dq-muted` and `--dq-wash`. Components never use raw hex or theme-suffixed variables, and lint enforces this. `print-*` tokens are for Typst only. No red. Lime is reserved for the active nav item, one primary action per view and the agreed exceptions.
- **Type and shape:** self-hosted IBM Plex Sans and Plex Mono (IDs, commands, keys only). Nine sizes only plus the 22px wordmark, weights 400/500/600, sentence case, one density, flat tonal depth with 1px rules. Opacity on text only for disabled controls (0.45).
- **Themes:** the theme applies instantly with no reload, persists server-side and defaults to Light. There is no OS-preference detection. The switch is in Settings → Personal and in ⌘K "Switch theme…".
- **Shell:** a 252px black sidebar holds the wordmark, "Search or jump to… ⌘K", Home · Software · Issues · Exposure · Reports, a divider, then Settings · Help. Items are 54px with a 20px icon and label, and the active item mirrors the route. The user menu at the foot (avatar, name, role) opens Personal settings and Sign out. There is no top nav or page header. Each surface has a title equal to its nav label, one summary line and the three-column master-detail layout. Empty surfaces show a calm "nothing here yet" line. Pre-setup Home says no sources are connected. Settings is a panel list (Connections, Sources, Policy, Access, Signals, Personal) at `/settings/<panel>`; this epic fills Personal and Access. Help opens a placeholder.
- **Roles in the UI:** auditor mutation controls are absent from the DOM, not just disabled.
- **Loading and errors:** skeletons mirror the layout, and errors show the envelope `message`. A failed save shows an inline error with Try again in its panel and keeps entered values. Never a bare spinner, never a toast.
- **Responsive:** full sidebar ≥ 1280px, icon rail below; list and detail stack below 1024px with a Back link at the same URL. No horizontal page scroll.
- **⌘K and keyboard:** shadcn `Command` in a 660px dialog with groups Issues · Software · Exposure · Actions. It traps focus, returns focus on `Esc`, never navigates on its own, announces results politely and shows fixed no-match copy. `?` opens its Keyboard shortcuts view. Single-key shortcuts work only outside text fields and can be switched off. `⌘K` and `⌘↵` always work. No custom key bindings.
- **Banned patterns:** one modal only (⌘K), no drawers, no toasts, no second lime primary action, no compact density, no data-quality grade in list rows, no celebratory animation. Each is lint- or test-enforced.

## Cross-Story Dependencies

- 1.3 builds on 1.2's database, chart and migration Job. 1.4 extends 1.3's sessions with OIDC and the RBAC middleware. Stories 9.5 and 11.1 add the real role-setting and CI-token routes.
- 1.5's preferences API feeds 1.6's theme picker and 1.8's shortcut switch. 1.6's shell is the surface that 1.7's and 1.9's checks guard.
- **Blocker for 1.8 Build:** EXPERIENCE.md must first set the `g`-letters for the renamed surfaces, any new meanings for `t`/`e`, and the Keyboard shortcuts view layout (still open). ⌘K routing to Exposure activates with Story 6.3. Setup actions on Home arrive with Stories 2.2 and 3.2.
- The migration Job is a `pre-upgrade` hook. If a story adds an object the Job reads (for example, a Secret), settle the deferred upgrade-deadlock decision first.
