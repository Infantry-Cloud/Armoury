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

- **One hour at the scale anchor:** feed-delta re-matching, enrichment and end-of-life re-joins, bundle imports and OSV-finding re-evaluation each finish within an hour. No image pulls, no SBOM regeneration.
- **Fail closed:** download, validate (checksum and schema), then activate atomically. On failure the previous version stays active and the source is reported stale with the reason. A bundle activates all its newer components in one transaction or none.
- **Air-gapped parity:** no outbound request on any schedule. Feeds, enrichment and end-of-life data arrive only by signed bundle.
- **Privacy:** by default no built-in public endpoint gets a package name, version or purl. OSV `ids` (default) asks only for the records of finding aliases; `fleet` (opt-in) skips purl prefixes in `control-plane.enrichment.osv.exclude`; `full` sends nothing about the fleet. The bundle scope manifest follows the same rule.
- **Attribution:** every enrichment datum stores its source, source version or date, and retrieved_at. Disagreeing sources each keep their own label. A later correction is a superseding version.
- **Evidence:** every feed version, enrichment snapshot, bundle import (manifest digest), re-evaluation change, OSV-finding evaluation, trust-policy version, signature result, signing public key and checkpoint is appended to the ledger.
- **Honest degradation:** answer-bearing responses carry `provenance` (`sources[]`, `coverage`, per-feed `freshness`, `caveats[]`). A stale or failed source adds a scoped caveat, and "good shape" is never claimed on old data. A never-loaded feed shows as a coverage-gap row.
- **Defaults (Helm values):** update and enrichment run every 6 h. A daily feed goes stale after 48 h (connected), the active bundle after 7 days (air-gapped). OSV mode is `ids`, checkpoints run daily, and there are no trusted signers by default (a default install verifies nothing and says so).
- **Planning gates** (an `architecture.md` amendment approved by the user before Build):
  - 4.9: source and licence, coverage (ecosystems, runtimes, OS releases), exact-identifier matching, staleness threshold.
  - 4.10: trust config (keys, keyless identities; fleet-wide or per connection), result states and names, signature formats read (cosign signatures, OCI referrers, attestations), artifact types in scope (package feeds?), trusted-root delivery and refresh.
  - 4.13: how a finding records its source, OSV `affected[]` range evaluation per ecosystem, ranking, re-evaluation.
- **Shown only:** end-of-life and signature results create no issue, carry no severity colour and never count toward Needs attention.

## Technical Decisions

