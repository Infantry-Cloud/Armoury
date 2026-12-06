# Epic 2 Context: Fleet inventory and uniform scanning, shown as a populating posture view

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

The SecOps engineer connects a container registry or package feed. Armoury then enumerates every artifact, makes an SBOM of each centrally with Syft and scans it with one fleet-wide Grype configuration. Every scan is recorded in a tamper-evident evidence ledger. Home and Software fill in live and show coverage gaps openly, never hiding them. This is the first product slice and the base for re-evaluation, enrichment, triage, exposure and evidence packs in later epics. It also has to meet the product gate: a visibly populating posture view within 30 minutes of install, and full initial evaluation within 24 hours at the scale anchor. Issues are grouped by severity from the start. Epic 5 decides the order within each group.

## Stories

- Story 2.1: Tamper-evident evidence ledger
- Story 2.2: Connect a container registry and enumerate its images
- Story 2.3: Central SBOM generation with Syft
- Story 2.4: Uniform vulnerability scanning of stored SBOMs
- Story 2.5: Continuous onboarding within one hour
- Story 2.6: Package feed connections — npm and PyPI
- Story 2.7: Package feed connections — Maven, Cargo and Go modules
- Story 2.8: OCI artifacts beyond container images
- Story 2.9: Home summary — checking, coverage and freshness
- Story 2.10: Home — Needs attention and open issues by severity
- Story 2.11: Software list and software detail
- Story 2.12: Prove minute 29 — scripted install-to-posture run
- Story 2.13: Prove the scale anchor — initial-evaluation load test

## Requirements & Constraints

- **Discovery without CI changes:** registries and package feeds are connected with read-only credentials, and Armoury enumerates their contents. New digests or versions are SBOM'd and scanned within 1 h of discovery with no manual trigger. Re-enumeration runs every 15 min by default.
- **Uniform, deterministic scanning:** there is one fleet-wide Grype config, with no per-artifact or API override. The same SBOM with the same DB must give identical findings. Each finding records its last-evaluated time, Grype version and DB version.
- **All scanning runs on the server:** Syft and Grype run only in the control plane. An SBOM or finding produced anywhere else is never used.
- **Honest degradation:** unscanned artifacts, failed SBOMs, unreachable registries or feeds and a missing vulnerability DB must show up as coverage gaps. They must never appear as zero issues or be silently dropped. Failed jobs retry with backoff and stay visible.
- **Evidence integrity:** the ledger is append-only and hash-chained. Corrections are superseding entries. Past state must be reconstructable from the history tables. No credential or secret may appear in the ledger or in history.
- **Air-gap:** nothing reaches the internet implicitly. Package feeds have no default public endpoint in air-gapped mode. With no DB imported, scans do not run and the gap is reported.
- **Performance gates:** install to a live, visibly checking Home and Software in < 30 min. At the scale anchor (hundreds of repositories, thousands of images), projected initial evaluation is ≤ 18 h, and posture, findings-page and artifact-list reads stay at p95 ≤ 500 ms under load. A miss is a blocking finding.
- **Options with smart defaults (PROC2):** discovery mode, re-enumeration interval and worker count are configurable, but a default install needs no setup.

## Technical Decisions

- **Capability modules:** `evidence`, `inventory` (connectors, Syft, coverage), `scan`, `feeds` (Grype DB), `posture`, `tools`, `blob`. Connectors register in one collection, and the pipeline does not branch on ecosystem beyond the connector. Follow Locality of Behaviour: at most 3 layers, wiring only in `main.rs`, one `thiserror` enum per capability, and traits only at the third use.
- **Database roles:** `armoury_owner` owns every schema and table and is used only by the migration Job and the maintenance CronJob. `armoury_app` owns nothing and has no UPDATE or DELETE grant on ledger or history tables. Tests prove both.
- **Ledger:**
  - Each entry holds the type, subject, payload digest, tool and feed versions, actor, a UUIDv7 ID, an RFC 3339 UTC time, the previous entry's hash and its own hash.
  - An entry is written in the same transaction as the data it records.
  - All appends go through one function that serializes them with a Postgres advisory lock.
  - The ledger is partitioned by month on entry time.
  - Large content (SBOMs, scan output) lives in the object store, content-addressed by digest.
- **History tables:**
  - Evidence-bearing tables get an insert-only history table (`valid_from`/`valid_to`), filled only by a database trigger and partitioned by month on `valid_to`.
  - Versions must not overlap, but do not use `WITHOUT OVERLAPS`.
  - A version is written only when the content changes. A re-evaluation writes one run entry instead.
  - A coverage test fails on any table that has neither a history table nor a "not evidence" marker.
  - The maintenance CronJob keeps partitions 3 months ahead.
