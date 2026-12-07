---
title: 'Story 2.6: Package feed connections — npm and PyPI'
type: 'feature'
created: '2026-12-06'
status: 'done'
baseline_commit: 'd9bd710336ecccb2bf3f633dba230b8c5084c4f1'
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
- [x] T1 `control-plane/migrations/0014_package_feeds.sql` -- columns and CHECKs above -- AC 1, 2
- [x] T2 `api/openapi.yaml`, `mise run gen:api` -- the contract -- AC 1
- [x] T3 `inventory/packages/` (+ unit tests) -- npm and PyPI listing, archive fetch, checksum, safe unpack, lock files -- AC 2, 4
- [x] T4 `inventory/connector.rs`, `discovery.rs`, `validate.rs`, `connections.rs`, `store/`, `enumerate/`, `sbom/` -- the collection and its callers -- AC 1, 2, 4
- [x] T5 `web/` settings form, catalogue, unit tests, e2e labels -- AC 1, 5
- [x] T6 `control-plane/tests/feeds.rs`, `tests/blackbox/feed_stub.rs` -- served tests (AC-to-test)
- [x] T7 `AGENTS.md` layout line, `deferred-work.md` (bearer-token feeds)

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
| 1 | `tests/feeds.rs::a_basic_npm_feed_is_tested_sealed_and_saved` (stub asks Basic; ciphertext and ledger hold no password; status `ok`; wrong password 422 `unauthorized`; kind change 400); `inventory/validate` unit `feed_inputs_follow_their_ecosystem` | served + unit | pass (`check:test-db` 112/112 after the review patches; unit); `tests/feed_runs.rs::an_archive_on_the_feeds_origin_gets_its_credentials` (review P7) pass |
| 2 | `tests/feeds.rs::{npm_versions_are_fetched_checked_unpacked_and_scanned, pypi_versions_are_fetched_checked_unpacked_and_scanned}` (real Syft, fake Grype: `sbom_packages` purl `pkg:npm/..`/`pkg:pypi/..`, caveat `no_lock_file`, scan `done`; stub request log has only filtered paths); `packages/archive/tests.rs::{traversal_is_refused, a_link_out_is_refused_and_none_is_created, a_wrong_checksum_is_refused, a_lock_file_drops_the_caveat}`; `packages/{npm,pypi}` parsing units; Syft output per ecosystem in Design Notes | served + unit | pass; review P7 adds `tests/feed_runs.rs::an_archive_that_does_not_match_its_checksum_is_not_sbomd` and `archive/tests/limits.rs` (pass); dev: `left-pad` 15, `six` 29 and `idna` 43 versions SBOM'd and scanned |
| 3 | `tests/feed_onboarding.rs::{a_published_npm_version_is_found_sbomd_and_scanned_without_a_trigger, a_published_pypi_version_is_found_sbomd_and_scanned_without_a_trigger}` (10 s interval) | served | pass; review P7 adds `tests/feed_runs.rs::a_feed_run_that_ends_missing_marks_nothing` (pass) |
| 4 | Manual: `rg -n 'Npm\|Pypi\|ecosystem' control-plane/src/{inventory/enumerate,inventory/sbom,scan}` shows no ecosystem branch; `Connector` is the one match | review | pass: no `Npm`/`Pypi` match; `ecosystem` only in `enumerate/record.rs`, which writes `run.kind.ecosystem` from `Connector::artifact_kind` (no branch) |
| 5 | `connections.test.ts::the feed URL has no default in air-gapped mode` (and the `changedKind` test, review P7); `tests/feeds.rs::a_basic_npm_feed_is_tested_sealed_and_saved` asserts a feed without URL 400 | unit + served | pass |

## Implementation Notes

## Spec Change Log

