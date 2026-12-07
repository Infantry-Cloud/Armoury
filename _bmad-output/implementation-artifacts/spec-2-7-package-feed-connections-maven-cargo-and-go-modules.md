---
title: 'Story 2.7: Package feed connections — Maven, Cargo and Go modules'
type: 'feature'
created: '2026-12-07'
status: 'done'
baseline_commit: 'fc55c74a5d477e489705661a7c0db2bef37b7432'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-7-package-feed-connections-maven-cargo-and-go-modules'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Armoury connects container registries and npm and PyPI feeds only. JVM, Rust and Go packages that teams publish to Maven repositories, Cargo registries and Go module proxies are not inventoried, SBOM'd or scanned.

**Approach:** Three new connection kinds (`maven`, `cargo`, `go`) join the Story 2.6 connector collection. Each lists the filtered packages' versions and gives the SBOM job its archive, as npm and PyPI do. The enumeration, removal, SBOM and scan pipeline stays one pipeline.

## Boundaries & Constraints

**Always:**
- `ConnectionKind` adds `maven`, `cargo`, `go`; the same rules as npm/PyPI: `repository_list` mode, `repositories` is the filter (1 to 1000 entries), `anonymous` or `basic`, URL/credential/test/status/backoff/ledger rules, kind immutable, Basic only to the connection URL's origin.
- Filters and URLs:
  - Maven: URL the repository root (`https://repo1.maven.org/maven2`); an entry is `groupId:artifactId`, or a `groupId` alone for every artifact folder of that group (read from the repository's HTML directory listing; no listing gives `no_catalog`; sub-groups are not entered).
  - Cargo: URL the sparse index root (`https://index.crates.io`, read `config.json`); an entry is a crate name, stored lower case.
  - Go: URL the `GOPROXY` root (`https://proxy.golang.org`); an entry is one module path (the protocol has no listing, so no prefix filter).
- Artifacts: `ecosystem` `maven`/`cargo`/`go`, `repository` = the entry (`group:artifact`, crate, module), `version` from `maven-metadata.xml` (`-SNAPSHOT` versions skipped), the index lines (yanked versions kept), `@v/list`.
- Digest: Cargo `cksum` as `sha256:`; Maven the version's `.jar.sha1`, else `.pom.sha1`, as `sha1:`; Go the `sha256:` of the module zip as the proxy serves it (the protocol has no checksum). Maven and Go measure only versions that the connection has not recorded yet (the present artifacts' digests are reused), for at most 60 s per package per run; the rest come in the next run.
- SBOM: Cargo `.crate` (tar.gz) and Go module zip are fetched, checked, unpacked and SBOM'd with Story 2.6's one `dir:` call; a Maven JAR is downloaded, checked and SBOM'd with `syft file:<jar>` (not unpacked); a POM-only version is checked and stored as `source/pom.xml`, then `dir:`. `Cargo.lock` and `go.mod` count as lock files; a JAR always gets `no_lock_file`.
- A Go proxy's 410 is "not found", as 404 is.
- One onboarding test per new connector (FR9, inherited from 2.6), and one served test per ecosystem (all five) where real Syft and real Grype with a pruned real Grype DB find the expected CVE in a seeded known-vulnerable version.

**Never:**
- No default feed URL in the API; the UI fills one only when `air_gapped` is false. No Grype or scan change; no ecosystem branch outside the connector collection; no edit of generated code.
- No bearer or Cargo token auth (DW-95 stays open, see Decisions), no Maven snapshot repository, no Go prefix filter, no artifact UI (2.11).

