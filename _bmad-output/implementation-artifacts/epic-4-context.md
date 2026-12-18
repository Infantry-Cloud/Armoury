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
- **Fail closed:** download, validate (checksum and schema), then activate atomically. On failure the previous version stays active and the feed is reported stale with the reason. A bundle activates all its newer components in one transaction or none; a partial, corrupt, unsigned or untrusted bundle is rejected whole.
- **Air-gapped parity:** no outbound request on any schedule. Feeds, enrichment and end-of-life data arrive only by signed bundle.
- **Privacy:** by default no built-in public endpoint gets a package name, version or purl. OSV `ids` (default) fetches only finding-alias records; `fleet` (opt-in) skips purl prefixes in `control-plane.enrichment.osv.exclude`; `full` sends nothing about the fleet. The scope manifest follows the same rule.
- **Attribution:** every enrichment datum stores its source, source version or date, and retrieved_at. Disagreeing sources each keep their own label; none overwrites another. A later correction is a superseding version.
- **Evidence:** every feed version, enrichment snapshot, bundle import (with manifest digest), re-evaluation change, OSV-finding evaluation, trust-policy version, signature result, signing public key and checkpoint is appended to the ledger.
- **Honest degradation:** every answer-bearing response carries `provenance` (`sources[]`, `coverage`, per-feed `freshness`, `caveats[]`). A stale or failed feed adds a scoped caveat to `provenance.caveats[]` and the Home summary, so "good shape" is never claimed on old data. A never-loaded feed is a coverage-gap row, not an empty column.
- **Defaults (Helm values):** update and enrichment every 6 h; a daily feed (Grype DB, KEV, EPSS, CVE List, OSV) is stale after 48 h (connected), the active bundle after 7 days (air-gapped); OSV mode `ids`; checkpoints daily; trusted signers none (a default install verifies nothing and says so).
- **Planning gates** (an `architecture.md` amendment approved by the user before Build): 4.9 (source and licence, coverage of ecosystems/runtimes/OS releases, exact-identifier matching, staleness threshold); 4.10 (trust config and scope fleet-wide or per connection, result states and names, signature formats read, artifact types in scope, offline trusted-root delivery); 4.13 (how a finding records its source, OSV `affected[]` range evaluation per ecosystem, ranking, re-evaluation).
- **Shown only:** end-of-life and signature results create no issue, carry no severity colour and never count toward Needs attention.

## Technical Decisions

