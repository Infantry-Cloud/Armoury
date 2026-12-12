# Epic 4 Context: Fresh, enriched findings, connected or air-gapped

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Keep findings current and explainable without rescans. When the vulnerability database or an enrichment feed updates, online or through a signed offline bundle, stored SBOMs are re-evaluated within one hour, and every finding carries KEV, EPSS, CNA and OSV data, each with its source and retrieval time. Issues stay grouped by severity (Epic 5 sets the order inside each group); from this epic on they show enrichment: the Actively exploited marker and the technical details. The epic adds end-of-life data for packages and signature checks against trusted signers, both connected and air-gapped, and seals the evidence ledger with signed checkpoints so that a database administrator who rewrites the ledger or removes its newest entries is detected.

## Stories

- Story 4.1: Scheduled vulnerability database updates with versioned history
- Story 4.2: Feed-delta re-evaluation of stored SBOMs
- Story 4.3: KEV and EPSS enrichment with source attribution
- Story 4.4: OSV and CNA record enrichment
- Story 4.5: Offline feed bundle format and creation
- Story 4.11: Signed ledger checkpoints (built directly after 4.5)
- Story 4.6: Import an offline bundle into an air-gapped instance
- Story 4.7: Honest feed staleness across Home and Issues
- Story 4.8: Prove one-hour re-evaluation at the scale anchor
- Story 4.9: End-of-life data for packages
- Story 4.10: Verify artifact signatures against trusted signers

## Requirements & Constraints

- **One hour at the scale anchor** for feed-delta re-matching, enrichment re-joins, end-of-life re-joins and bundle imports. No image pulls, no SBOM regeneration, no whole-fleet rerun by default.
- **Fail closed:** download, validate (checksum and schema), then activate atomically. On failure the previous version stays active, the feed is reported stale with the reason, and nothing is partially applied. A bundle activates all its components together or none.
- **Air-gapped parity:** no outbound request on any schedule. Feeds, enrichment, end-of-life data (and possibly the Sigstore trusted root) arrive only by signed bundle. A bundle not newer than the active feeds is refused ("This bundle is not newer than the active feeds").
- **Attribution:** every enrichment datum stores source, source version or date, and retrieved_at. Disagreeing sources (for example CNA CVSS and Grype severity) each keep their own label; none overwrites another. A later correction is a superseding version.
- **Evidence:** every feed version, enrichment snapshot, bundle import (with manifest digest), re-evaluation change, trust-policy version, signature result and signing public key is appended to the ledger.
- **Honest degradation:** stale or failed feeds add scoped caveats to `provenance.caveats[]` and the Home summary; "good shape" is never claimed on old data. A never-loaded feed is a coverage-gap row.
- **Helm values with smart defaults:** update and enrichment schedules every 6 h; stale after 48 h per daily feed (connected) or 7 days per bundle (air-gapped); OSV fleet-scoped (full mirror optional); checkpoints daily; trusted signers none (a default install verifies nothing and says so).
- **Planning gates** (an `architecture.md` amendment the user approves before Build):
  - 4.5: bundle format (manifest, contents, versioning, signature scheme) — recorded 2026-12-12 (Offline feed bundles).
  - 4.11: how a restore is recorded, where the newest checkpoint lives outside the database, which keys are trusted after rotation.
  - 4.9: end-of-life source, licence, coverage, matching rule (exact identifiers only), staleness threshold.
  - 4.10: trust configuration (fleet-wide or per connection), result states, signature formats, artifact types, trusted-root delivery.
  - 4.4's description precedence is already decided (see below).
- **Shown only:** end-of-life and signature results create no issue, carry no severity colour and never count toward Needs attention.

## Technical Decisions