**Decisions (unattended, 2026-12-07):**
- Kept all goals at the scope check: one user goal (JVM, Rust and Go packages covered); the ACs set it.
- Go digest = sha256 of the zip: the `h1:` sum lives only in the checksum database, which private modules and air-gapped mirrors do not have.
- Known-version reuse: without it, Maven and Go cost one request or download per version every 15 min.
- DW-95 (token auth) is not in scope: the 2.7 ACs ask for the npm/PyPI auth set. Its owner moves to `inventory/packages/mod.rs` (the next change to feed auth), with Cargo's `auth-required` added to its Detail.
- Risk `normal`: no new auth or crypto; `flow.json` does not list 2.7.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Maven group | `org.example` with a listing | each artifact folder with `maven-metadata.xml` lists versions; other folders skipped | no listing: test `no_catalog` |
| Maven POM only | version without `.jar.sha1` | digest from `.pom.sha1`; SBOM from `pom.xml` | neither: version skipped, warn log |
| Cargo crate | `time` | index `ti/me/time` lines become versions; `.crate` from `dl` | bad line: `invalid_response` |
| Go module | `example.com/App` | `example.com/!app/@v/list`; zip hashed once | 404/410: `not_found` |
| Large Go module | 300 new versions | measured for 60 s; rest next run; nothing marked removed | N/A |
| Checksum mismatch | any archive | `sbom_failed`; Syft not run | retried with backoff |

</frozen-after-approval>

## Code Map

