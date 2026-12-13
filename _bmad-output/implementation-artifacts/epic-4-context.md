# Epic 4 Context: Fresh, enriched findings, connected or air-gapped

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Keep findings current and explainable without rescans. When the vulnerability database or an enrichment feed updates, online or through a signed offline bundle, stored SBOMs are re-evaluated within one hour. Every finding carries KEV, EPSS, CNA and OSV data, each with its source and retrieval time. By default no package name leaves the instance for a public endpoint, and OSV can add findings that Grype misses. Packages get attributed end-of-life data, and registry artifacts are checked against trusted signers, both connected and air-gapped. Signed checkpoints seal the evidence ledger, so a database administrator who rewrites it or removes its newest entries is detected.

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

- **One hour at the scale anchor:** feed-delta re-matching, enrichment and end-of-life re-joins, bundle imports and OSV-finding re-evaluation all finish within an hour. No image pulls, no SBOM regeneration, no whole-fleet rerun by default.
- **Fail closed:** download, validate (checksum and schema), then activate atomically. On failure the previous version stays active and the feed is reported stale with the reason. A bundle activates all its components together or none. A bundle that is not newer than the active feeds is refused ("This bundle is not newer than the active feeds").
- **Air-gapped parity:** no outbound request on any schedule. Feeds, enrichment and end-of-life data arrive only by signed bundle.
- **Privacy (from 4.12):** by default a public endpoint gets no package name, version or purl. OSV mode `ids` (default) asks only for the records of finding aliases. `fleet` is opt-in and honours `control-plane.enrichment.osv.exclude` (purl prefixes; a bad entry is refused at startup; only the count left out is logged, never names). `full` sends nothing about the fleet. The scope manifest follows the same rule. Tests prove no request leaks a package name.
- **Attribution:** every enrichment datum stores its source, source version or date, and retrieved_at. When sources disagree (for example CNA CVSS and Grype severity), each value keeps its own label and none overwrites another. A later correction is a superseding version.
- **Evidence:** every feed version, enrichment snapshot, bundle import (with the manifest digest), re-evaluation change, trust-policy version, signature result and signing public key is appended to the ledger.
- **Honest degradation:** a stale or failed feed adds a scoped caveat to `provenance.caveats[]` and to the Home summary, so "good shape" is never claimed on old data. A feed that was never loaded is a coverage-gap row.
- **Defaults (Helm values, PROC2):** update and enrichment run every 6 h. A daily feed is stale after 48 h (connected) and a bundle after 7 days (air-gapped). OSV mode is `ids`. Checkpoints are daily. Trusted signers: none, so a default install verifies nothing and says so.
- **Planning gates** (an `architecture.md` amendment that the user approves before Build): 4.11 (how a restore is recorded, where the newest checkpoint is kept outside the database, which keys are trusted after rotation); 4.9 (source, licence, coverage, exact-identifier matching, staleness threshold); 4.10 (trust scope, result states, signature formats, artifact types, delivery of the trusted root); 4.13 (finding source, OSV range evaluation per ecosystem, ranking, re-evaluation).
- **Shown only:** end-of-life and signature results create no issue, carry no severity colour and never count toward Needs attention.

## Technical Decisions

