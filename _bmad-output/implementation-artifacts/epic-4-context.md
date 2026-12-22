# Epic 4 Context: Fresh, enriched findings, connected or air-gapped

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Keep findings current and explainable without rescans. When a vulnerability or enrichment feed updates, online or by a signed offline bundle, stored SBOMs are re-evaluated within one hour, and every finding carries KEV, EPSS, CNA and OSV data with its source. By default no package name goes to a public endpoint, and OSV can add findings that Grype misses. Packages carry end-of-life data, registry artifacts are checked against trusted signers, and signed checkpoints make a database administrator's rewrite of the evidence ledger detectable. Measurements at the scale anchor miss the one-hour bound today (Story 4.15).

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
- Story 4.14: OSV findings for Maven, NuGet, RubyGems and Packagist (backlog)
- Story 4.15: Meet the one-hour re-evaluation bound at the scale anchor (backlog)

## Requirements & Constraints

- **One hour at the scale anchor**, from activation to the end of re-evaluation, online and by bundle: feed deltas, enrichment re-joins and OSV-finding passes. A miss is a blocking finding. A separate bound for the weekly air-gapped bundle needs its own Correct Course, after a 1-day delta is recorded.
- **Delta equals full:** the delta selects work and never changes results; a narrower selection must pass the equivalence test. No image is pulled and no SBOM regenerated.
- **Fail closed:** validate, then activate atomically. On failure the previous version stays active and the source is stale with its reason.
- **Air-gapped:** no outbound request on any schedule; feeds arrive only by signed bundle.
- **Privacy:** OSV mode `ids` (default) sends vulnerability IDs only; `fleet` is opt-in and leaves out excluded purl prefixes; `full` mirrors all of OSV.
- **Attribution and honesty:** each datum keeps its source, version and retrieval time; disagreeing sources are shown side by side. Stale data adds a scoped caveat (defaults: daily feeds 48 h, air-gapped bundle 7 days).
- **Evidence:** activations, imports, evaluations and policy changes go to the ledger; corrections supersede.
- **Server-side only:** Syft, Grype and cosign run only in the control plane.
- **Decisions to record in `architecture.md`:**
  - 4.14, approved before implementation: the severity rule for records with no CVSS vector (for example `MAL-`) or with severity only in `database_specific`; whether distribution packages (deb, rpm, apk) are in scope.
  - 4.15, at planning: the fix, chosen from measured options.

## Technical Decisions

- **Re-evaluation:** `grype db diff` between the previous and current DB selects SBOMs through the package index; `scan` re-matches them. Armoury never reads the Grype SQLite schema. The diff runs on a copy of the DB, because it writes to the DBs it opens. Work coalesces to the newest DB; unaffected findings get one run entry, not new history.
- **The delta is the approved design** (a full re-check qualifies only at 45 minutes or less). On 3,030 images the 7-day delta selected 93 % and projected 4.3 h; the full re-check projected 4.8 h.
- **Story 4.15 inputs:**
  - Approved options: more memory, a matcher that keeps the DB open, more scan workers, a narrower selection, a shorter diff. The previous Grype DB must survive a Pod restart (its emptyDir loses it today). Both `mise run perf:reeval` rows must pass, with a 1-day delta recorded.
  - Corrected cause (2026-12-22): the default 5 GiB limit holds the DB; the story's 57 s load came from a dev Pod with a full page cache. The fixed cost, about 3.8 s per scan, is Grype hashing the whole DB twice (anchore/grype issue 3946). More memory is therefore not the leading option.
  - With that defect fixed, 4 cores do 3,030 scans in 53 to 60 min (Grype only; the full system is slower). The diff takes 24 to 28 min whatever the size of the change.
  - Never match several SBOMs in one Grype run: it loses matches.
  - **Proposal, not approved** (`sprint-change-proposal-2026-12-22-full-recheck.md`): a Grype build with the hash fix, 8 cores for about 3,000 images, and a full re-check on every update in place of the delta, so no previous DB is needed. Its 26 to 55 min is an estimate; it keeps the delta code until an 8-core measurement projects 45 min or less. Until approval, the approved criteria above apply.
- **OSV findings:**
  - Same table as Grype findings, with `source` `osv`. They exist only when the instance's own mode is `fleet` or `full`, whatever an imported bundle's mode is.
  - None exists where a Grype finding of the same artifact and package has an alias of the record. A withdrawn record removes its finding.
  - v1 evaluates `SEMVER` and `ECOSYSTEM` ranges for npm, PyPI, Go and crates.io. Maven, NuGet, RubyGems and Packagist packages, `GIT` ranges and unparsable versions count as `not_evaluated`, never guessed. Distribution packages are neither evaluated nor counted.
  - Severity is the CVSS base score (v4, v3, then v2), else an Ubuntu word, else unrated.
  - Evaluation runs in each scan's transaction, and over the fleet after each OSV activation or mode change.
- **Read-time joins:** KEV, EPSS, CVE List and OSV on any alias; end-of-life data by exact purl type, namespace and name, with "unknown" as the default.
- **Offline bundle:** a tar whose cosign-signed manifest binds every component. Readers refuse unknown components and fields, so a new component ships with its reader. A bundle that is not newer is refused.
- **Signing and trust:** without an operator key, the chart (not the control plane) generates one at the first install. Checkpoint, bundle and artifact-signer trust are separate lists. cosign reads registry credentials from a per-call Docker config, never argv, and a per-call CONNECT proxy keeps it away from Sigstore hosts.

## UX & Interaction Patterns

- **Actively exploited:** clay text with a pulse icon in list rows, a pill with a grey "KEV" tag in the Home issue overview.
- **Technical details** (Home issue overview): vulnerability ID and aliases, KEV, CVSS and raw EPSS, with source and retrieval time. EPSS is never a rating, tag or column.
- **OSV findings** show their source in the Home issue overview and Software. In `ids` mode, Settings → Sources says that OSV adds none.
- **Freshness strip:** a stale source turns amber with its age in words. Air-gapped, it shows the bundle age and an admin-only "Import bundle".
- **Checking band:** shows a re-evaluation still running.
- **Signed and end-of-life states** use plain words and no severity colour, create no issue and never count toward Needs attention.

## Cross-Story Dependencies

- Stories 4.1 to 4.13 are built. 4.14 and 4.15 do not block the Epic 4 end; schedule 4.15 before Epic 6.
- 4.14 extends the 4.13 evaluator; its fleet pass shares the one-hour bound.
- 4.15 builds on 4.2 (selection), 4.8 (fixtures) and 4.6 (import). It also owns a rare gap: a scan that commits during an OSV activation can miss the new snapshot until the next scan or snapshot.
- Epic 5 owns the Issues list with its OSV source (5.2) and the issue detail with check time (5.4). Story 6.3 shows "Answered N min ago" on Exposure.
