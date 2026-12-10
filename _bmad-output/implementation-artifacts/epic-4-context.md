# Epic 4 Context: Fresh, enriched findings, connected or air-gapped

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Keep findings current and explainable without rescans. When the vulnerability database or an enrichment feed updates, either online or through a signed offline bundle, stored SBOMs are re-evaluated within one hour. Every finding then carries KEV, EPSS, CNA and OSV data, each with its source and retrieval time. Issues stay grouped by severity (Epic 5 sets the order inside each group). From this epic on, issues show enrichment: the Actively exploited marker and the technical details. The epic also adds end-of-life data for packages and signature checks against trusted signers, both in connected and air-gapped mode. It seals the evidence ledger with signed checkpoints, so a database administrator who rewrites the ledger or removes its newest entries is detected.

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

- **Re-evaluation within 1 hour at the scale anchor:** this applies to feed-delta re-matching, enrichment re-joins, end-of-life re-joins and bundle imports. No image pulls, no SBOM regeneration, no whole-fleet rerun by default.
- **Fail closed:** download, validate (checksum and schema) and only then activate atomically. On any failure the previous version stays active, the feed is reported stale with the reason, and nothing is ever partially applied. A bundle activates all of its components together or none of them.
- **Air-gapped parity:** air-gapped mode makes no outbound request on any schedule. Feeds, enrichment, end-of-life data and (possibly) the Sigstore trusted root arrive only by signed bundle. A bundle that is not newer than the active feeds is refused.
- **Attribution:** every enrichment datum stores its source, source version or date, and retrieved_at. When sources disagree (for example CNA CVSS against Grype severity), each value is shown with its own label and none overwrites another. A later correction is stored as a superseding version.
- **Evidence:** every feed version, enrichment snapshot, bundle import (with its manifest digest), re-evaluation change, trust-policy version, signature check and signing public key is appended to the ledger.
- **Honest degradation:** stale or failed feeds add scoped caveats to `provenance.caveats[]` and the Home summary, and "good shape" is never claimed on old data. A feed that was never loaded is a coverage-gap row.
- **Configuration through Helm values, with smart defaults:** update and enrichment schedules every 6 h; staleness after 48 h per daily feed in connected mode and after 7 days for a bundle in air-gapped mode; OSV mode fleet-scoped (full mirror optional); checkpoint interval daily; trusted signers none.
- **Planning gates:** each needs an `architecture.md` amendment that the user approves before implementation:
  - 4.4: description precedence among the Grype DB, CNA and OSV records.
  - 4.5: bundle format (manifest, contents, versioning, signature scheme).
  - 4.11: how a restore is recorded, where the newest checkpoint is kept outside the database, and which keys are trusted after rotation.
  - 4.9: end-of-life source, licence, coverage, matching rule and staleness threshold.
  - 4.10: trust configuration, result states, signature formats, artifact types and trusted-root delivery.
- **Shown only:** end-of-life and signature results create no issue, have no severity colour and do not count toward Needs attention.

## Technical Decisions

- **Module ownership:**
  - `feeds` downloads and activates the Grype DB, keeping each version in its own directory (`<feeds-dir>/grype/<version>/`, at least the current and previous versions).
  - `reeval` runs the feed delta.
  - `enrichment` handles KEV, EPSS, CVE List v5, OSV and end-of-life data.
  - `signing` is created in 4.5, with cosign pinned in the image and verified against its checksum. 4.11 uses it for checkpoints and 9.4 extends it.
  - `inventory` runs `cosign verify` for customer artifacts and never signs anything.
  - Every tool runs through `tools`.