- **Jobs:** use `riverqueue`, enqueued in the same transaction as their data. Enumeration is paginated and resumable. Backoff starts at 1 min and doubles up to 1 h, with no retry limit. SBOM jobs use a bounded worker pool, by default the pod's CPU limit and at least 2.
- **Credentials:** use envelope encryption with AES-256-GCM through `aws-lc-rs`. Each credential gets its own data key, the record ID is used as AAD, and each record keeps a key ID for rotation. The master key comes from a Secret, or is generated on first start. Credentials never appear in API responses, logs or subprocess argv; pass them through per-invocation env.
- **Tools:** Syft and Grype are pinned CLIs in the control-plane image, checksum-verified and run through `tools` with timeouts, stderr capture and version capture.
  - Images: `syft <ref> -o syft-json`.
  - Package archives: checksum-checked, unpacked safely (no path traversal and no links outside the folder), then `syft dir:<path>`. JAR files use `syft file:<path>`. An archive without a lock file gets a caveat that its dependency versions are not exact.
  - Scanning: `grype sbom:<file> -o json --by-cve` with `GRYPE_DB_AUTO_UPDATE=false`.
  - `feeds` keeps each DB in `<feeds-dir>/grype/<db-version>/`. Armoury never reads Grype's SQLite schema.
- **Registry access:** use the `oci-client` crate. Discovery modes are catalog (default), provider API (ECR, Artifact Registry, Docker Hub) and repository list.
- **Artifact types:** `image`, `package` (ecosystems `npm`, `pypi`, `maven`, `cargo`, `go`), `oci_artifact` (with its media type) and `filesystem`.
- **Findings and issues:**
  - A finding is one match on one artifact. Each scan replaces the findings of its artifact.
  - **Key ID:** the `vulnerability.id` Grype gives under `--by-cve` (the first CVE among the matched record's related IDs, else the original GHSA, OSV or distro ID). Armoury never chooses a key itself.
  - **Aliases:** the key ID plus every `relatedVulnerabilities[].id` of the match; Epic 2 adds no other source (OSV and CVE List aliases arrive with Story 4.4 and never change a key ID). Known limit: the second CVE of a two-CVE advisory is not an alias before 4.4.
  - **Alias storage:** `scan.findings.aliases text[]`, sorted, deduplicated, key ID included, GIN-indexed; look up with `aliases @> ARRAY[<id>]`. No separate alias table; history keeps old aliases.
  - **Key change:** when a new DB changes the key (e.g. GHSA → CVE), the next scan closes the old row in history and writes a new row whose aliases hold the old key. Decisions (Story 5.3) attach by vulnerability ID + purl@version to any group whose aliases contain that ID, so they never detach.
  - **Severity and description:** taken from the record Grype reports for the match (under `--by-cve`, the matched advisory's own record). If its severity or description is Unknown or empty, use the first related record in Grype's output that has one, and name it in `severity_source`. Only a match with no rated record is `unrated`.
  - Severity groups: `critical`/`high`/`medium`/`low`/`negligible`/`unrated`; `negligible` and `unrated` sort after `low` and are hidden at 0 in the UI.
  - Issues are finding groups keyed by key ID + package purl@version. Needs attention and all counts are computed on the server. KEV, enrichment, Exposure and ⌘K search match on any alias; the UI shows the key ID, other aliases in technical details.
  - The issue sentence is the first sentence of the record's description, unchanged, with its source and retrieval time; none when there is no description.
  - Use the locked enums (`untriaged`, …) in code and API. Plain labels appear only in the UI catalogue.
- **API:**
  - Paths follow `/api/v1/<plural-noun>` with snake_case JSON.
  - Lists use the `{items, page}` shape with cursor pagination, a `total` and group counts; no offset pagination.
  - Errors use the `{error:{code,message,details}}` envelope.
  - Every operation declares `x-armoury-role`.
  - Every answer-bearing response (posture, artifact) carries `provenance`: `sources[]`, `coverage`, `freshness` and `caveats[]` when partial. A contract test enforces this.
- **Health endpoint:** reports ledger and history size and database volume headroom.
  - Bundled Postgres: PVC size minus `pg_database_size`.
  - External Postgres: measured against a configured budget. With no budget it reports size only, plus "headroom unknown".
  - A warning shows at 80 % by default.
- **SeaweedFS hardening:** an ingress NetworkPolicy admits only control-plane Pods and the migration Job, on port 8333 only. Unused ports are turned off or bound to loopback where possible.

## UX & Interaction Patterns

- **Layout:** three-column master-detail: sidebar, grouped list column and tabbed detail column. There is one density only. Lists use the pager "1–25 of N · page 1 of M", never infinite scroll.
- **Checking band:** an edge-to-edge `paper` band shown while backlog exists. It has a determinate bar with "X of Y checked (Z%)", an estimate in words and the line "You can keep working…". It is polite `role="status"`, never modal and never a spinner. The SPA polls the Home summary about every 10 s, only while backlog exists. Rows show step text ("Reading packages · step 2 of 3", "Waiting its turn"). Skeletons appear only where data is missing.
- **Coverage-gap row:** "Not checked yet N" sits where the missing rows would be. It names the count and where, and says "Their issues are unknown, not absent." It is not dismissible or collapsible and links to its cause.
- **Freshness strip (Home):** each source appears in plain words with its age, with the technical term small in `text-3`. A stale source turns amber, with an amber dot and its age in words. Software detail shows provenance inline instead.
- **Severity:** shown as a word plus a 4-step bar marker, in text colour only. There are no fills and no red.
- **Errors:**
  - A failure to start an action (Check again) shows an inline error with Try again, never a toast.
  - An unreachable registry shows a `clay-wash` error band. Its Try again is the view's only lime action, and Add software turns grey.
  - Affected rows read "As of HH:MM · registry" in amber. Nothing is removed.
- **Role-based visibility:** controls for actions above the user's role are absent, not disabled. For example, auditors do not see the connection add, edit and delete controls.
- **Empty Home:** before any source is connected, Home shows the title and "Connect a registry" with a copy-paste one-liner in a code block with Copy. There is no illustration.
- **Open UX items (settle with UX before Build):**
  - where the uniformity claim sits on Home
  - Add software's destination
  - how CI-submitted software is grouped and labelled
  - what Data quality shows before a score exists
  - the How to fix and Details tabs

## Cross-Story Dependencies

- **Order inside the epic:** 2.1 (ledger and history pattern) comes before every evidence-writing story. Then 2.2 → 2.3 → 2.4 → 2.5 form the pipeline. 2.6, 2.7 and 2.8 extend the connector collection from 2.2 and 2.6, and inherit the one-hour onboarding test from 2.6. 2.9 → 2.10 → 2.11 read `posture` and the finding groups. 2.12 and 2.13 validate the whole epic.
- **Decisions still open before Build** (record and get user approval; the 2.4 alias, key ID and severity decisions N1, N2, N3, N10 are settled above):
  - **2.10:** the issue-sentence source label (Q2), and the Negligible and Not rated yet markers (Q4).
  - **2.11:** the minimum role for Check again (O4).
- **Carried over from Epic 1 (deferred work):**
  - **2.1:** SeaweedFS ports open without authentication (DW-18); S3 5xx retry when creating the bucket (DW-27); Story 1.2 test-quality debt (DW-28); small error-handling and naming divergences (DW-61).
  - **2.2:** move the auth middleware and paths from `httpapi` into `auth/` (DW-57); add the first served-router 403 test below a route's role (DW-42); decide whether server envelope messages go through the catalogue (DW-64).
  - **2.9:** split `surfaces.test.ts` by surface (DW-58); run the one-lime count with the palette open (DW-63).
  - **2.11:** make palette commands role-aware (DW-62).
  - **An Epic 2 chart story:** `existingSecret` values for the bundled credentials (DW-26, DW-33) and the pre-upgrade hook deadlock (DW-22).
- **Later epics fill placeholders:**
  - Epic 3: Deployed / Not deployed, Where it runs, and the second setup action.
  - Epic 4: feed re-evaluation, KEV (Actively exploited), Signed (4.10) and end-of-life (4.9).
  - Epic 5: order within groups, reviews and Review all.
  - Story 6.3: the Exposure tab.
  - Epic 7: licences.
  - Epic 8: data quality, metrics and the partition-headroom metric (8.3).
  - Story 9.1: point-in-time questions, which build on the reconstruction test.
  - Story 9.7: archive and drop in the maintenance CronJob.
- **Reuse:** the 2.12 script is reused by Epic 3, which adds the agent install step. The 2.13 fixtures are reused by the Epic 4 (R2) and Epic 6 (R1) load tests.