- **Ownership:** `feeds` owns the Grype DB (each version in `<feeds-dir>/grype/<version>/`, at least current and previous) and the bundle format (`feeds/bundle/`). `reeval` runs the delta. `enrichment` owns KEV, EPSS, CVE List v5, OSV and end-of-life data. `signing` (cosign, from 4.5) signs bundles and checkpoints. `inventory` runs `cosign verify` and never signs. Every CLI runs through `tools`. Only `feeds`, `enrichment` and `signing` call built-in public endpoints.
- **Delta:** `grype db diff -o json <previous> <current>` gives the changed packages. The package index selects the SBOMs that contain them, and `scan`'s matcher re-matches that subset. Never read the Grype SQLite schema. In 4.8, choose a full re-check only if it finishes in 45 minutes or less; record the choice in `architecture.md`.
- **History:** only a content change writes a history version. One run entry ("fleet evaluated against Grype DB vX") carries the provenance of unaffected findings. Findings no longer matched become resolved-by-feed with the resolving version. Overlapping runs coalesce to the newest DB, and the backlog stays visible.
- **Alias joins:** KEV, EPSS, CVE List and OSV join on any alias in `scan.findings.aliases`; OSV also joins on its own ID and its `aliases` and `upstream` IDs. Enrichment never changes a key ID. A new snapshot re-joins without re-matching SBOMs; for end-of-life data it re-joins packages through the package index, and the default status is "unknown", never "supported".
- **Issue sentence precedence:** (1) the CNA description from the CVE List v5 record (`PUBLISHED` only); (2) the Grype DB record; (3) the joining OSV record (`summary`, else `details`). The label names the source that gave the sentence.
- **Offline bundle (decided):** an uncompressed tar with fixed bytes: `manifest.json` (`format_version` 1; components `grype_db`, `kev`, `epss`, `cve_list`, `osv` with mode `ids`/`fleet`/`full`), a compact Sigstore bundle `manifest.json.sigstore.json` (operator key, no tlog, no network), then `components/<name>/`. A reader refuses unknown formats, components and fields. CVE List travels as deltas from the scope's base. `armoury bundle scope|create|verify`. A new component (end-of-life data) ships together with its reader. The 4.6 import trusts the public keys listed in chart values.
- **Checkpoints:** a ledger entry with the head hash, entry count and time range, signed with the operator key (generated into a named Secret on first start if none is supplied). The same checkpoint is also written outside the database and never overwritten. Verification checks every signature against keys read from outside the database and detects a rewrite or a removed tail. A signing failure keeps the previous checkpoint, raises a health signal and retries. The private key never appears in the database, in API responses or in logs.
- **Signature verification:** runs on discovery and on each policy change, without a rescan. Registry credentials go in per-invocation env, never argv. Air-gapped: key-based checks make no network call; keyless checks use an offline trusted root, with no call to Fulcio, Rekor or TUF.
- **API:** `GET /api/v1/artifacts/{id}` adds end-of-life data per package and the signature result (state, signer, policy version, cosign version, check time). `GET /api/v1/evidence/verification` names the latest checkpoint and the count of newer entries that no checkpoint covers.

## UX & Interaction Patterns

- **Actively exploited:** clay text with a pulse icon in list rows (never dropped when a row truncates); a clay-wash pill and a grey "KEV" tag in detail. EPSS is never a rating, tag, column or hover; its raw value appears only in the technical-details block, which lists the aliases, KEV, every CVSS with its source, EPSS and the check time.
- **Freshness strip:** each source in plain words with the technical term small ("Exploited list KEV 6 Nov"). A stale source turns amber with its age in words, an amber dot and a clock. "Sources" opens `/settings/sources` (version history, last success, last failure and reason, bundle import). Air-gapped: the bundle age and an admin-only "Import bundle".
- **Software detail:** "Signed" reads "Yes" only for a verified trusted signer. An unchecked type says that it is not checked, never "No". The Packages cell has one end-of-life line, scoped to the data. In Settings → Policy, signature trust is admin-only; other roles see no edit controls.
- **Copy still to confirm with UX:** the stale caveat, the CNA, OSV and EPSS strip labels, the signature states, the end-of-life lines and whether end-of-life data appears on the Home strip, and the source label of an OSV finding.

## Cross-Story Dependencies

- 4.1 to 4.5 are done; build the rest in the listed order.
- 4.5 created `signing` and the bundle; 4.11 uses `signing`. 4.12 changes the scope export and OSV mode before 4.6 builds the import reader.
- 4.6 re-runs the 4.2 delta and the 4.3 and 4.4 re-joins exactly as online updates do. 4.9 extends the bundle manifest and the 4.6 import.
- The 4.7 freshness rules cover every source, end-of-life data included. 4.8 reuses the Story 2.13 scale-anchor fixtures. 4.13 needs `fleet` or `full` mode; it makes no OSV findings in `ids` mode.
- Later epics: Epic 5 ranks by KEV and raw EPSS; Story 8.3 adds the checkpoint metric; Story 9.4 adds `keyless`; Story 9.9 adds Rekor anchoring; Story 10.2 publishes KMS-signed bundles.
