# Epic 2 Context: Fleet inventory and uniform scanning, shown as a populating posture view

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

The SecOps engineer connects a container registry or package feed. Armoury enumerates every artifact, SBOMs each one centrally with Syft and scans it with one fleet-wide Grype configuration. Every scan is recorded in a tamper-evident evidence ledger. Home and Software fill in live while this runs, and coverage gaps are shown openly, never hidden. This is the first product slice, and later epics build on it: re-evaluation, enrichment, triage, exposure and evidence packs. It must pass the product gate: a visibly populating posture view within 30 minutes of install, and full initial evaluation within 24 hours at the scale anchor. Issues are grouped by severity from the start. Epic 5 sets the order within each group.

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

- **Discovery without CI changes:** registries and feeds connect with read-only credentials. Re-enumeration runs every 15 min by default. A new digest or version is SBOM'd and scanned within 1 h of discovery, with no manual trigger. A removed digest is marked no-longer-present, and its history stays.
- **Uniform, deterministic scanning:** there is one fleet-wide Grype config and no per-artifact or API override. The same SBOM and the same DB give identical findings. Each finding records its last-evaluated time, the Grype version and the DB version.
- **All scanning on the server:** Syft and Grype run only in the control plane. An SBOM or finding computed anywhere else is never used. Check again re-queues work through the same pipeline.
- **Honest degradation:** these are always shown as coverage gaps, never as zero issues or dropped rows: unscanned artifacts, failed SBOMs, unsupported OCI types, an unreachable registry or feed, and a missing vulnerability DB. Failed jobs retry with backoff and stay visible.
- **Evidence integrity:** the ledger is append-only and hash-chained, and corrections are superseding entries. Past state can be rebuilt from the history tables. No credential or secret appears in the ledger or in history.
- **Air-gap:** nothing reaches the internet implicitly. Package feeds have no default public endpoint. With no DB imported, no scan runs and the gap is reported.
- **Performance gates:**
  - Install to a live, visibly checking Home and Software in < 30 min.
  - At the scale anchor (hundreds of repositories, thousands of images), projected initial evaluation is ≤ 18 h, measured over ≥ 1 h after a 10-min warm-up.
  - Posture, the findings page (50 rows) and the artifact list each keep p95 ≤ 500 ms under that load.
  - At 10 % done, the Checking estimate is within ±25 % of the actual completion.
  - Any miss is a blocking finding. For the scale anchor, also evaluate the R11 fallback (a Go matcher sidecar).
- **Smart defaults (PROC2):** discovery mode, re-enumeration interval and worker count are configurable, but a default install needs no setup.

## Technical Decisions

- **Capabilities:** `evidence`, `inventory` (connectors, Syft, coverage), `scan`, `feeds` (Grype DB), `posture`, `tools`, `blob`. All connectors register in one collection, and the pipeline does not branch on ecosystem beyond the connector.
- **DB roles:** `armoury_owner` owns every schema and table and is used only by the migration Job and the maintenance CronJob. `armoury_app` owns nothing and has no UPDATE or DELETE grant on ledger or history tables.
- **Ledger:**
  - One append function, serialized by an advisory lock.
  - An entry is written in the same transaction as the data it records.
  - Partitioned by month on entry time.
  - Large content (SBOMs, scan output) is stored content-addressed in the object store.
- **History tables:**
  - Written only by a trigger, insert-only, and partitioned by month on `valid_to`. No `WITHOUT OVERLAPS`.
  - A new version is written only when the content changes.
  - Every table needs a history table or a "not evidence" marker; a coverage test enforces this.
  - The maintenance CronJob keeps partitions 3 months ahead.