- **Delta:** `grype db diff -o json <previous> <current>` gives the changed packages. The package index selects the stored SBOMs that contain them, and `scan`'s Grype matcher re-matches that subset. Armoury never reads the Grype SQLite schema. An equivalence test must show that delta re-evaluation and a full rescan give identical findings. The full re-check is a fallback, chosen in 4.8 only if it finishes in 45 minutes or less.
- **History:** only content changes write history versions. Each re-evaluation writes one run entry ("fleet evaluated against Grype DB vX"), and unaffected findings read their provenance from it. A finding the new data no longer matches is marked resolved-by-feed with the resolving version. Concurrent runs coalesce to the newest DB, and the backlog stays visible.
- **Alias joins:** KEV, EPSS, CVE List and OSV join to a finding on any alias in `scan.findings.aliases` (`aliases @> ARRAY[id]`). Enrichment never changes a finding's key ID.
- **Enrichment re-join:** a new snapshot re-joins to findings, or for end-of-life data to packages through the package index, without re-matching SBOMs. End-of-life status defaults to "unknown", never "supported".
- **Outbound boundary:** only `feeds`, `enrichment` and `signing` may call built-in public endpoints, and each must have an offline-bundle equivalent and be off in air-gapped mode. Registry reads for signatures use the connection's read-only credentials in per-invocation env, never argv.
- **Bundle (`armoury bundle create`):** one archive holding the Grype DB, the KEV, EPSS, OSV and CNA snapshots and later the end-of-life dataset. The manifest lists each component's source, version, retrieved_at and checksum, and is signed with cosign using the operator key; any tampered byte must fail verification. CVE List v5 travels as daily deltas against a base version. In fleet-scoped mode OSV needs a scope manifest from `armoury bundle scope`, which lists only CVE IDs and package coordinates. Import verifies against the trusted public keys in chart values.
- **Checkpoints:** each checkpoint is a ledger entry with the head hash, entry count and time range, signed with the operator Secret key, which is generated on first start if none is supplied. The same checkpoint is also written outside the database and never overwritten there. Verification checks every checkpoint signature and trusts only public keys read from outside the database. A signing failure keeps the previous checkpoint, raises a health signal and is retried; no unsigned checkpoint is ever written. The private key never appears in the database, API responses or logs.
- **API:**
  - Every answer-bearing response carries `provenance` (`sources[]`, `freshness`, `caveats[]`).
  - `GET /api/v1/artifacts/{id}` adds end-of-life data per package and the signature result: state, signer, policy version, cosign version and check time.
  - `GET /api/v1/evidence/verification` names the latest checkpoint and the number of entries it does not cover yet.

## UX & Interaction Patterns

- **Actively exploited (KEV):** list rows show clay text with a pulse icon that is never dropped when a row truncates. Detail views show a clay-wash pill and a grey "KEV" tag. EPSS is never shown as a rating, tag, column or hover; its raw value appears only in the technical-details block.
- **Technical-details block:** mono, holding the vulnerability ID and its aliases, KEV, CVSS, EPSS, every source and the check time.
- **Freshness strip:**
  - Each source is in plain words with the technical term small, for example "Exploited list KEV 6 Nov".
  - A stale source turns amber, with the age in words and an amber dot.
  - The "Sources" link opens `/settings/sources`, which shows each feed's version history, last success and last failure with its reason, bundle import and end-of-life data.
  - In air-gapped mode the strip also shows the bundle age and gives admins an "Import bundle" action.
- **Inline provenance:** "Last checked", "How we know: Syft v… · Grype DB vX · checked N min ago", and "Answered N min ago" on Exposure.
- **Software detail:**
  - The Info list's "Signed" row reads "Yes" only for a trusted, verified signature. Other states use plain words with no severity colour, and an unchecked type says that it is not checked, never "No".
  - The Packages cell carries one end-of-life line.
  - The Packages tab shows each package's end-of-life date or that there is no end-of-life data, with the source small.
- **Settings → Policy:** signature trust is admin-edit only; other roles see it read-only, with edit controls absent.
- **Copy to confirm with UX:** the stale caveat wording, the CNA, OSV and EPSS strip labels, the signature state words and the end-of-life line. Whether end-of-life data appears on the Home strip is also for UX to set.

## Cross-Story Dependencies

- 4.1 → 4.2: the delta needs the current and previous DB versions. 4.2 and 4.3 run again after each 4.6 import.
- 4.3 → 4.4: both use the same enrichment schedule, snapshot model and alias join.
- 4.5 → 4.11, 4.6, 4.9 and 4.10: `signing`, cosign in the image and the bundle manifest. 4.9 extends the manifest and the import.
- 4.7 depends on the 4.1–4.6 sources and applies the freshness rules that 4.9 reuses.
- 4.8 reuses the scale-anchor fixtures from Story 2.13 (`perf/scale-anchor/`) and runs as its own mise task, outside `check`. 4.9 adds its re-join measurement to the same record.
- External dependencies:
  - The package index (2.3), findings and aliases (2.4), the ledger and its verification (2.1), posture provenance (2.9), and Issues and Software detail (2.10, 2.11).
  - Epic 5 sets the order inside groups (KEV first, then raw EPSS).
  - Story 8.3 adds the `/metrics` value for checkpoint health.
  - Story 9.4 extends `signing` with `keyless` mode and packs, and Story 9.9 adds Rekor anchoring.