- 2026-12-06 -- Unattended: kept all goals at the step-1 scope check (one user goal: package feeds as connections; the five ACs set the scope).
- 2026-12-06 -- Unattended: intent gaps (filter field, PyPI file choice, Syft cataloger flag, URL default by `air_gapped`, kind immutable, Basic or anonymous only, the caveat's place) took the recommended option; recorded under Decisions and Always.
- 2026-12-06 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage. Spec about 3,450 tokens, inside the 4,000 target.
- 2026-12-06 -- Linear: tasks T1-T7 published as INF-234 to INF-240 under INF-36 (Todo, Epic 2 milestone); INF-36 moved to In Progress; `plan --check` exit 0 before and after.
- 2026-12-06 -- Build: the AC 3 tests live in `tests/feed_onboarding.rs`, not `tests/feeds.rs` (`feeds.rs` stays under 300 lines); the setup they share is `tests/blackbox/feeds.rs`.
- 2026-12-06 -- Build: the `sbom.generated` payload always has `caveats` (`[]` for an image), so `tests/sbom.rs` expects it; `artifact.discovered` gains `ecosystem` and `version` (null for an image).
- 2026-12-06 -- Build: the test sdist fixture has an `egg-info/PKG-INFO`, as setuptools writes it; Syft finds no package from a root `PKG-INFO` alone (DW-96, new). Bearer-token feeds are DW-95.
- 2026-12-06 -- Build: `check` passed; `check:test-db` 109/109; `mise run e2e` 43/43 on the dev deployment at schema 14 (`dev:migrate`); there an npm (`left-pad`) and a PyPI (`six`) feed became `ok` and all 44 versions got SBOMs and scans.
- 2026-12-06 -- Review P1: npm `Packument.name` and `versions` are required and a packument of another name is `invalid_response`; PyPI reads JSON only with `meta.api-version` and HTML only as `text/html` or `application/vnd.pypi.simple.v1+html`; a sha256 not of 64 hex and an empty or NUL npm version are skipped with a warn log; scope search names pass `npm::entry`; a search without `total` pages on while a page is full; the PEP 503 anchor parser (now `packages/pypi/html.rs`) takes either quote, any case and a quoted `>`.
- 2026-12-06 -- Review P2: `packages::check` gives the entries as stored: PyPI names normalised (PEP 503), a duplicate after normalising is a 400 (`"six" is listed more than once`); unit `validate/tests.rs::pypi_entries_are_stored_normalised_and_once`.
- 2026-12-06 -- Review P3: `archive::Limits` (production 1 GiB / 4 GiB / 200 000) is passed to `download` and `unpack`; a raw tar pass (`archive/limits.rs`) refuses an extension entry over 64 KiB and counts every entry and declared size before anything is written; a drop guard in `fetch` sets a stop flag that `unpack` checks per entry ("unpacking was stopped"); `Error::Archive` reasons are cut to 500 bytes through `Failure::redacted`; a non-success body is read to at most 4 KiB.
- 2026-12-06 -- Review P4: `syft_input` failures and the Syft error are redacted with `credentials.secrets()` plus the connector's secrets.
- 2026-12-06 -- Review P5: `artifact.removed` adds `ecosystem` and `version` (null for an image); `tests/onboarding.rs` expects them.
- 2026-12-06 -- Review P6: the air-gapped URL hint shows only when `instance.data === true`; `CONNECTION_FAILURES` and `sbom::reason` speak of a registry or feed (`no_catalog` also names a feed scope); the chart README names the about 5 GiB `/tmp` per package SBOM worker and a feed's archive host egress rule; `packages::check` matches `Npm` and `Pypi` and refuses `Registry`.
- 2026-12-06 -- Review P7: served `tests/feed_runs.rs` (checksum mismatch `sbom_failed` without Syft, an archive on the feed's origin gets Basic, a missing listed package marks nothing; stub switches `tamper`, `archives_on_feed`); units for `Npm::next_page` paging, the packument checks, page types, anchors, the limits (`archive/tests/limits.rs`), a correct `sha1:` download, zip refusal reasons and `reason(&Error::Archive)`; `connectionBody` and `changedKind` moved to `connections.ts` and tested; the PyPI test asserts the `sbom.generated` caveats; `npm_tarball` lost its unused `lock`.
- 2026-12-06 -- Unattended: the review patches (P1 to P7) were applied by a fresh worker (the subagent tool has no resume action). 23 patch rows in 7 groups; B11 deferred as DW-97 (medium, unverified); 11 findings rejected (Review Triage Log). Known limit: a tar entry whose pax `size` differs from its header size is refused as unreadable by the raw pass.
- 2026-12-06 -- Verification after the review patches: `mise run check` exit 0 (lob warnings only; new: `tests/blackbox/feed_stub.rs` 301 lines); `mise run check:test-db` 112/112; `mise run e2e` 43/43 on the dev deployment.
- 2026-12-06 -- Dev after the review patches (`cargo watch` rebuilt the dev binary at 23:51 on the synced sources; `/api/v1/readyz` 200 at schema 14): the npm (`left-pad`, 15 versions) and PyPI (`six`, 29) feeds re-enumerated `ok` at 00:06 with no `artifact.removed`; a new PyPI feed added through the API with entry `Idna` was stored as `idna` and its 43 versions got SBOMs (`pkg:pypi/idna@…`, `no_lock_file`) and `done` scans; Test connection of an npm feed against `https://pypi.org/simple` answered `invalid_response` (P1). The feed form was exercised by unit tests and the API only, not in a browser.
- 2026-12-07 -- `tests/blackbox/feed_stub.rs` trimmed to 300 lines (one blank doc line); `mise run check:fast` exit 0. Status `done` (Build complete); sprint status `review`. The close stage runs next.
- 2026-12-07 -- Linear: INF-36 and its tasks INF-234 to INF-240 moved to In Review, each with an activity note (story comment `7c051eef`, marker `in-review:mywnmlsk`); `plan --check` exit 0 before and after.
- 2026-12-07 -- Close stage: `mise run check` exit 0 on `d1f4b9d508d0` (change `mywnmlsk`). `mise run dev` was not running; started it, and Okteto rebuilt both images and redeployed (revision 21). The Pod's synced `control-plane/src` and `migrations` hash equals the local tree, `web/build/index.html` is equal, no source is newer than the dev binary (built 23:51 after the review patches), and the process started 00:49. `/api/v1/readyz` 200 at schema 14. `mise run e2e` 43/43.
- 2026-12-07 -- Push: `jj push --bookmark develop` (fast checks passed) moved `develop` from `4fb56f4209f0` to `d1f4b9d508d0`.
- 2026-12-07 -- CI run 47726001814 on `d1f4b9d508d0` is red: `fast`, `codeql` and `e2e` succeeded; `cluster` failed at `test-db` (110/112): `onboarding::a_pushed_image_is_found_sbomd_and_scanned_without_a_trigger` (fewer than 3 more enumerate jobs within 60 s) and `scan_feeds::a_start_enqueues_one_scan_for_an_sbom_without_one` (no start-up "scans enqueued" line within 5 s). Both are earlier stories' tests. The whole test step ran 1.8 times slower than run 47700674848 (1521 s against 848 s), beside `e2e` and `codeql` jobs with a cold Cargo cache; the server log shows slow River statements and pool acquires. Locally `check:test-db` on the same commit passed 112/112 (1083 s). Recorded as DW-98 (medium). The `build` run 47726001851 succeeded. Story not done.
- 2026-12-07 -- Unattended: the agent cannot rerun a job (read-only Actions access), so it pushes `develop` forward to this record change for one new `ci-gate` run, as in the Story 2.3 and 2.4 closes. Rejected: a longer wait in the two tests in this stage (they belong to Stories 2.4 and 2.5, and the slowdown was the runner, not this story); `done` on a red result.
- 2026-12-07 -- Push: `jj push --bookmark develop` (fast checks passed) moved `develop` from `d1f4b9d508d0` to `3660cc8fbfef` (record change `qrzuypxn`, docs only).
- 2026-12-07 -- CI run 47734025293 on `3660cc8fbfef`: `fast`, `cluster` (`check:test-db` 112/112, 976 s), `codeql`, `e2e` and `ci-gate` succeeded; the `build` run 47734025321 succeeded.
- 2026-12-07 -- Closed (closure record `kmooyllx`): `sprint-status.yaml` `done`; Linear INF-36 and INF-234 to INF-240 Done with activity notes (story comment `7fe9f5dd`, marker `done:3660cc8f`). No open deferred entry has Story 2.6 as owner; DW-98 extended.

### Closure (2026-12-07)

Closed under `_bmad/custom/story-lifecycle.md` step 6, in the unattended BMAD loop (implementation `mywnmlsk`, close record `qrzuypxn`, closure record `kmooyllx`).

- Review: Build review layers (iteration 1: groups P1 to P7 patched, B11 deferred as DW-97, 11 findings rejected). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open.
- Local gate on the final patch `d1f4b9d508d0`: `mise run check` exit 0; `check:test-db` 112/112 (1083 s).
- Dev environment: the Pod's synced sources and `web/build` equal the local tree, and the dev binary was built after the last product edit; `/api/v1/readyz` 200 at schema 14; `mise run e2e` 43/43 passed.
- Push: `jj push --bookmark develop` moved `develop` from `4fb56f4209f0` to `d1f4b9d508d0`, then to `3660cc8fbfef`.
- CI: run 47726001814 (`d1f4b9d508d0`) was red on `cluster` (two timing tests of Stories 2.4 and 2.5 on a slow runner, DW-98). Run 47734025293 on `develop` commit `3660cc8fbfef` (no product change after `d1f4b9d508d0`): `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. https://github.com/Infantry-Cloud/Armoury/actions/runs/47734025293
- Deferred work: no open entry has Story 2.6 as owner. Open from this story with other owners: DW-95 (medium, Story 2.7), DW-96 (low, Story 2.11), DW-97 (medium, unverified, Story 2.12), DW-98 (medium, the served-test helpers). Extended by this story: DW-59, DW-86.

## Review Triage Log

Review iteration 1 (2026-12-06, model `anthropic/claude-fable-5-2`, diff `/tmp/story-2-6-review.patch` without `_bmad-output`, `Cargo.lock` and generated code, 165 kB). Layers: blind (B), edge case (E), verification gap (V), acceptance (A). Groups: P1 feed answers checked before use; P2 PyPI entries normalised; P3 archive hardening; P4 secret redaction; P5 removal payload; P6 words, README and the kind match; P7 tests.

| # | Finding | Verdict | Evidence | Route |
|---|---|---|---|---|
| B1 | A PyPI version's chosen file, so its digest, changes when a wheel is added later | low | True by the spec rule, but only when a version first has only an sdist or a new wheel sorts first by name; cibuildwheel uploads all files together and new tags (`cp313`) sort after older ones. A fix needs stored digests in the connector | reject |
| B2, E2, E8 | A 200 answer that is not a feed page gives no versions, the test passes and the run's end marks every version removed | medium | True: `Packument.versions` is `#[serde(default)]`; any non-JSON page is scraped as HTML; an empty list is never visited (`record.rs`) | patch P1 |
| B3, E4, E5, E7 | Feed values reach the database CHECKs unchecked (sha256 form, empty npm version); scope search names skip `npm::entry` | low | True: one bad entry fails the connection's run on every retry; the filters are direct | patch P1 |
| E6 | A search answer without `total` stops after one page | low | True (`from + read < total` with `total` 0); direct | patch P1 |
| B14, E3 | The PEP 503 anchor parser drops single-quoted, upper-case or raw `>` anchors | low | True (`pypi.rs:110-121`); a dropped file is a missing or removed version | patch P1 |
| B4, E13 | PyPI entries are stored as typed: `Six` and `six` are two repositories | low | True: `validate::target` keeps the text; an edit that changes case removes and rediscovers every version; normalising is direct | patch P2 |
| B5, E9 | A non-success answer's body is read whole into memory | medium | True: `download` calls `response.text()` on an error status of a host the feed names | patch P3 |
| E1 | A GNU long-name or pax entry of gigabytes is read into memory before the budget | medium | True: tar 0.4.46 `next_entry` calls `read_all()` on those entries without a limit (`archive.rs:416-440`); a published package can OOM-kill the control plane | patch P3 |
| B8, E11 | Skipped tar entries inflate uncounted; the blocking unpack outlives the attempt and can recreate the run folder | medium | True: only written bytes count; `spawn_blocking` is not cancelled on drop | patch P3 |
| B8 (timing), E10 | 15 min download + 20 min Syft exceed the 24 min deadline | low | The attempt still ends with a `Late` reason and retries; cosmetic | reject |
| B9 | `Error::Archive` reasons are not cut | low | True: an archive path of any length goes to `failure_reason`; cutting is direct | patch P3 |
| B6, E (deletion), A4 | The registry SBOM path redacts fewer secrets than before | low | True: the old code redacted with `credentials.secrets()` too; `Connector::secrets` omits the AWS secret key and service-account key | patch P4 |
| B10 | `artifact.removed` does not name the package version | low | True (`removal.rs:43,60,84-95`); direct | patch P5 |
| B7, E12 | The archive URL can name any host, also in air-gapped mode | low | The air-gapped egress policy admits only configured hosts; common mirrors rewrite tarball URLs to themselves; a host rule adds a parameter | reject |
| B11 | Scope paging over search can miss names that reorder, so they are marked removed | maybe-false | Needs two scope runs against `registry.npmjs.org` compared; the stub list is stable | defer (DW-97, medium unverified) |
| B12 | `artifacts_package_check` admits an image with one package column | low | True, but only `record.rs` writes the columns, always together; a fix needs a new migration | reject |
| B13, V7, A2, E15, A7 | The feed form's body and air-gapped default are untested; the hint shows while the instance query loads; feed failures say "registry" | low | True (`ConnectionForm.svelte:138` uses `!== false`; `CONNECTION_FAILURES`, `sbom::reason`) | patch P6 (words), P7 (tests) |
| B15 | A `PUT` without `kind` on a feed gets a registry rule error | low | The answer is still 400; the UI always sends `kind` | reject |
| B16 | The chart README does not name a feed's scratch use or archive hosts | low | True; a direct doc line | patch P6 |
| A6 | `packages::check` maps any other kind to PyPI rules | low | True (`_ => pypi::entry`); an explicit match is direct | patch P6 |
| E14 | An sdist and a wheel can spell one version differently | low | Modern tools normalise file names; deduplicating needs PEP 440 normalisation | reject |
| E16 | A kind chosen before the instance query answers gets no default URL | low | Convenience only; the admin types the URL | reject |
| V1, A1 | No test shows a refused archive ending `sbom_failed` with its reason and no Syft run | medium | Gap filed with a mutation | patch P7 |
| V2 | A correct `sha1:` download is untested | medium | Gap filed with a mutation | patch P7 |
| V3 | Basic on an archive of the feed's own origin is untested | medium | Gap filed with a mutation | patch P7 |
| V4, A3 | A listed feed package missing in a run is untested | medium | Gap filed with a mutation | patch P7 |
| V5 | `Npm::next_page` paging is untested | medium | Gap filed with a mutation | patch P7 |
| V6 | The download and unpack limits are never exercised | medium | Gap filed | patch P7 (limits passed in, so tests use small ones) |
| A8 | Weak test assertions (zip reasons, PyPI ledger caveat, unused `lock` parameter) | low | True; direct | patch P7 |
| A5, A9 | The AC-to-test table's AC 4 path and row 5 name | low | Fix edits this spec | reject |
| A10 | An sdist-only version without `egg-info` gets an empty SBOM | low | Already DW-96 (Story 2.11) | reject (carried in DW-96) |

## Design Notes

Syft 1.57.2 output observed on 2026-12-06 (`syft dir:<unpacked> -o syft-json`), to confirm on the dev deployment:

| Archive | Default catalogers | With `+javascript-package-cataloger` |
|---|---|---|
| `express-4.21.2.tgz` (npm) | 0 packages | 1: `pkg:npm/express@4.21.2` from `/package/package.json` |
| `requests-2.32.3-py3-none-any.whl` | 1: `pkg:pypi/requests@2.32.3` from `/requests-2.32.3.dist-info/METADATA` | same |
| `requests-2.32.3.tar.gz` (sdist) | 2: `requests` (`PKG-INFO`), `pytest-httpbin@2.0.0` (`requirements-dev.txt`) | same |

So a package SBOM holds the package itself, not its dependencies: the `no_lock_file` caveat is what makes that visible.

Confirmed on the dev deployment (2026-12-06, the real feeds, the connector's call): npm `left-pad` gives 1 package per version (`pkg:npm/left-pad@1.3.0`, type `npm`); PyPI `six` wheels give 1 (`pkg:pypi/six@1.17.0`, type `python`). Old `six` versions published only as an sdist (0.9.0 to 1.4.1) give 0 packages: Syft reads an sdist's `<name>.egg-info/PKG-INFO`, not its root `PKG-INFO` alone (reproduced locally; DW-96). Every SBOM carries `no_lock_file`; all 44 package artifacts were scanned `done`.

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db` -- the Story 2.6 tests pass

**Manual checks:**
- Dev (`mise run dev`, `mise run dev:migrate` for 0014): `readyz` 200 at schema 14; an npm feed `https://registry.npmjs.org` with `left-pad` and a PyPI feed `https://pypi.org/simple` with `six` become `ok`; their artifacts get real-Syft SBOMs and scans; record the Syft packages per ecosystem.
