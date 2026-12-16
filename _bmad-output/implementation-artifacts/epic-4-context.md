# Epic 4 Context: Fresh, enriched findings, connected or air-gapped

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Keep findings current and explainable without rescans. When the vulnerability database or an enrichment feed updates, online or through a signed offline bundle, stored SBOMs are re-evaluated within one hour. Every finding carries KEV, EPSS, CNA and OSV data, each with its source and retrieval time. By default no package name leaves the instance for a public endpoint, and OSV can add findings for vulnerabilities that Grype misses. Packages get attributed end-of-life data, and registry artifacts are checked against trusted signers, both connected and air-gapped. Signed checkpoints seal the evidence ledger, so a database administrator who rewrites it or removes its newest entries is detected.

## Stories

- Story 4.1: Scheduled vulnerability database updates with versioned history
- Story 4.2: Feed-delta re-evaluation of stored SBOMs
- Story 4.3: KEV and EPSS enrichment with source attribution
- Story 4.4: OSV and CNA record enrichment
- Story 4.5: Offline feed bundle format and creation
- Story 4.11: Signed ledger checkpoints
- Story 4.12: OSV without package names by default
- Story 4.6: Import an offline bundle into an air-gapped instance
- Story 4.7: Honest feed staleness across Home and Issues
- Story 4.8: Prove one-hour re-evaluation at the scale anchor
- Story 4.9: End-of-life data for packages
- Story 4.10: Verify artifact signatures against trusted signers
- Story 4.13: OSV findings for vulnerabilities that Grype misses

## Requirements & Constraints

- **One hour at the scale anchor:** feed-delta re-matching, enrichment and end-of-life re-joins, bundle imports and OSV-finding re-evaluation all finish within an hour. No image pulls, no SBOM regeneration.
- **Fail closed:** download, validate (checksum and schema), then activate atomically. On failure the previous version stays active and the feed is reported stale with the reason. A bundle activates all its components together or none; a partial, corrupt, unsigned or untrusted bundle is rejected whole. A bundle not newer than the active feeds is refused ("This bundle is not newer than the active feeds").
- **Air-gapped parity:** no outbound request on any schedule. Feeds, enrichment and end-of-life data arrive only by signed bundle.
- **Privacy:** by default no built-in public endpoint gets a package name, version or purl. OSV mode `ids` (the new default, also after an upgrade from the old `fleet` default) fetches only the records of finding aliases (`GET /v1/vulns/{id}`). `fleet` is opt-in and skips packages matching `control-plane.enrichment.osv.exclude` (purl prefixes `pkg:<type>/...`; a bad entry is refused at startup; the log gives only the count left out). `full` sends nothing about the fleet. The scope manifest follows the same rule and never names the exclusion list. Tests against the OSV stub prove no leak.
- **Attribution:** every enrichment datum stores its source, source version or date, and retrieved_at. Disagreeing sources each keep their own label; none overwrites another. A later correction is a superseding version.
- **Evidence:** every feed version, enrichment snapshot, bundle import (with manifest digest), re-evaluation change, OSV-finding evaluation, trust-policy version, signature result, signing public key and checkpoint is appended to the ledger.
- **Honest degradation:** a stale or failed feed adds a scoped caveat to `provenance.caveats[]` and the Home summary, so "good shape" is never claimed on old data. A never-loaded feed is a coverage-gap row.
- **Defaults (Helm values):** update and enrichment every 6 h; a daily feed is stale after 48 h (connected), a bundle after 7 days (air-gapped); OSV mode `ids`; checkpoints daily; trusted signers none (a default install verifies nothing and says so).
- **Planning gates** (an `architecture.md` amendment approved by the user before Build): 4.9 (source, licence, coverage, exact-identifier matching, staleness threshold); 4.10 (trust scope, result states, signature formats, artifact types, trusted-root delivery); 4.13 (finding source, OSV `affected[]` range evaluation per ecosystem, ranking, re-evaluation).
- **Shown only:** end-of-life and signature results create no issue, carry no severity colour and never count toward Needs attention.

## Technical Decisions

