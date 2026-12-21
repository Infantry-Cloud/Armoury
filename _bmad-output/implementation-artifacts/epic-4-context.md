# Epic 4 Context: Fresh, enriched findings, connected or air-gapped

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Keep findings current and explainable without rescans. When the vulnerability database or an enrichment feed updates, online or through a signed offline bundle, stored SBOMs are re-evaluated within one hour. Every finding carries KEV, EPSS, CNA and OSV data, each with its source and retrieval time. By default no package name leaves the instance for a public endpoint, and OSV can add findings for vulnerabilities that Grype misses. The epic closes with two more external sources of knowledge, both working connected or air-gapped: end-of-life data for packages, and checks of registry artifact signatures against signers an admin trusts, so software someone vouched for can be told from software nobody did. Signed checkpoints seal the evidence ledger against a database administrator's rewrite.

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

- **Signature verification (Story 4.10, done):** container images and other OCI artifacts in connected registries are checked against admin-trusted signers: public keys, or keyless identities (OIDC issuer and subject). Each result records state, signer, trust-policy version, cosign version and check time. It goes to the evidence ledger and `GET /api/v1/artifacts/{id}`. A check runs on discovery and again on every trust-policy change, without rescanning SBOMs.
- **Trust policy:** set in Helm values or Settings → Policy (admin only). The default is no trusted signers, so a default install verifies nothing and says so. Each change is a new policy version appended to the ledger.
- **Must not verify:** a tampered image, a signature by a removed key, or a keyless identity that does not match must never read "verified". Tests must prove each case.
- **Planning gate before 4.10 Build (settled by the `architecture.md` amendment "Artifact signature verification → Decided 2026-12-20", O6–O10):** the amendment answered these questions:
  - trust scope: fleet-wide only, or also per registry connection;
  - result states and their names: verified, not signed, untrusted signer, check failed, type not checked, no signature policy;
  - signature formats read: cosign signatures, OCI referrers, attestations;
  - artifact types in scope: OCI only, or also package-feed provenance and uploaded filesystems;
  - Sigstore trusted root: how it reaches air-gapped instances (offline bundle, admin-supplied file or chart default), and whether connected instances may refresh it online.
  - 4.13 has its own gate: the finding's source, OSV range evaluation per ecosystem, ranking and re-evaluation.
- **Server-side only:** signature verification, like Syft, Grype and policy checks, runs only in the control plane. Agents and clients only identify artifacts.
- **Air-gapped:** no outbound request on any schedule. Feeds, enrichment and end-of-life data arrive only by signed bundle. Key-based signature checks make no network call. Keyless checks use only the offline trusted root, never public Fulcio, Rekor or the Sigstore TUF repository. The air-gap test (Story 1.2) proves this.
- **Shown only:** signature and end-of-life results create no issue, carry no severity colour and never count toward Needs attention. A missing or failed signature is never hidden.
- **Fail closed:** download, validate, then activate atomically; on failure the previous version stays active and the source is reported stale with its reason.
- **One hour at the scale anchor** for feed-delta re-matching, enrichment and end-of-life re-joins, bundle imports and OSV-finding re-evaluation.
- **Privacy:** OSV `ids` (default) sends no package name, version or purl. `fleet` is opt-in and skips the purl prefixes in `control-plane.enrichment.osv.exclude`.
- **Attribution and honesty:** every datum keeps its source, version or date and retrieved_at. Answers carry `provenance` (`sources[]`, `coverage`, `freshness`, `caveats[]`), and stale sources add scoped caveats.

## Technical Decisions