- **Jobs:** `riverqueue` with transactional enqueue. Backoff starts at 1 min, doubles up to 1 h, with no retry limit. The SBOM worker pool defaults to the pod CPU limit, with a minimum of 2.
- **Credentials:** AES-256-GCM envelope encryption through `aws-lc-rs`, with one data key per credential, the record ID as AAD and a key ID for rotation. Credentials never appear in API responses, logs or argv; pass them through per-invocation env.
- **Tools:** pinned CLIs, checksum-verified, run through `tools`.
  - Images: `syft <ref> -o syft-json`.
  - Package archives are checksum-checked and unpacked safely, then run with `syft dir:<path>`; JAR files use `syft file:<path>`. An archive without a lock file gets a caveat.
  - Scanning: `grype sbom:<file> -o json --by-cve` with `GRYPE_DB_AUTO_UPDATE=false`.
  - DBs live in `<feeds-dir>/grype/<version>/`. Armoury never reads Grype's SQLite schema.
- **Artifact types:** `image`, `package` (`npm`, `pypi`, `maven`, `cargo`, `go`), `oci_artifact` (with its media type) and `filesystem`. Each artifact keeps its source: registry, package feed, CI scan or CI upload.
- **Findings and issues (settled):**
  - A finding is one match on one artifact (a "place"). Each scan replaces the findings of its artifact.
  - The key ID is Grype's `--by-cve` `vulnerability.id`. Armoury never chooses a key itself.
  - Aliases are the key ID plus `relatedVulnerabilities[].id`. They are stored in the sorted, GIN-indexed `scan.findings.aliases text[]` and looked up with `aliases @> ARRAY[id]`.
  - When the key changes, the old row is closed in history and the new row's aliases include the old key.
  - Severity and description come from the record Grype reports for the match. If that is Unknown or empty, use the first related record that has a value, and name it in `severity_source`.
  - Issues are finding groups keyed by key ID + purl@version. The `group` values are `critical`…`low`, `negligible` and `unrated`; the last two sort after `low` and are hidden at 0.
  - **Needs attention:** any place `untriaged` AND (KEV OR critical). It is computed on the server, and so are all other counts.
  - **Issue sentence:** in Epic 2 it comes only from the Grype DB record. The server cuts the description at the first `.`, `!` or `?` followed by whitespace or the end; otherwise it uses the whole description, trimming only the outer whitespace. Its label is "Vulnerability data · Grype DB · retrieved <date>", where the date is the `activated_at` of the DB used. With no description, no sentence is shown.
- **API:**
  - Paths follow `/api/v1/<plural-noun>` with snake_case JSON.
  - Lists use the `{items, page}` shape with cursor pagination, a `total` and group counts; no offset pagination.
  - Errors use the `{error:{code,message,details}}` envelope.
  - Every operation declares `x-armoury-role`.
  - Posture and artifact responses carry `provenance` (`sources[]`, `coverage`, `freshness`, `caveats[]`), and a contract test enforces it.
  - The locked enums appear in code and API; plain labels exist only in the UI catalogue.
- **Health endpoint:** reports ledger and history size and volume headroom.
  - Bundled Postgres: PVC size minus `pg_database_size`.
  - External Postgres: measured against a budget. With no budget it reports size only, with "headroom unknown".
  - The warning threshold is 80 % by default.

## UX & Interaction Patterns

- **Layout:** three-column master-detail, one density only. Lists use the pager "1–25 of N · page 1 of M", never infinite scroll.
- **Checking band:** an edge-to-edge `paper` band shown while backlog exists.
  - It has a determinate bar with "X of Y checked (Z%)", an estimate in words and "You can keep working…".
  - It is a polite `role="status"`, never a modal or spinner. Home polls about every 10 s, only while backlog exists.
  - Rows show step text for the two pipeline jobs: "Reading packages · step 1 of 2", "Checking for issues · step 2 of 2", "Waiting its turn". Skeletons appear only where data is missing.
- **Coverage-gap row:** "Not checked yet N" sits in place of the missing rows. It names the count and where, and ends with "Their issues are unknown, not absent." It is not dismissible and links to its cause.
- **Home:**
  - The freshness strip shows each source in plain words with its age and the technical term in `text-3`. A stale source turns amber, with an amber dot.
  - The uniformity claim sits under the Checked gauge: "All N pieces of software checked the same way — Syft vX · Grype vY", where N is the checked count. With more than one version, it names the versions and drops "All".
  - There is no data-quality reading on Home.