- **Module ownership:** `feeds` downloads and activates the Grype DB, each version in `<feeds-dir>/grype/<version>/` (at least current and previous). `reeval` runs the delta. `enrichment` owns KEV, EPSS, CVE List v5, OSV and end-of-life data. `signing` is created in 4.5 (cosign pinned in the image, checksum-verified); 4.11 uses it for checkpoints, 9.4 extends it. `inventory` runs `cosign verify` for customer artifacts and never signs. Every tool runs through `tools`.
- **Delta:** `grype db diff -o json <previous> <current>` gives changed packages; the package index selects the stored SBOMs containing them; `scan`'s Grype matcher re-matches that subset. Never read the Grype SQLite schema. An equivalence test proves delta and full rescan give identical findings. Full re-check is the fallback, chosen in 4.8 only if it finishes in ≤ 45 min.
- **History:** only content changes write history versions. Each re-evaluation writes one run entry ("fleet evaluated against Grype DB vX"); unaffected findings read provenance from it. Findings no longer matched are resolved-by-feed with the resolving version. Concurrent runs coalesce to the newest DB, and the backlog stays visible.
- **Alias joins:** KEV, EPSS, CVE List and OSV join on any alias in `scan.findings.aliases` (`aliases @> ARRAY[id]`). OSV also joins on its ID, `aliases` and `upstream` IDs. Enrichment never changes a finding's key ID.
- **Issue sentence precedence (from 4.4):** first source with a description wins: (1) the CNA container of the CVE List v5 record (English `descriptions[]`; key ID's record, else another CVE alias; `PUBLISHED` only); (2) the Grype DB record; (3) the joining OSV record (`summary`, else `details`). Same first-sentence cut as today. The label names the source ("CVE record · CVE List", "Vulnerability data · Grype DB", "Open source advisory · OSV") with the snapshot `retrieved_at` or Grype DB `activated_at`. Technical details list Grype DB CVSS, CNA CVSS and OSV severity, each with its own label.
- **Re-join:** a new snapshot re-joins to findings (or, for end-of-life, to packages via the package index) without re-matching SBOMs. End-of-life status defaults to "unknown", never "supported".
- **Outbound boundary:** only `feeds`, `enrichment` and `signing` call built-in public endpoints, each with an offline-bundle equivalent and off when air-gapped. Registry reads for signatures use the connection's read-only credentials in per-invocation env, never argv.
- **Bundle (`armoury bundle create`):** one archive with the Grype DB, KEV, EPSS, OSV and CNA snapshots (later end-of-life data); the manifest lists each component's source, version, retrieved_at and checksum and is cosign-signed with the operator key; any tampered byte fails verification. CVE List v5 travels as daily deltas against a named base. Fleet-scoped OSV needs a scope manifest from `armoury bundle scope` (CVE IDs and package coordinates only). The format is decided (`architecture.md` → Offline feed bundles, 2026-12-12): an uncompressed tar with `manifest.json` (`format_version` 1, components `grype_db`, `kev`, `epss`, `cve_list`, `osv`, each with `files[]` and `sha256:` checksums), its cosign Sigstore bundle `manifest.json.sigstore.json` (key mode, no transparency log) and `components/<name>/` files; `armoury bundle verify` checks it offline. Import (4.6) applies the Grype DB via `grype db import` and verifies against trusted public keys in chart values; that list will also carry the KMS public key of Armoury-published bundles (Story 10.2).
- **Checkpoints:** a ledger entry with head hash, entry count and time range, signed with the operator Secret key (generated on first start if none). The same checkpoint is written outside the database, never overwritten. Verification checks every signature, matches each checkpoint to the chain, and trusts only public keys read from outside the database. A signing failure keeps the previous checkpoint, raises a health signal and retries; no unsigned checkpoint is written. The private key never appears in the database, API responses or logs.
- **API:** every answer-bearing response carries `provenance` (`sources[]`, `freshness`, `caveats[]`). `GET /api/v1/artifacts/{id}` adds per-package end-of-life data and the signature result (state, signer, policy version, cosign version, check time). `GET /api/v1/evidence/verification` names the latest checkpoint and the count of newer uncovered entries.

## UX & Interaction Patterns

- **Actively exploited (KEV):** list rows show clay text with a pulse icon, never dropped on truncation; detail views a clay-wash pill plus grey "KEV" tag. EPSS is never a rating, tag, column or hover; its raw value appears only in the technical-details block.
- **Technical-details block:** mono; vulnerability ID and aliases, KEV, CVSS, EPSS, every source and the check time.
- **Freshness strip:** each source in plain words with the technical term small ("Exploited list KEV 6 Nov"); a stale source turns amber with age in words and an amber dot; "Sources" opens `/settings/sources` (version history, last success, last failure with reason, bundle import, end-of-life source). Air-gapped: bundle age and an admin "Import bundle" action.
- **Inline provenance:** "Last checked", "How we know: Syft v… · Grype DB vX · checked N min ago", and "Answered N min ago" on Exposure.
- **Software detail:** the Info "Signed" row reads "Yes" only for a verified trusted signature; other states in plain words with no severity colour; an unchecked type says it is not checked, never "No". The Packages cell carries one end-of-life line ("No package is past its end of life." only when all are covered and none past); the Packages tab shows each package's end-of-life date or "no end-of-life data", source small.
- **Settings → Policy:** signature trust is admin-edit only; other roles see it read-only with edit controls absent.
- **Copy still to confirm with UX:** stale caveat wording, CNA/OSV/EPSS strip labels, signature state words, end-of-life lines, and whether end-of-life appears on the Home strip.

## Cross-Story Dependencies

- 4.1 → 4.2: the delta needs current and previous DB versions.
- 4.5 → 4.11, 4.6, 4.10: 4.5 creates `signing` and adds cosign; 4.11 follows directly.
- 4.6 re-runs 4.2 and 4.3 (and 4.4/4.9 re-joins) exactly as online updates do; 4.9 extends the 4.5 manifest and 4.6 import.
- 4.7 freshness rules apply to every source, including end-of-life (4.9).
- 4.8 reuses the Story 2.13 scale-anchor fixtures and records the delta-vs-full-recheck choice in `architecture.md`.
- Later epics: Epic 5 ranking uses KEV and raw EPSS; Story 8.3 adds the checkpoint health metric; Story 9.4 adds `keyless` signing; Story 9.9 anchors checkpoints in Rekor; Story 10.2 publishes KMS-signed bundles.