- **Ownership of signature work:** `inventory` runs `cosign verify` through `tools` and only verifies, never signs. It reads signatures from the same registry with that connection's read-only credentials, passed in a per-call Docker config that the per-invocation env names, never argv. Registries count as admin-configured endpoints owned by `inventory`. Only `feeds`, `enrichment` and `signing` may call built-in public endpoints (public Fulcio and Rekor included). An online trusted-root refresh would therefore belong to `signing`.
- **cosign is already pinned:** Story 4.5 added the checksum-verified cosign binary to the control-plane image. `tools` already gives a cleared env, a timeout, stderr capture and version capture, and the cosign version is recorded on each result. Verification may use the cosign CLI or the `sigstore` crate, which is pre-1.0.
- **`signing` module (Story 4.5, used by 4.11):** cosign `sign-blob` and offline `verify-blob` with a key (`--insecure-ignore-tlog`, no TUF, Rekor or Fulcio), plus a strict check of the Sigstore bundle file. Trust lists are kept separate: bundle keys (`control-plane.feeds.bundle.trustedPublicKeys`) and checkpoint keys (signing Secret plus `control-plane.signing.previousPublicKeys`). Artifact-signer trust is a third, admin-configured list, and it is versioned in the ledger.
- **Offline bundle:** an uncompressed tar of `manifest.json` (`format_version` 1), its Sigstore bundle, then `components/<name>/`. Readers refuse any unknown format, component or field. A new component ships with its reader and its "newer than" comparison in the import (`POST /api/v1/feed-bundles`); `end_of_life` did this in 4.9. If the amendment puts the trusted root in the bundle, it follows the same pattern.
- **Delta:** `grype db diff` runs on a copy of the current DB and selects SBOMs through the package index; Armoury never reads the Grype SQLite schema. The measured NFR5 miss (full re-check about 4.8 h, delta about 4.3 h) is a blocking finding handled by Correct Course. New work must not make it worse.
- **Read-time joins:** KEV, EPSS, CVE List and OSV join on any alias of a finding. End-of-life data (endoflife.date, MIT, feed `end_of_life`) joins packages by exact purl type, namespace and name to a release cycle. Nothing is stored per package, and the default is "unknown", never "supported".
- **History:** only content changes write history. One run entry gives unaffected findings their provenance.

## UX & Interaction Patterns

- **Software detail Info, "Signed":**
  - It reads "Yes" only when a trusted signer's signature verifies. Every other state uses plain words; the copy is still to confirm with UX.
  - An artifact type that is not checked says so, never "No".
  - The signer and check time go in the technical-details block.
  - Neither a failure nor a missing signature uses a severity colour.
- **Settings → Policy:** the signature policy panel lists trusted keys and keyless signer identities. It is spine-only (no mock), at its own route `/settings/policy`. A save failure shows the inline error.
- **Read-only roles:** analysts and auditors see the policy without edit controls. Settings mutations are absent, not disabled.
- **Software detail Packages:**
  - The Packages cell has one end-of-life line scoped to the data.
  - The tab shows each package's end-of-life date or "no end-of-life data", with the source small.
  - End-of-life data appears in Settings → Sources, not on the Home strip.
- **Elsewhere:**
  - "Actively exploited" is clay text with a pulse icon.
  - EPSS appears only as a raw value in technical details.
  - Stale sources turn amber on the freshness strip.
  - Air-gapped, the strip shows the bundle age and an admin-only "Import bundle".

## Cross-Story Dependencies

- 4.1–4.12 are done. Only 4.13 is still to build.
- 4.10 built on:
  - registry connections, discovery and read-only credentials (Epic 2 `inventory`);
  - the cosign binary and `tools` (4.5);
  - `signing` verification patterns (4.5, 4.11);
  - the bundle and import extension pattern (4.5, 4.6, 4.9), if the trusted root rides the bundle;
  - the Story 1.2 air-gap test.
- 4.13 needs OSV `fleet` or `full` mode and must not duplicate a Grype finding.
- Later epics:
  - Story 8.3 adds checkpoint metrics.
  - Story 9.4 adds `keyless` signing and extends `signing` to packs.
  - Story 9.9 adds Rekor anchoring.
  - Story 10.2 ships KMS-signed bundles.
  - Epic 5 orders issues KEV first, then by raw EPSS.