- **Severity:** a word plus a 4-bar marker, in text colour only, with no fills and no red. Negligible lights no bar (unlit bars in `slate-dot`). Not rated yet draws four empty bars with a 1px dashed `text-3` edge. Both words are in `text-3`.
- **Software (before Epic 3 and Epic 8):**
  - The list is not split into Deployed and Not deployed. Row line 2 shows the step text, the amber "As of HH:MM · host" of an unreachable connection, or the source host.
  - Rows have one right column, the issue count, and no data-quality grade.
  - Add software opens Settings → Connections and shows for admins only.
  - In the detail, provenance is shown inline ("Last checked", "How we know: Syft v… · Grype DB v…"). Info also shows Type and Source ("Registry · ghcr.io", "Package feed · npm").
  - Data quality reads "Not measured yet" in `text-3` until a score exists.
  - "Where it runs" reads "No cluster agent connected — where it runs is unknown".
  - The Issues, Packages and Audit trail tabs are standard rows with the pager: issue rows as on Home with the review chip; package rows name + version, line 2 type and purl; trail rows in plain words with actor and time.
  - A failed SBOM or scan shows its reason and retry status in place of the Issues cell, never zero issues.
- **Errors:**
  - A failure to start an action (Check again) shows an inline `clay-wash` error with Try again, never a toast.
  - An unreachable registry shows a `clay-wash` error band, and its Try again is the only lime action; Add software turns grey.
  - Affected rows read "As of HH:MM · registry" in amber. Nothing is removed. Its gap row reads "Can't be updated right now N" with "They show what we knew when we last reached <host>."
- **Roles:** controls for actions above the user's role are absent, not disabled. Check again and the error band's Try again need the analyst role, so auditors do not see them.
- **Narrow screens:** below 1024 px list and detail stack; on Home with nothing selected the detail column follows the list.

## Cross-Story Dependencies

- **Status:** 2.1–2.11 are done; 2.12 and 2.13 remain and validate the whole epic. The Home How to fix and Details tabs are still not drawn.
- **Deferred work aimed at the remaining stories:**
  - **2.12:**
    - prove the provider APIs against real registries (DW-81);
    - fix the re-enumeration delay caused by a hard-killed job (DW-93);
    - handle a listed repository that answers 404 and keeps its artifacts present (DW-94);
    - npm scope paging against real feeds (DW-97).
  - **2.13:**
    - ledger verification cost (DW-76);
    - enumeration reads one digest at a time (DW-84);
    - one SBOM run holds the whole SBOM in memory (DW-86);
    - `unsupported` jobs count in the backlog and estimate (DW-104);
    - issue reads compute every group on each request (DW-109).
  - **Epic 2 chart story:**
    - `existingSecret` values for bundled credentials and the upgrade-password test (DW-26, DW-33);
    - the pre-upgrade hook deadlock (DW-22).
  - **Daniel decides at Epic 2 end:**
    - evidence migrations 0004–0008 (DW-78);
    - a Cargo or Go version missing from its own SBOM (DW-100).
- **Later epics fill placeholders:**
  - Epic 3: Deployed / Not deployed, Where it runs, and the empty-Home agent action and one-liners (DW-107).
  - Epic 4: feed re-evaluation, KEV, OSV and CNA aliases (4.4), end-of-life (4.9) and Signed (4.10).
  - Epic 5: the order within groups, reviews and Review all.
  - Story 6.3: Exposure.
  - Epic 7: licences.
  - Epic 8: data quality, metrics and the partition-headroom metric.
  - Story 9.1: point-in-time reads.
  - Story 9.7: archive and drop.
  - The CI scan stories: how CI-submitted software is grouped and labelled in Software.
- **Reuse:** Epic 3 reuses the 2.12 script and adds the agent install step. The Epic 4 (R2) and Epic 6 (R1) load tests reuse the 2.13 fixtures.