- **Ownership:** `feeds` owns the Grype DB (one directory per version, at least current and previous) and the bundle format (`feeds/bundle/`). `reeval` runs the delta. `enrichment` owns KEV, EPSS, CVE List v5, OSV and end-of-life data. `signing` (cosign) signs bundles and checkpoints. `inventory` runs `cosign verify` for artifact signatures. Every CLI runs through `tools`. Only `feeds`, `enrichment` and `signing` call built-in public endpoints.
- **Delta:** `grype db diff -o json <previous> <current>` gives changed packages; the package index selects SBOMs containing them; `scan`'s matcher re-matches that subset. Never read the Grype SQLite schema. Story 4.8 keeps the delta unless a full re-check finishes in 45 minutes or less, and records the choice in `architecture.md`.
- **History:** only a content change writes a history version. One run entry ("fleet evaluated against Grype DB vX") carries provenance for unaffected findings. Unmatched findings become resolved-by-feed with the resolving version. Overlapping runs coalesce to the newest DB and the backlog stays visible.
- **Alias joins:** KEV, EPSS, CVE List and OSV join on any alias in `scan.findings.aliases`; OSV also joins on its own ID, `aliases` and `upstream`. Enrichment never changes a key ID. A new snapshot re-joins without re-matching SBOMs; end-of-life data re-joins packages via the package index, defaulting to "unknown", never "supported".
- **Issue sentence precedence:** CNA description from the `PUBLISHED` CVE List v5 record, then the Grype DB record, then the joining OSV record (`summary`, else `details`). The label names the source that gave it.
- **Offline bundle:** an uncompressed tar with fixed header bytes: `manifest.json` (`format_version` 1; components `grype_db`, `kev`, `epss`, `cve_list`, `osv` with mode `ids`/`fleet`/`full`), a compact Sigstore bundle `manifest.json.sigstore.json` (operator key, no tlog, no network), then `components/<name>/`. Readers refuse unknown formats, components and fields. In `ids` mode the OSV component is a zip of the scope IDs' records and the scope's `packages[]` is empty. Commands: `armoury bundle scope|create|verify`. A new component (end-of-life data) ships with its reader. The 4.6 import trusts the public keys listed in chart values and records the manifest digest.
- **Checkpoints (done):** signed statement `armoury-ledger-checkpoint` v1 in the ledger and in the object store under `ledger/checkpoints/`, written once, never replaced. Trusted keys come from outside the database: the mounted signing Secret (chart-generated if not supplied) plus `control-plane.signing.previousPublicKeys`. A restore is recorded with `armoury ledger record-restore`. The private key never appears in the database, API responses or logs.
- **Signature verification:** runs on discovery and on each policy change, without a rescan. Registry credentials go in per-invocation env, never argv. Air-gapped: key-based checks make no network call; keyless checks use an offline trusted root, never Fulcio, Rekor or TUF.
- **API:** `GET /api/v1/artifacts/{id}` adds per-package end-of-life data and the signature result (state, signer, policy version, cosign version, check time). `GET /api/v1/evidence/verification` names the latest checkpoint and the uncovered entry count.

## UX & Interaction Patterns

- **Actively exploited:** clay text with a pulse icon in list rows (never dropped when a row truncates); a clay-wash pill with a grey "KEV" tag in detail. EPSS is never a rating, tag, column or hover; its raw value appears only in the technical-details block, which lists aliases, KEV, every CVSS with its source, EPSS and check time.
- **Freshness strip:** each source in plain words with the technical term small ("Exploited list KEV 6 Nov"). A stale source turns amber with its age in words and an amber dot. "Sources" opens Settings → Sources (version history, last success, last failure and reason). Air-gapped: the bundle age and an admin-only "Import bundle".
- **Software detail:** "Signed" reads "Yes" only for a verified trusted signer; an unchecked type says it is not checked, never "No". The Packages cell has one end-of-life line scoped to the data. Signature trust in Settings → Policy is admin-only; other roles see no edit controls.
- **OSV findings:** shown in Issues and Software with source OSV; in `ids` mode Settings → Sources says in plain words that no OSV findings are made.
- **Copy still to confirm with UX:** the stale caveat, the CNA, OSV and EPSS strip labels, the signature states, the end-of-life lines, whether end-of-life data appears on the Home strip, and the OSV finding source label.

## Cross-Story Dependencies

- 4.1 to 4.5 and 4.11 are done; build the rest in the listed order (4.12 before 4.6; 4.13 last).
- 4.12 changes the OSV default, the scope export and bundle `ids` mode before 4.6 builds the import reader.
- 4.6 re-runs the 4.2 delta and the 4.3/4.4 re-joins exactly as online updates do. 4.9 extends the bundle manifest and the 4.6 import.
- 4.7 freshness rules cover every source, end-of-life data included. 4.8 reuses the Story 2.13 scale-anchor fixtures; 4.9 and 4.13 append to its performance record or bound.
- 4.13 needs `fleet` or `full` mode (connected or by bundle) and must not duplicate a Grype finding for the same vulnerability and package.
- Later epics: Epic 5 orders issues by KEV then raw EPSS; Story 8.3 adds the checkpoint metric; Story 9.4 adds `keyless` signing; Story 9.9 adds Rekor anchoring; Story 10.2 publishes KMS-signed bundles in `ids` or `fleet` mode.