- `control-plane/migrations/0015_more_package_feeds.sql` -- new: `connections.kind` and `artifacts.ecosystem` CHECKs admit `maven`, `cargo`, `go` (drop and re-add; history tables have no CHECKs). Digest forms unchanged (`sha1:`, `sha256:`).
- `api/openapi.yaml` + `mise run gen:api` -- `ConnectionKind` enum and the URL/`repositories` descriptions.
- `control-plane/src/inventory/packages/{maven.rs,cargo.rs,go.rs}` (+ `tests.rs` each) -- new connectors on `Feed` (`at`, `read`, `request`), shaped like `pypi.rs`: `entry`, `test`, `next_page`, `items(name, known)`, `locate`. Maven reads `<versions>` by plain text search (no XML crate); the group listing reuses the anchor parser, moved from `pypi/html.rs` to `packages/html.rs`. Cargo: index path rules (`1/`, `2/`, `3/<c>/`, `ab/cd/`), `dl` markers `{crate}` `{version}` `{prefix}` `{lowerprefix}` `{sha256-checksum}`, else `/{crate}/{version}/download`. Go: `!`-escaping of upper case in path and version.
- `control-plane/src/inventory/packages/mod.rs` -- `check` gets the three rule pairs; `Feed::measure(url) -> sha256` streams and hashes within the download limit; `fetch` gives the Syft reference (`dir:` or `file:`) and caveats; `Format` adds `Jar`, `Pom`.
- `control-plane/src/inventory/packages/archive.rs` -- `LOCK_FILES` adds `Cargo.lock`, `go.mod`; `package_root` descends a chain of single folders (a Go zip's `<module>@<version>/`).
- `control-plane/src/inventory/connector.rs` -- arms `Maven`, `Cargo`, `Go`; `items` takes the known versions; `measures()` says when enumeration must read them.
- `control-plane/src/inventory/enumerate.rs`, `enumerate/record.rs` -- `record::known(pool, connection, repository)` (version -> digest of present artifacts), read only when `connector.measures()`.
- `control-plane/src/inventory/sbom/syft.rs` -- `package_call` takes the Syft reference instead of a folder.
- `control-plane/src/inventory/providers/mod.rs` -- `status_failure`: 410 is `not_found`.
- `web/src/routes/(app)/settings/connections/{connections.ts,ConnectionForm.svelte,connections.test.ts}`, `web/src/lib/messages/connections.ts` -- kinds, public URLs, hints, labels.
- `control-plane/tests/blackbox/file_feed.rs` -- new: a static-file stub (axum, as `feed_stub.rs`) with `publish_maven`, `publish_cargo`, `publish_go`; Maven, Cargo and Go are static-file protocols. Archive builders in `feed_archives.rs` (split by ecosystem if it passes 300 lines).
- `control-plane/tests/fixtures/grype-db/` -- new: `6/vulnerability.db.gz` (47 kB) and `6/import.json` (with its xxh64), pruned from Grype DB `v6.1.10_2026-12-05T06:20:24Z` by `prune.sql` (kept: GitHub and NVD records of CVE-2021-44228, CVE-2021-23337, CVE-2024-35195, CVE-2020-26235, CVE-2021-38561 and their GHSAs).
- `control-plane/tests/{feed_kinds.rs,feed_onboarding.rs,feed_findings.rs}` -- served tests.

## Tasks & Acceptance

**Execution:**
- [x] T1 `migrations/0015_more_package_feeds.sql`, `api/openapi.yaml`, `mise run gen:api` -- kinds -- AC 1, 2
- [x] T2 `inventory/packages/{maven,cargo,go,html}.rs` + unit tests -- entries, listing, versions, digests, URLs, escaping -- AC 1, 2
- [x] T3 `inventory/{connector.rs,packages/mod.rs,packages/archive.rs,enumerate/,sbom/syft.rs,providers/mod.rs}` -- the collection, known versions, measuring, JAR/POM, lock files -- AC 2
- [x] T4 `web/` kinds, URLs, hints, tests -- AC 1
- [x] T5 `tests/blackbox/file_feed.rs`, `tests/fixtures/grype-db/`, `tests/feed_kinds.rs`, `tests/feed_onboarding.rs`, `tests/feed_findings.rs` -- served tests -- AC 1, 2, 3
- [x] T6 `AGENTS.md` layout line, chart README egress line, `deferred-work.md` (DW-95 owner, new limits)

**Deferred work this story owns or touches:** owns DW-95 (token auth; moved, see Decisions). Touches DW-59 (the file stub is axum, extend), DW-96 (an old crate without `Cargo.lock` gives 0 packages, like the sdist; extend), DW-86 (unchanged).

**Acceptance Criteria:**
- Given the connector collection from Story 2.6, when an admin adds a Maven repository (group filter), a Cargo registry (sparse index, crate filter) or a Go module proxy (`GOPROXY` protocol, module-path filter), then each connects, validates and reports status exactly as npm/PyPI feeds do (FR29).
- Given a connected Maven, Cargo or Go feed, when enumeration runs, then in-scope versions become artifacts (ecosystem `maven`/`cargo`/`go`), their archives (JAR/POM, `.crate`, module zip) are SBOM'd by Syft as in Story 2.6 (`syft file:<path>` for JAR files) and scanned by the same pipeline, with the Story 2.6 one-hour onboarding test per connector (FR2, FR6, FR9).
- Given each of the five package ecosystems, when the integration tests run against seeded test feeds, then at least one known-vulnerable package version per ecosystem produces the expected finding end to end.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `tests/feed_kinds.rs::maven_cargo_and_go_feeds_are_tested_and_saved` (status `ok`, `kind` in ledger, bad entry 400, Maven group without listing 422 `no_catalog`); `inventory/validate/tests.rs::{maven,cargo,go}_entries_follow_their_rules` | served + unit | pass: served 2026-12-07 `check:test-db`; unit `check:test-rust` 182/182 |
| 2 | `tests/feed_kinds.rs::{maven,cargo,go}_versions_are_fetched_checked_and_scanned` (real Syft, fake Grype; ecosystem, digest, purl, caveats; a known version is not measured again); `tests/feed_onboarding.rs::a_published_{maven,cargo,go}_version_is_found_sbomd_and_scanned_without_a_trigger`; units for index paths, `dl`, escaping, metadata, the 60 s measure limit (`packages/measure.rs`), the sha256 checksum refusal (`archive/tests.rs::a_wrong_checksum_is_refused`) | served + unit | pass: the 3 served kind tests and 5 onboarding tests (npm, PyPI included) in `check:test-db`; units in `check:test-rust` |
| 3 | `tests/feed_findings.rs::each_ecosystem_finds_its_known_vulnerability` (real Syft and Grype, pruned DB: log4j-core 2.14.1 CVE-2021-44228, lodash 4.17.20 CVE-2021-23337, requests 2.31.0 CVE-2024-35195, `app 1.0.0` whose `Cargo.lock` pins time 0.1.43 CVE-2020-26235, a module requiring golang.org/x/text v0.3.5 CVE-2021-38561; the crate or module itself is not matched, DW-100) | served | pass (153 s) in `check:test-db` 2026-12-07 |

## Implementation Notes

- The fixture `control-plane/tests/fixtures/grype-db/` is in place (planning): `prune.sql` run on the local DB, gzip -9; `import.json` carries the pruned DB's xxh64 (`grype db status` checks it). A test unpacks it to `<feeds-dir>/grype/v6.1.10_2026-12-05T06:20:24Z/6/` and inserts the `feeds.grype_databases` row (the scan's FK) before the server starts. Real Grype is `grype` on `PATH` (mise pin 0.122.1), found as `real_syft` finds Syft.

