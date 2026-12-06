---
title: 'Story 2.6: Package feed connections — npm and PyPI'
type: 'feature'
created: '2026-12-06'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-6-package-feed-connections-npm-and-pypi'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Armoury connects only container registries. Packages that teams publish to npm and PyPI feeds are not inventoried, SBOM'd or scanned.

**Approach:** A connection gets a `kind` (`registry`, `npm`, `pypi`). A connector collection opens the right connector for each kind. Enumeration, re-enumeration, removal, the SBOM job and the scan job stay one pipeline. A feed connector lists the filtered packages' versions and, for the SBOM job, fetches the version's archive, checks it against the feed checksum, unpacks it safely and gives Syft `dir:<path>`.

## Boundaries & Constraints

**Always:**
- `ConnectionInput.kind` (enum `ConnectionKind`: `registry` default, `npm`, `pypi`); `Connection.kind` required. A feed takes `discovery_mode: repository_list`; `repositories` is its package filter (1 to 1000 entries): npm a package name or a scope `@team/`; PyPI a project name. Feeds take `anonymous` or `basic`. The kind of a saved connection never changes (400).
- Feed URL: npm the registry URL, PyPI the simple index URL (pip `index-url`); a path is allowed. Same URL, credential, envelope-encryption, test, status, backoff and ledger rules as a registry; `connection.created`/`updated` payloads add `kind`.
- Artifacts of a feed: `artifact_type = 'package'`, `ecosystem` (`npm`, `pypi`), `repository` = package name, `version`, `digest` = the feed checksum of the chosen archive (npm `integrity` sha512 as `sha512:<hex>`, else `shasum` as `sha1:<hex>`; PyPI `sha256:<hex>`). PyPI chooses the first wheel by file name, else the first sdist. A PyPI file without a sha256 is not recorded (warn log).
- npm reads the abbreviated packument per name and `/-/v1/search?text=scope:<scope>` pages for a scope (names outside the scope dropped). PyPI reads `<index>/<normalised name>/` (PEP 691 JSON, else PEP 503 HTML). Nothing reads a whole-registry listing.
- SBOM of a package: download (max 1 GiB) into the run folder, hash while streaming and compare with the artifact digest, unpack (tar.gz, zip; max 4 GiB and 200 000 entries) into `<run>/source`. An absolute or `..` path, or a link whose target leaves the folder, refuses the archive; no link is ever created. A refusal or a mismatch is `sbom_failed` with its reason. Syft: `dir:<source> -o syft-json --select-catalogers +javascript-package-cataloger --source-name <name> --source-version <version>`, the same call for every package.
- No lock file (`package-lock.json`, `npm-shrinkwrap.json`, `yarn.lock`, `pnpm-lock.yaml`, `poetry.lock`, `Pipfile.lock`, `uv.lock`, `pdm.lock`) in the package root gives caveat `no_lock_file`: in `inventory.sboms.caveats` and the `sbom.generated` payload.
- Credentials go only to the connection URL's origin; an archive on another origin is fetched without them.
- `images_found` counts a feed's present package versions; the UI says "Versions found".

**Never:**
- No default feed URL in the API; the UI fills one in only when `air_gapped` is false. No Grype change, no new scan config, no ecosystem branch in `enumerate`, `sbom` or `scan` outside the connector collection.
- No Maven, Cargo, Go (2.7), no artifact API or UI list (2.11), no bearer-token auth, no edit of generated code.

**Decisions (unattended, 2026-12-06):**
- Reuse `repository_list` + `repositories` for the filter: the store, settings digest, cursor and removal work unchanged.
- PyPI prefers a wheel: Syft 1.57.2 gives the package from its `METADATA`; an sdist also yields `requirements-dev.txt` entries (observed: `pytest-httpbin` for `requests-2.32.3.tar.gz`).
- `+javascript-package-cataloger`: Syft's default directory catalogers find nothing in an npm tarball (observed: 0 packages for `express-4.21.2.tgz`; 1, `pkg:npm/express@4.21.2`, with it).
- Bearer-token feeds (npmjs private, GitHub Packages) are deferred to `deferred-work.md`.
- Risk `normal`: the existing envelope encryption is reused unchanged; `flow.json` does not list 2.6.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| npm feed saved | names `left-pad`, `@team/` | versions of `left-pad` and of the scope's packages become artifacts; SBOM `done`, scan `done` | N/A |
| New version published | feed `ok`, tick due | artifact, `artifact.discovered`, SBOM, scan, no trigger | N/A |
| Unknown name | `left-pd` | test fails `not_found`; in a run: `Missing`, nothing marked | backoff |
| Scope on a mirror without search | `@team/` | test fails `no_catalog` | 422 |
| Checksum mismatch / traversal / link out | archive | `sbom_failed` with the reason; Syft not run | retried with backoff |
| Wrong password | basic | 422 `unauthorized`; no row | N/A |
| Kind changed on edit | `npm` → `pypi` | 400 | N/A |

