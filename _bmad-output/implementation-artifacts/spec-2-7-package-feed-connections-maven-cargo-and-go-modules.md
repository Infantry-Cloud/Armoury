---
title: 'Story 2.7: Package feed connections — Maven, Cargo and Go modules'
type: 'feature'
created: '2026-12-07'
status: 'ready-for-dev'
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
- [ ] T1 `migrations/0015_more_package_feeds.sql`, `api/openapi.yaml`, `mise run gen:api` -- kinds -- AC 1, 2
- [ ] T2 `inventory/packages/{maven,cargo,go,html}.rs` + unit tests -- entries, listing, versions, digests, URLs, escaping -- AC 1, 2
- [ ] T3 `inventory/{connector.rs,packages/mod.rs,packages/archive.rs,enumerate/,sbom/syft.rs,providers/mod.rs}` -- the collection, known versions, measuring, JAR/POM, lock files -- AC 2
- [ ] T4 `web/` kinds, URLs, hints, tests -- AC 1
- [ ] T5 `tests/blackbox/file_feed.rs`, `tests/fixtures/grype-db/`, `tests/feed_kinds.rs`, `tests/feed_onboarding.rs`, `tests/feed_findings.rs` -- served tests -- AC 1, 2, 3
- [ ] T6 `AGENTS.md` layout line, chart README egress line, `deferred-work.md` (DW-95 owner, new limits)

**Deferred work this story owns or touches:** owns DW-95 (token auth; moved, see Decisions). Touches DW-59 (the file stub is axum, extend), DW-96 (an old crate without `Cargo.lock` gives 0 packages, like the sdist; extend), DW-86 (unchanged).

**Acceptance Criteria:**
- Given the connector collection from Story 2.6, when an admin adds a Maven repository (group filter), a Cargo registry (sparse index, crate filter) or a Go module proxy (`GOPROXY` protocol, module-path filter), then each connects, validates and reports status exactly as npm/PyPI feeds do (FR29).
- Given a connected Maven, Cargo or Go feed, when enumeration runs, then in-scope versions become artifacts (ecosystem `maven`/`cargo`/`go`), their archives (JAR/POM, `.crate`, module zip) are SBOM'd by Syft as in Story 2.6 (`syft file:<path>` for JAR files) and scanned by the same pipeline, with the Story 2.6 one-hour onboarding test per connector (FR2, FR6, FR9).
- Given each of the five package ecosystems, when the integration tests run against seeded test feeds, then at least one known-vulnerable package version per ecosystem produces the expected finding end to end.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `tests/feed_kinds.rs::maven_cargo_and_go_feeds_are_tested_and_saved` (status `ok`, `kind` in ledger, bad entry 400, Maven group without listing 422 `no_catalog`); `inventory/validate/tests.rs::{maven,cargo,go}_entries_follow_their_rules` | served + unit | |
| 2 | `tests/feed_kinds.rs::{maven,cargo,go}_versions_are_fetched_checked_and_scanned` (real Syft, fake Grype; ecosystem, digest, purl, caveats; a known version is not measured again); `tests/feed_onboarding.rs::a_published_{maven,cargo,go}_version_is_found_sbomd_and_scanned_without_a_trigger`; units for index paths, `dl`, escaping, metadata, the 60 s measure limit | served + unit | |
| 3 | `tests/feed_findings.rs::each_ecosystem_finds_its_known_vulnerability` (real Syft and Grype, pruned DB: log4j-core 2.14.1 CVE-2021-44228, lodash 4.17.20 CVE-2021-23337, requests 2.31.0 CVE-2024-35195, time 0.1.43 CVE-2020-26235, a module requiring golang.org/x/text v0.3.5 CVE-2021-38561) | served | |

## Implementation Notes

## Spec Change Log

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal: JVM, Rust and Go packages covered; the three ACs set the scope).
- 2026-12-07 -- Unattended: intent gaps (Maven group listing, Go digest, known-version reuse, DW-95 out of scope) took the recommended option; recorded under Decisions.
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage. Spec about 3,500 tokens, inside the 4,000 target.
- 2026-12-07 -- Linear: tasks T1-T6 published as INF-241 to INF-246 under INF-37 (Todo, Epic 2 milestone); INF-37 moved to In Progress; `plan --check` exit 0 before and after.

## Review Triage Log

## Design Notes

Syft 1.57.2 output observed on 2026-12-07 (local, real archives):

| Archive | Packages |
|---|---|
| `log4j-core-2.14.1.jar` (`file:`) | `pkg:maven/org.apache.logging.log4j/log4j-core@2.14.1` (java-archive-cataloger) |
| `log4j-bom-2.14.1.pom` as `pom.xml` (`dir:`) | `pkg:maven/org.apache.logging.log4j/log4j-bom@2.14.1` (java-pom-cataloger) |
| `anyhow-1.0.98.crate` (has `Cargo.lock`) | 65, the crate itself without a purl (rust-cargo-lock-cataloger) |
| `time-0.1.43.crate` (no `Cargo.lock`) | 0 |
| `golang.org/x/text@v0.3.5` zip | the module, version `UNKNOWN`; its `go.mod` requirements with versions |

So a Go module's SBOM shows its dependencies, not its own version, and an old crate without `Cargo.lock` gives an empty SBOM (its caveat `no_lock_file` shows why). Real Grype 0.122.1 on the pruned DB matched all five test SBOMs (`--by-cve`).

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db` -- the Story 2.7 tests pass

**Manual checks:**
- Dev (`mise run dev`, `mise run dev:migrate` for 0015): `readyz` 200 at schema 15; Maven `https://repo1.maven.org/maven2` with `org.apache.logging.log4j:log4j-core`, Cargo `https://index.crates.io` with `anyhow`, Go `https://proxy.golang.org` with `golang.org/x/text` become `ok`; their artifacts get SBOMs and scans; log4j-core 2.14.1 shows CVE-2021-44228.