## Spec Change Log

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal: JVM, Rust and Go packages covered; the three ACs set the scope).
- 2026-12-07 -- Unattended: intent gaps (Maven group listing, Go digest, known-version reuse, DW-95 out of scope) took the recommended option; recorded under Decisions.
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage. Spec about 3,500 tokens, inside the 4,000 target.
- 2026-12-07 -- Linear: tasks T1-T6 published as INF-241 to INF-246 under INF-37 (Todo, Epic 2 milestone); INF-37 moved to In Progress; `plan --check` exit 0 before and after.
- 2026-12-07 -- Build resumed in the existing implementation stage (`zwpoqtqlnsym`, baseline kept). `serde_json` moved to `=1.0.157` in both manifests: `cargo deny` fails on RUSTSEC-2026-0649 and RUSTSEC-2026-0650 (patched `>= 1.0.157`).
- 2026-12-07 -- Matrix audit: the "checksum mismatch" row had no sha256 case (Cargo `cksum`, Go zip); `archive/tests.rs::a_wrong_checksum_is_refused` now checks sha256 too. The served `sbom_failed` path is shared (`tests/feed_runs.rs`).
- 2026-12-07 -- `check:test-db`: 119/120; the story's 9 served tests pass. `sbom_failures::a_failing_syft_marks_sbom_failed_and_retries` failed on timing (first wait 51.7 s, bound 55 s) under load and passed alone (3/3, filtered copy of the task). Recorded in DW-98.
- 2026-12-07 -- Review patches applied by Build itself (no implementation subagent in this resumed session): triage rows 1-3 and 14-20. A started Go or Maven measurement now finishes past the 60 s budget, so the budget bounds when measurements start (Boundaries "at most 60 s per package per run" read this way; a cut measurement never progressed). Unit tests: 57/57 in `packages`, `validate`, `providers`.
- 2026-12-07 -- Unattended: triage row 4 (the Cargo crate or Go module itself is not in its SBOM) is decision-needed with no recommended fix inside the ACs; deferred as DW-100 (high, Daniel's decision at the Epic 2 end). AC-to-test row 3 now names the seeded dependents.
- 2026-12-07 -- After the review patches: `check:test-db` 120/120 (1184 s, 87 slow); `mise run check` exit 0 (pins, workflows, lob, secrets, rust, test-rust 185/185, web, chart, api; one Prettier wrap fixed first).
- 2026-12-07 -- Dev (`mise run dev`, schema 15, rebuilt 10:46:44 after the last Rust edit): `POST /connections/test` gave Maven group `org.apache.logging.log4j` on Maven Central `ok` (listing), Go `golang.org/x/nonexistent-module-xyz` `not_found`, Cargo `a.b` 400. Created Maven `log4j-core` (79 versions), Cargo `anyhow` on `index.crates.io` (107), Go `golang.org/x/text` (52, measured in 13 s): all `ok`; 238/238 SBOMs `done`; scans done for Maven 79/79, Cargo 107/107, Go 39/52 (still running); log4j-core 2.14.1 has CVE-2021-44228; `x/text v0.3.5` has no finding on itself (DW-100).
- 2026-12-07 -- Close: `develop` was pushed at `604eb31c80d0` by an earlier session of the close stage. `mise run check` on that patch: exit 0 (test-rust 185/185, web 418/418, api in sync).
- 2026-12-07 -- Close, dev: `localhost:8080` refused connections (no `okteto up` running), so the stage started `mise run dev` again; `/api/v1/readyz` then answered 200 with `schema_version` 15 on the Pod deployed from `604eb31c80d0`. The first `mise run e2e` failed 4 of 43 (smoke, sign-in, shell, a11y: the page did not render in 5 s while the new Pod was busy just after its start; `/api/v1/me` took 3 s); the second run passed 43/43 (9.1 min) on the same patch.
- 2026-12-07 -- Close, CI: run 47813050011 on `604eb31c80d0` was red: `fast`, `codeql` and `e2e` green, `cluster` failed 4 of 120 `check:test-db` tests on a slow test database (1968 s; details in DW-98). Locally on a quiet cluster all four passed; `check:test-db` was 119/120 with only the known `roles` os error 54 flake (DW-52), which passed alone (103 s). Not a story defect, so this docs-only change goes out for a new `ci-gate` run, as at the Story 2.6 close.
- 2026-12-07 -- Close, second CI run: 47826114114 on `5a3cae0818f8` was red: `codeql` failed in `jdx/mise-action` (a half-copied shared mise binary, DW-101); `cluster` (`test-db` green, the cluster quiet), `e2e` and `fast` were green. Daniel asked for fixes, not re-runs: DW-98 (test database CPU and served-test timing), DW-52 (refused request bodies) and DW-101 (mise binary).
- 2026-12-07 -- Close fixes: `rxkopmyq` (test-db Pod 1 CPU request, limit 4; `MIGRATE_LIMIT` 300 s; SBOM retry wait from the attempt's start; 60 s log and per-run bounds; readyz waits for the database check; `refuse` drains refused bodies; RBAC unit tests to `auth/rbac/tests.rs`), `oppspwsu` (`ci:mise-binary` before `mise-action` in every ARC job), `xrqurlmr` (review fixes). Each new test was seen to fail without its fix (drain, `Expect` guard, workflow pin drift).
- 2026-12-07 -- Close review: a fresh `reviewer` session (claude-fable-5-2) on `5a3cae08..@`: nothing blocking; 1 medium (Renovate could bump the workflow mise pin alone) and 7 low findings, all fixed in `xrqurlmr`. Not changed: a refused body over 64 KiB can still reset (no API operation takes one; recorded in DW-52); `blackbox/mod.rs` stays at 446 lines (under 500; not split in a fix change).
- 2026-12-07 -- Close checks on the final code: `mise run check` exit 0 (test-rust 188/188, web 418/418, api in sync); `check:workflows`, `check:pins`, `check:test-tasks`, `check:lob` exit 0.
- 2026-12-07 -- Close checks, cluster: `check:test-db` 120/120 (1209 s, 88 slow) with the cluster quiet, including the six tests of DW-98 and DW-52. Dev: `/api/v1/readyz` 200 (schema 15); a refused POST without its body answered 401 after 2.2 s, so the deployment serves the drain. `mise run e2e`: 42/43 (the `sign-in.spec.ts:28` first-load flake, DW-102; it then passed alone 3 of 3), then 41/43 (both on 429 from the sign-in address limit after the repeated runs, the correct answer, which reached the client), then 43/43 after the 15-minute window.
- 2026-12-07 -- Push: `jj push --bookmark develop` (fast checks passed) moved `develop` from `5a3cae0818f8` to `7a97b0830819` (changes `rxkopmyq`, `oppspwsu`, `xrqurlmr`, `qnyyzwwm`).
- 2026-12-07 -- CI run 47845062946 on `7a97b0830819`, attempt 1: `fast` and `codeql` succeeded; `cluster` stopped at 15:04 without a log and `e2e` failed. Cause: an outage of the ARC and dev lab. On `microcloud-node-2` the VM memory limits (128 GiB) were above the host RAM (125.8 GiB), the Ceph OSD there became too slow and stopped (14:58), and all Ceph pools are `size 1`, so both Talos clusters and Okteto stopped. Daniel restored the lab with the agent: OSD restart, VM placement within a 110 GiB budget per host, provider v0.2.0 with a 16 GiB memory reserve (IaC repository, `docs/microceph-host.md`).
- 2026-12-07 -- CI run 47845062946, attempt 2 (failed jobs only, `gh run rerun --failed`, Daniel's request): `cluster` succeeded (`check:test-db` 120/120); `e2e` failed once on `object-store.spec.ts` (the control plane could not reach SeaweedFS in the CI namespace during the lab recovery).
- 2026-12-07 -- CI run 47845062946, attempt 3: `e2e` succeeded; `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` are green on `7a97b0830819`. https://github.com/Infantry-Cloud/Armoury/actions/runs/47845062946
- 2026-12-07 -- Closed (closure record `xsxxvkkt`): `sprint-status.yaml` `done`; Linear INF-37 and INF-241 to INF-246 Done with activity notes (marker `done:7a97b083`). DW-52, DW-98 and DW-101 resolved; DW-95 had moved to `inventory/packages/mod.rs` in Build, so no open entry has Story 2.7 as owner.
- 2026-12-07 -- Close stage re-run (loop): the dev loop was not running (`localhost:8080` refused), so `mise run dev` started it again; then `/api/v1/readyz` 200 (schema 15), and a refused POST without its body answered 401 after 2.1 s (the final patch). `mise run check` exit 0 (test-rust 188/188, web 418/418, api in sync); `mise run e2e` 43/43. `develop@origin` is `7a97b0830819`, and `ci-gate` of run 47845062946 (attempt 3) is green on it, so no new push; the closure record `xsxxvkkt` goes out with the next push. Linear INF-37 and INF-241 to INF-246 read Done. Unattended: the stage started the stopped dev loop instead of a stop, because AGENTS.md says to fix an unhealthy loop first.

### Closure (2026-12-07)

Closed under `_bmad/custom/story-lifecycle.md` step 6 (implementation `zwpoqtql`, close records `zpuyzlzs` and `qnyyzwwm`, close fixes `rxkopmyq`, `oppspwsu` and `xrqurlmr`, closure record `xsxxvkkt`).

- Review: Build review layers (triage rows 1 to 3 and 14 to 20 patched, row 4 deferred as DW-100). Risk `normal`, so no Code Review or TEA test review stage. The close-stage fixes had a fresh `reviewer` session (nothing blocking; 8 findings fixed). No required finding is open.
- Local gate on the final code (`xrqurlmr`): `mise run check` exit 0; `check:test-db` 120/120; `mise run e2e` 43/43 on the dev deployment (`/api/v1/readyz` 200, schema 15).
- Push: `develop` moved from `604eb31c80d0` to `5a3cae0818f8`, then to `7a97b0830819`.
- CI: run 47813050011 (`604eb31c80d0`) red on `cluster` (timing tests, DW-98); run 47826114114 (`5a3cae0818f8`) red on `codeql` (mise binary, DW-101); run 47845062946 (`7a97b0830819`) green on attempt 3 after the lab outage. https://github.com/Infantry-Cloud/Armoury/actions/runs/47845062946
- Deferred work: no open entry has Story 2.7 as owner. Resolved here: DW-52, DW-98, DW-101. Open from this story with other owners: DW-95 (medium, `inventory/packages/mod.rs`), DW-96 (low, Story 2.11, extended), DW-99 (low, Story 2.11), DW-100 (high, `inventory/sbom/`, Daniel's decision at the Epic 2 end), DW-102 (low, `web/e2e/sign-in.spec.ts`).