- **Ownership:** `feeds` owns the Grype DB (one folder per version, at least current and previous) and the bundle (`feeds/bundle/`). `reeval` runs the delta. `enrichment` owns KEV, EPSS, CVE List v5, OSV and end-of-life data. `signing` (cosign) signs and verifies bundles and checkpoints. `inventory` runs `cosign verify` for artifact signatures (read-only, never signs). Every CLI runs through `tools`. Only `feeds`, `enrichment` and `signing` call built-in public endpoints.
- **Delta (measured, Story 4.8):** `grype db diff -o json` selects stored SBOMs through the package index, and `scan` re-matches the subset. Armoury never reads the Grype SQLite schema. The diff runs on a copy of the current DB, because Grype's diff writes to the DBs it opens. At the scale anchor a full re-check projected 4.8 h, so the delta stays. A 7-day delta still selected 93 % of the fleet and projected 4.3 h. NFR5 is therefore missed, a blocking finding whose fix goes through Correct Course (first option: narrower selection by ecosystem or distro). New re-join and re-evaluation work must not make this worse.
- **History:** only a content change writes a history version. One run entry ("fleet evaluated against Grype DB vX") gives unaffected findings their provenance. Unmatched findings become resolved-by-feed. Overlapping runs coalesce to the newest DB, and the backlog stays visible.
- **Alias joins at read time:** KEV, EPSS, CVE List and OSV join on any alias in `scan.findings.aliases`. OSV also joins on its own ID, `aliases` and `upstream`. Enrichment never changes a key ID. A new snapshot re-joins without re-matching SBOMs. End-of-life data re-joins packages through the package index and defaults to "unknown", never "supported".
- **Issue sentence precedence:** the CNA description from the `PUBLISHED` CVE List v5 record, then the Grype DB record, then the joining OSV record (`summary`, else `details`). The label names the source.
- **Offline bundle:** a fixed-byte uncompressed tar of `manifest.json` (`format_version` 1), its compact Sigstore bundle (operator key, no tlog, no network), then `components/<name>/`. Readers refuse any unknown format, component or field. A new component (end-of-life data, 4.9) extends the manifest and ships with its reader and its newer-than comparison in the import.
- **Bundle import:** `POST /api/v1/feed-bundles` (admin, streamed, ≤ 8 GiB, one at a time). Trusted keys come from `control-plane.feeds.bundle.trustedPublicKeys`, separate from checkpoint keys. The import compares each component with the active one and refuses with "This bundle is not newer than the active feeds" when none is newer. Activation reuses the online code and ledger entries plus `feed.bundle.imported`. Grype folders are an emptyDir, so after a Pod restart the bundle must be imported again.
- **Checkpoints:** the signed statement `armoury-ledger-checkpoint` v1 is kept in the ledger and, write-once, under `ledger/checkpoints/` in the object store. Verification trusts only keys from outside the database: the chart-generated or supplied signing Secret plus `control-plane.signing.previousPublicKeys`. Restores are recorded with `armoury ledger record-restore`.
- **Signature verification (4.10):** runs on discovery and on each trust-policy change, without a rescan. It uses `cosign verify` with a public key or a keyless identity (OIDC issuer and subject). Registry credentials go in per-invocation env, never argv. Air-gapped, key-based checks make no network call, and keyless checks use an offline trusted root plus the signature's own bundle, never Fulcio, Rekor or TUF. Whether the trusted root rides the feed bundle is open.
- **API:** `GET /api/v1/artifacts/{id}` adds per-package end-of-life status, date and source (source version and age in `provenance.sources`). It also adds the signature result: state, signer, trust-policy version, cosign version and check time.

## UX & Interaction Patterns

- **Actively exploited:** list rows use clay text with a pulse icon; detail uses a clay-wash pill with a grey "KEV" tag. EPSS is never a rating, tag, column or hover. Its raw value appears only in the technical-details block, which lists aliases, KEV, every CVSS with its source, EPSS and check time.
- **Freshness strip:** each source is named in plain words with the technical term small. A stale source turns amber, with its age in words and an amber dot. "Sources" opens Settings → Sources (version history, last success, last failure and reason). Air-gapped, the strip shows the bundle age and an admin-only "Import bundle".
- **Software detail:**
  - "Signed" reads "Yes" only for a verified trusted signer; other states are in plain words. An artifact type that is not checked says so, never "No". The signer and check time go in technical details.
  - The Packages cell has one end-of-life line scoped to the data. The Packages tab shows each package's end-of-life date or "no end-of-life data", with the source small.
- **Settings → Policy:** signature trust is admin-only; other roles see no edit controls.
- **OSV findings:** shown in Issues and Software with source OSV. In `ids` mode, Settings → Sources says in plain words that no OSV findings are made.
- **Copy still to confirm with UX:** the signature states, the end-of-life lines other than "No package is past its end of life.", the Signature policy panel and end-of-life source in Settings, whether end-of-life data appears on the Home strip, and the OSV finding source label.

## Cross-Story Dependencies

- 4.1–4.8, 4.11 and 4.12 are done. The remaining order is 4.9, 4.10, then 4.13.
- 4.9 extends the bundle manifest and the 4.6 import, so the dataset activates with the other components. It follows the 4.7 freshness rules, and its re-join result goes into the Story 4.8 performance record (`mise run perf:reeval`, outside `check`).
- 4.13 needs `fleet` or `full` mode (connected or by bundle). It must not duplicate a Grype finding for the same vulnerability and package, and a withdrawn OSV record removes its finding. Its evaluation is held to the same one-hour bound.
- Later epics: Epic 5 orders issues KEV first, then by raw EPSS. Story 8.3 adds the checkpoint metric, Story 9.4 adds `keyless` signing and Story 9.9 adds Rekor anchoring. Story 10.2 ships KMS-signed bundles whose public key goes in the 4.6 trusted-key list.