</frozen-after-approval>

## Code Map

- `control-plane/migrations/0014_package_feeds.sql` -- new: `connections.kind` (+history, `NOT NULL DEFAULT 'registry'`); `artifacts.artifact_type` admits `package`, `ecosystem`, `version` (+history), digest CHECK admits `sha512:`/`sha1:`, CHECK `(artifact_type = 'package') = (ecosystem IS NOT NULL AND version IS NOT NULL)`; `sboms.caveats text[] NOT NULL DEFAULT '{}'` (+history). History is `LIKE` without CHECKs (0005, 0007): ALTER both tables. No new table, so no grant change.
- `control-plane/src/inventory/connector.rs` -- new: `enum Connector { Registry(discovery::Session), Npm(..), Pypi(..) }` with `open`, `secrets`, `test`, `next_page`, `items(name) -> Vec<Item {digest, tags, version}>`, `syft_input(artifact, run folder) -> {args, env, secrets, caveats}`. The registry arm keeps `manifest`/`platform`/`pull_access`/`syft_call` from `sbom/mod.rs`.
- `control-plane/src/inventory/packages/{mod.rs,npm.rs,pypi.rs,archive.rs}` -- new (+ `tests.rs` files): feed HTTP (Basic only to the origin; `providers::transport` and status mapping as in `providers/mod.rs:204-220`), name rules, parsing, download, unpack, lock files. Use `Endpoints.http`; the download sets its own request timeout (the client's is 30 s).
- `control-plane/src/inventory/{validate.rs,connections.rs,mod.rs}` -- `Target.kind`; feed rules (validate.rs is 270 lines: name rules live in `packages`); kind immutable in `check`.
- `control-plane/src/inventory/store/{mod.rs,row.rs}` -- insert and read `kind`; ledger payload.
- `control-plane/src/inventory/enumerate.rs`, `enumerate/record.rs` -- `Connector` replaces `Session`; `record_image` writes `artifact_type`, `ecosystem`, `version` from the kind; `artifact.discovered` payload adds `ecosystem`, `version`.
- `control-plane/src/inventory/sbom/{mod.rs,store.rs,syft.rs}` -- `generate` calls `Connector::syft_input`; `store::artifact` reads type, ecosystem and version; `done` writes `caveats`; `reason` names archive refusals.
- `api/openapi.yaml` + `mise run gen:api` -- `ConnectionKind`, `kind`, descriptions (URL, `repositories`, `images_found`).
- `web/src/routes/(app)/settings/connections/{ConnectionForm.svelte,connections.ts,+page.svelte,connections.test.ts}`, `web/src/lib/messages/connections.ts` -- kind select, feed fields, default URL by `air_gapped` (GET `/api/v1/instance`), "Add a connection", e2e and `surfaces.test.ts` labels.
- `control-plane/tests/feeds.rs`, `control-plane/tests/blackbox/feed_stub.rs` -- served tests; the stub is an axum router (as `inventory/stub_server.rs`), not a third hand-written HTTP parser (DW-59).
- `Cargo.toml` -- `tar`, `flate2`, `zip` (`deflate` only), exact pins.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/migrations/0014_package_feeds.sql` -- columns and CHECKs above -- AC 1, 2
- [ ] T2 `api/openapi.yaml`, `mise run gen:api` -- the contract -- AC 1
- [ ] T3 `inventory/packages/` (+ unit tests) -- npm and PyPI listing, archive fetch, checksum, safe unpack, lock files -- AC 2, 4
- [ ] T4 `inventory/connector.rs`, `discovery.rs`, `validate.rs`, `connections.rs`, `store/`, `enumerate/`, `sbom/` -- the collection and its callers -- AC 1, 2, 4
- [ ] T5 `web/` settings form, catalogue, unit tests, e2e labels -- AC 1, 5
- [ ] T6 `control-plane/tests/feeds.rs`, `tests/blackbox/feed_stub.rs` -- served tests (AC-to-test)
- [ ] T7 `AGENTS.md` layout line, `deferred-work.md` (bearer-token feeds)

**Deferred work this story owns or touches:** none owned. Touches DW-59 (test helpers: the feed stub uses axum, extend the Detail), DW-86 (`sbom/mod.rs`: a package SBOM is also held in memory, extend), DW-85 (connections page, unchanged).

**Acceptance Criteria:**
- Given Settings → Connections (package feeds), when an admin adds an npm or PyPI feed (endpoint URL, scope/namespace filter, read-only credentials) and tests it, then it is saved with the same validation, envelope encryption and status handling as registry connections (FR29, ARCH17).
- Given a connected feed, when enumeration runs, then the in-scope packages and versions become artifacts (type `package`, ecosystem `npm`/`pypi`), and each version's published archive (npm tarball, PyPI wheel or sdist) is fetched, checked against the feed checksum, unpacked into a temporary folder (path traversal and links outside the folder rejected) and SBOM'd with `syft dir:<path>`, then scanned by the same Grype pipeline with no ecosystem-specific scan config (FR2, FR6, ARCH35), and a package artifact whose archive has no lock file carries the caveat that dependency versions are not exact, and the story records the actual Syft output observed per ecosystem, and enumeration is scoped by the configured filter so connecting a public registry never tries to inventory the whole registry.
- Given a connected feed, when a new in-scope package version is published, then re-enumeration every 15 min discovers it, and it is SBOM'd and scanned within one hour of discovery with no manual trigger, proven by one integration test per connector type (FR9); connectors added in Story 2.7 inherit this criterion and its test.
- Given the connector design, when this story lands, then package feeds register in one connector collection alongside the registry connector, and the pipeline does not branch on ecosystem beyond the connector (composition, ARCH25).
- Given air-gapped mode, when a feed is configured, then there is no default public endpoint — the admin must supply one (internal mirror), so nothing reaches the internet implicitly (NFR4).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `tests/feeds.rs::a_basic_npm_feed_is_tested_sealed_and_saved` (stub asks Basic; ciphertext and ledger hold no password; status `ok`; wrong password 422 `unauthorized`; kind change 400); `inventory/validate` unit `feed_inputs_follow_their_ecosystem` | served + unit | |
| 2 | `tests/feeds.rs::{npm_versions_are_fetched_checked_unpacked_and_scanned, pypi_versions_are_fetched_checked_unpacked_and_scanned}` (real Syft, fake Grype: `sbom_packages` purl `pkg:npm/..`/`pkg:pypi/..`, caveat `no_lock_file`, scan `done`; stub request log has only filtered paths); `packages/archive/tests.rs::{traversal_is_refused, a_link_out_is_refused_and_none_is_created, a_wrong_checksum_is_refused, a_lock_file_drops_the_caveat}`; `packages/{npm,pypi}` parsing units; Syft output per ecosystem in Design Notes | served + unit | |
| 3 | `tests/feeds.rs::{a_published_npm_version_is_found_sbomd_and_scanned_without_a_trigger, a_published_pypi_version_is_found_sbomd_and_scanned_without_a_trigger}` (10 s interval) | served | |
| 4 | Manual: `rg -n 'Npm\|Pypi\|ecosystem' control-plane/src/{inventory/enumerate,inventory/sbom,scan}` shows no ecosystem branch; `Connector` is the one match | review | |
| 5 | `connections.test.ts::the feed URL has no default in air-gapped mode`; `tests/feeds.rs` a feed without URL 400 | unit + served | |

## Implementation Notes

## Spec Change Log

- 2026-12-06 -- Unattended: kept all goals at the step-1 scope check (one user goal: package feeds as connections; the five ACs set the scope).
- 2026-12-06 -- Unattended: intent gaps (filter field, PyPI file choice, Syft cataloger flag, URL default by `air_gapped`, kind immutable, Basic or anonymous only, the caveat's place) took the recommended option; recorded under Decisions and Always.
- 2026-12-06 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage. Spec about 3,450 tokens, inside the 4,000 target.
- 2026-12-06 -- Linear: tasks T1-T7 published as INF-234 to INF-240 under INF-36 (Todo, Epic 2 milestone); INF-36 moved to In Progress; `plan --check` exit 0 before and after.

## Review Triage Log

## Design Notes

Syft 1.57.2 output observed on 2026-12-06 (`syft dir:<unpacked> -o syft-json`), to confirm on the dev deployment:

| Archive | Default catalogers | With `+javascript-package-cataloger` |
|---|---|---|
| `express-4.21.2.tgz` (npm) | 0 packages | 1: `pkg:npm/express@4.21.2` from `/package/package.json` |
| `requests-2.32.3-py3-none-any.whl` | 1: `pkg:pypi/requests@2.32.3` from `/requests-2.32.3.dist-info/METADATA` | same |
| `requests-2.32.3.tar.gz` (sdist) | 2: `requests` (`PKG-INFO`), `pytest-httpbin@2.0.0` (`requirements-dev.txt`) | same |

So a package SBOM holds the package itself, not its dependencies: the `no_lock_file` caveat is what makes that visible.

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db` -- the Story 2.6 tests pass

**Manual checks:**
- Dev (`mise run dev`, `mise run dev:migrate` for 0014): `readyz` 200 at schema 14; an npm feed `https://registry.npmjs.org` with `left-pad` and a PyPI feed `https://pypi.org/simple` with `six` become `ok`; their artifacts get real-Syft SBOMs and scans; record the Syft packages per ecosystem.