- **Ownership:** `feeds` owns the Grype DB (one directory per version, at least current and previous) and the bundle format and import (`feeds/bundle/`). `reeval` runs the delta. `enrichment` owns KEV, EPSS, CVE List v5, OSV and end-of-life data. `signing` (cosign) signs and verifies bundles and checkpoints. `inventory` runs `cosign verify` for artifact signatures (read-only; never signs). Every CLI runs through `tools`. Only `feeds`, `enrichment` and `signing` call built-in public endpoints.
- **Delta:** `grype db diff -o json <previous> <current>` gives changed packages; the package index selects SBOMs containing them; `scan`'s matcher re-matches that subset. Never read the Grype SQLite schema. Story 4.8 keeps the delta unless a full re-check finishes in 45 minutes or less, and records the choice in `architecture.md`.
- **History:** only a content change writes a history version. One run entry ("fleet evaluated against Grype DB vX") carries provenance for unaffected findings. Unmatched findings become resolved-by-feed. Overlapping runs coalesce to the newest DB; the backlog stays visible.
- **Alias joins at read time:** KEV, EPSS, CVE List and OSV join on any alias in `scan.findings.aliases`; OSV also on its own ID, `aliases` and `upstream`. Enrichment never changes a key ID. A new snapshot re-joins without re-matching SBOMs; end-of-life data re-joins packages via the package index, defaulting to "unknown", never "supported".
- **Issue sentence precedence:** CNA description from the `PUBLISHED` CVE List v5 record, then the Grype DB record, then the joining OSV record (`summary`, else `details`). The label names the source.
- **Offline bundle (done):** fixed-byte uncompressed tar of `manifest.json` (`format_version` 1; components `grype_db`, `kev`, `epss`, `cve_list`, `osv`), its compact Sigstore bundle (operator key, no tlog, no network), then `components/<name>/`. Readers refuse unknown formats, components and fields. A new component (end-of-life data, 4.9) extends the manifest and ships together with its reader and import comparison.
- **Bundle import (done):** `POST /api/v1/feed-bundles` (admin, streamed tar, ≤ 8 GiB, one at a time). Trusted keys come from `control-plane.feeds.bundle.trustedPublicKeys`, separate from checkpoint keys; the key is picked by the signature's hint. Each component is compared with the active one (Grype DB by `built`, KEV/EPSS by `published`, CVE List by final version, OSV per record by `modified`); none newer refuses with "This bundle is not newer than the active feeds". Activation reuses the online activation code and ledger entries plus `feed.bundle.imported`. Air-gapped, posture names the bundle age. Grype folders are an emptyDir, so a Pod restart needs the bundle imported again.
- **Checkpoints (done):** signed statement `armoury-ledger-checkpoint` v1 in the ledger and under `ledger/checkpoints/` in the object store, written once. Verification trusts only keys from outside the database (mounted signing Secret, chart-generated when not supplied, plus `control-plane.signing.previousPublicKeys`). Restores are recorded with `armoury ledger record-restore`.
- **Signature verification (4.10):** runs on discovery and on each trust-policy change, without a rescan. `cosign verify` with a configured public key or keyless identity (OIDC issuer and subject); registry credentials in per-invocation env, never argv. Air-gapped: key-based checks make no network call; keyless checks use an offline trusted root and the signature's own bundle, never Fulcio, Rekor or TUF. Whether the trusted root rides the feed bundle is open.
- **API:** `GET /api/v1/artifacts/{id}` adds per-package end-of-life status, date and source (source version and age in `provenance.sources`) and the signature result (state, signer, trust-policy version, cosign version, check time).

## UX & Interaction Patterns

- **Actively exploited:** clay text with a pulse icon in list rows (never dropped on truncation); a clay-wash pill with a grey "KEV" tag in detail. EPSS is never a rating, tag, column or hover; its raw value appears only in the technical-details block, which lists aliases, KEV, every CVSS with its source, EPSS and check time.
- **Freshness strip:** each source in plain words with the technical term small ("Exploited list KEV 6 Nov"). A stale source turns amber with its age in words and an amber dot. "Sources" opens Settings → Sources (version history, last success, last failure and reason). Air-gapped: the bundle age and an admin-only "Import bundle".
- **Software detail:** "Signed" reads "Yes" only for a verified trusted signer; other states in plain words; an unchecked artifact type says it is not checked, never "No"; signer and check time in technical details. The Packages cell carries one end-of-life line scoped to the data; the Packages tab shows each package's end-of-life date or "no end-of-life data", source small. Signature trust in Settings → Policy is admin-only; other roles see no edit controls.
- **OSV findings:** shown in Issues and Software with source OSV; in `ids` mode Settings → Sources says in plain words that no OSV findings are made.
- **Copy still to confirm with UX:** the stale caveat, the CNA, OSV and EPSS strip labels, the signature states, the end-of-life lines, whether end-of-life data appears on the Home strip, and the OSV finding source label.

## Cross-Story Dependencies

- 4.1–4.6, 4.11 and 4.12 are done; build the rest in the listed order (4.7, 4.8, 4.9, 4.10, then 4.13).
- 4.7 freshness rules cover every source, end-of-life data included, and the bundle age when air-gapped.
- 4.8 reuses the Story 2.13 scale-anchor fixtures as its own mise task outside `check`; it measures delta, enrichment re-join and bundle import. 4.9 and 4.13 append to its performance record or bound.
- 4.9 extends the bundle manifest and the 4.6 import, so the dataset activates with the other components.
- 4.13 needs `fleet` or `full` mode (connected or by bundle), must not duplicate a Grype finding for the same vulnerability and package, and a withdrawn OSV record removes its finding.
- Later epics: Epic 5 orders issues by KEV then raw EPSS; Story 8.3 adds the checkpoint metric; Story 9.4 adds `keyless` signing; Story 9.9 adds Rekor anchoring; Story 10.2 ships KMS-signed bundles whose public key goes in the 4.6 trusted-key list.
