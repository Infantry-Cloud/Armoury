# Sprint Change Proposal 2026-12-13: OSV package privacy and OSV findings

- Status: approved by Daniel, 2026-12-13 (scope: moderate; one answer for the batch).
- Trigger: Story 4.5 Code Review decision (an internal host in a package coordinate, AC 3) and the
  Build review finding 25. Daniel, 2026-12-13, after the fourth TEA test review: an in-house
  package must not go to `api.osv.dev` by default.
- Decisions (Daniel, 2026-12-13): (1) a new OSV mode `ids` is the default; `fleet` (package queries)
  becomes opt-in with an exclusion list; `full` stays. (2) OSV matches create findings for
  vulnerabilities that Grype misses: a new backlog story. (3) A new Epic 4 story carries the code
  change; Story 4.5 closes as built. Mode: batch.
- Scope: moderate. Two new stories in Epic 4, notes on two done or closing stories, an architecture
  amendment and one wording change in Story 10.2. No code changes with this proposal.

## 1. Issue summary

The default OSV mode `fleet` (Story 4.4) sends the package list of the whole fleet to
`https://api.osv.dev`, which Google runs, on each enrichment run. `records::fleet_purls` selects
every purl of every stored SBOM, and `osv::query` removes only the qualifiers and the subpath. So
in-house package names, versions and module hosts go out, for example
`pkg:npm/@acme/billing-core@2.3.1` or `pkg:golang/git.corp.internal/payments/ledger@v1.4.0`.

Story 4.5 puts the same list into `scope.json`. The operator carries it out of the air gap, and
`bundle create` sends it to `api.osv.dev`. An air-gap policy can forbid that export by itself.

The only protection today is a README warning and the `full` mode (about 3.3 GB per check, about
4.3 GB per bundle). The unattended loop accepted the leak as "AC 3 lists package coordinates".

A second fact came out of the discussion. OSV records never create findings: the only reader of
`enrichment.osv_records` is the issue join on the aliases of a finding
(`posture/issues/store.rs:206`). Records for vulnerabilities that Grype missed are stored and never
shown. So the package queries add value today only as better records for existing findings.

## 2. Impact analysis

- **Epic 4:** can complete; it gains Story 4.12 (before Story 4.6) and Story 4.13 (last).
- **Story 4.4 (done):** its code keeps `fleet` as the default; Story 4.12 changes it. A note goes
  under its OSV criterion.
- **Story 4.5 (review):** closes as built. Story 4.12 changes the scope export. A note goes under
  AC 2. `main` moves only at the epic end, so no release ships the leak.
- **Story 4.6 (backlog):** the import reads `osv` mode `ids` too. Story 4.12 runs first, so the
  reader is built for it; no criterion changes.
- **Story 10.2 (backlog):** one wording change ("fleet-scoped OSV bundle").
- **PRD:** no conflict. FR11 (OSV enrichment) holds; FR10 holds.
- **Architecture:** the outbound boundary gains a rule for what leaves the instance; offline feed
  bundle items 3, 4 and 5 gain the `ids` mode and the exclusion rule. Story 4.13 records the design
  of OSV findings at its planning.
- **UX:** none now. Story 4.13 shows a finding source; UX confirms the label at its planning.
- **Other:** the chart (`control-plane.enrichment.osv.mode` default, new `exclude`) and its README
  change in Story 4.12. `deferred-work.md` gets one high entry, owner Story 4.12.

## 3. Recommended approach

Direct adjustment: two new stories inside Epic 4. No rollback: Stories 4.4 and 4.5 stay correct
for the rules they were built to; Story 4.12 changes the default and adds the exclusion list.

- Story 4.12: effort medium (one new mode, one list, the scope export, tests), risk low.
- Story 4.13: effort high (OSV range evaluation per ecosystem, a second finding source, ranking and
  re-evaluation), risk medium. It is the last story of Epic 4, so the epic end waits for it.

## 4. Detailed change proposals

### 4.1 Stories (`epics.md`)

**A. Story 4.4, after the OSV criterion** (`**And** OSV records are fetched in one of two
configurable modes ...`). Add one line:

```
NEW:
*Amended 2026-12-13 (sprint-change-proposal-2026-12-13-osv-privacy.md): Story 4.12 adds the mode
`ids` as the default and an exclusion list for `fleet`; this story shipped `fleet` as the default.*
```

Rationale: the story is done; the note keeps its history true and points to the change.

**B. Story 4.5, after AC 2's `**And** CVE List v5 is carried as daily deltas ...` line.** Add:

```
NEW:
*Amended 2026-12-13 (sprint-change-proposal-2026-12-13-osv-privacy.md): Story 4.12 adds the OSV
mode `ids` (the new default: the scope lists vulnerability IDs only) and leaves out the packages of
the exclusion list in `fleet` mode. This story closes with `fleet` as the default.*
```

**C. New Story 4.12, after Story 4.11 and before Story 4.6.**

```
### Story 4.12: OSV without package names by default

Added 2026-12-13 (sprint-change-proposal-2026-12-13-osv-privacy.md). Built before Story 4.6.

As a SecOps engineer with in-house packages,
I want Armoury to send no package name to a public OSV endpoint unless I choose it,
So that private package names, versions and module hosts stay inside my organisation.

**Acceptance Criteria:**

**Given** connected mode and the chart value `control-plane.enrichment.osv.mode` unset or `ids`
(the new default)
**When** the OSV check runs
**Then** Armoury asks OSV only for the records of the aliases of in-scope findings
(`GET /v1/vulns/{id}`) and sends no package name, version or purl to any endpoint
**And** the records join findings on any alias as before (ARCH38).

**Given** `fleet` mode (opt-in) and the chart value `control-plane.enrichment.osv.exclude` (a list of
purl prefixes, for example `pkg:npm/@acme/` or `pkg:golang/git.corp.internal/`)
**When** the OSV check runs
**Then** no package whose purl starts with a listed prefix is sent; the other packages are queried as
before; the log gives the number left out and never their names
**And** an entry that is not a purl prefix (`pkg:<type>/...`) is refused at startup with the reason.

**Given** `armoury bundle scope`
**When** it exports a scope manifest
**Then** in `ids` mode `packages[]` is empty and `vulnerability_ids[]` lists the aliases; in `fleet`
mode the excluded packages are left out; the file names neither the exclusion list nor an excluded
package
**And** `bundle create`, `bundle verify` and the manifest accept `osv_mode` and `mode` `ids`
(architecture, Offline feed bundles, items 3 to 5).

**Given** an instance that ran the old default `fleet`
**When** it is upgraded with the chart value unset
**Then** it runs `ids` mode, and the chart README states the change and how to opt in to `fleet`.

**Given** the OSV stub
**When** a check or a bundle runs in `ids` mode, and in `fleet` mode with an exclusion list
**Then** a test proves that no request holds a package name in `ids` mode and no request holds an
excluded package in `fleet` mode.
```

**D. New Story 4.13, after Story 4.10 (the last story of Epic 4).**

```
### Story 4.13: OSV findings for vulnerabilities that Grype misses

Added 2026-12-13 (sprint-change-proposal-2026-12-13-osv-privacy.md).

As a SecOps engineer,
I want a vulnerability that OSV knows for a fleet package to be a finding even when Grype does not
match it,
So that a gap in the Grype DB does not hide a known vulnerability.

**Acceptance Criteria:**

**Given** the design question (how a finding records its source, how OSV `affected[]` ranges are
evaluated per ecosystem, how an OSV finding ranks and is re-evaluated)
**When** this story is planned
**Then** the decision is recorded in `architecture.md` and approved by the user before
implementation.

**Given** `fleet` or `full` mode (connected, or by bundle) and an OSV record whose affected ranges
hold the version of a package in a stored SBOM
**When** no Grype finding of that artifact and package has an alias of the record
**Then** Armoury records a finding with the source OSV (the vulnerability ID and its aliases, the
package, the record's severity), and Issues and Software show it with that source (FR11, FR12)
**And** in `ids` mode no OSV finding is made, and Settings → Sources says so in plain words.

**Given** a later Grype match for the same vulnerability and package, or a withdrawn OSV record
**When** the artifact is evaluated again
**Then** the finding is one finding (no duplicate), and a withdrawn record removes its OSV finding.

**Given** a new OSV snapshot
**When** it activates
**Then** the OSV findings are evaluated again within the same one-hour bound as a feed delta (FR7,
NFR4), and the evaluation is appended to the evidence ledger.
```

**E. Story 10.2, the line `**And** a fleet-scoped OSV bundle is still built by the operator ...`.**

```
OLD:
**And** a fleet-scoped OSV bundle is still built by the operator with `armoury bundle scope` (Story 4.5), because Armoury cannot see the fleet.
NEW:
**And** an OSV bundle in `ids` or `fleet` mode is still built by the operator with `armoury bundle scope` (Stories 4.5 and 4.12), because Armoury cannot see the fleet.
```

**F. Epic 4 summary (both places).** Add one sentence after "... every finding carries
source-attributed KEV, EPSS, CNA and OSV data.":

```
NEW:
By default no package name goes to a public endpoint (Story 4.12), and OSV can add findings for
vulnerabilities that Grype misses (Story 4.13).
```

### 4.2 Architecture (`architecture.md`)

**G. Outbound and air-gap boundary.** After the "Built-in public endpoints" bullet, add:

```
NEW:
  - **What leaves the instance (amended 2026-12-13, Story 4.12):** by default a built-in public
    endpoint gets no package name, version or purl. OSV `ids` mode (the default) sends the
    vulnerability IDs of findings only; `fleet` (opt-in) also sends the package queries, except a
    package whose purl starts with a prefix of `control-plane.enrichment.osv.exclude`; `full` sends
    nothing about the fleet. The scope manifest of an offline bundle follows the same rule.
```

**H. Offline feed bundles, item 3.** `osv` adds `mode` (`fleet` or `full`) becomes `osv` adds
`mode` (`ids`, `fleet` or `full`). `format_version` stays 1: no reader exists yet (Story 4.6 comes
after Story 4.12).

**I. Offline feed bundles, item 4, `osv` bullet.** Before "In `fleet` mode", add: "In `ids` mode, a
zip of `<id>.json` records of each scope vulnerability ID that OSV has."

**J. Offline feed bundles, item 5.** `osv_mode` (from `ARMOURY_OSV_MODE`) becomes `osv_mode` (from
`ARMOURY_OSV_MODE`: `ids`, `fleet` or `full`). After "the queries that the online fleet mode
sends", add "; in `fleet` mode without the packages that the exclusion list names". "In `full` mode
both lists are empty." becomes "In `ids` mode `packages[]` is empty; in `full` mode both lists are
empty. The scope manifest never names the exclusion list."

### 4.3 Other artifacts

- **K. `sprint-status.yaml`:** add `4-12-osv-without-package-names-by-default: backlog` after
  `4-11-signed-ledger-checkpoints`, and `4-13-osv-findings-for-vulnerabilities-that-grype-misses:
  backlog` after `4-10-verify-artifact-signatures-against-trusted-signers`.
- **L. `deferred-work.md`:** a new entry, severity high, owner Story 4.12: "OSV package names
  leave the instance by default" (the evidence of section 1). The Story 4.5 Code Review decision and
  Build review finding 25 point to it.
- **M. Story 4.5 spec Change Log:** one line: Daniel reversed the unattended decision on internal
  hosts in package coordinates; Story 4.12 owns the fix; Story 4.5 closes as built.
- **N. Linear:** Reconcile publishes Stories 4.12 and 4.13 under Epic 4 and its milestone, with a
  `changed` note on INF-54 (Story 4.5) and on the Story 4.4 issue. The workspace free issue limit
  can refuse new issues (as for the T1-T8 tasks); they then stay `pending`.

## 5. Implementation handoff

- Scope: moderate (backlog changes, no replan).
- After approval: the agent applies section 4 in one described change
  (`docs(correct-course): ...`), runs Linear Reconcile, and the loop goes on with Story 4.5 (test
  review, then close), Story 4.11, then Story 4.12 before Story 4.6.
- Success criteria: Story 4.12 shows by test that no package name leaves the instance in `ids`
  mode; Story 4.13 records its design in `architecture.md` before code.

## 6. Applied (2026-12-13)

- Section 4 applied in change `lkvvkxlv`: `epics.md` (A to F), `architecture.md` (G to J), `sprint-status.yaml` (K), `deferred-work.md` DW-164 (L), the Story 4.5 spec Change Log (M).
- Linear (N): the managed blocks of INF-16 (Epic 4), INF-53 (Story 4.4), INF-54 (Story 4.5) and INF-88 (Story 10.2) refreshed and baselined; INF-16 moved from Backlog to In Progress (its local status); `changed` notes posted on the four issues. Stories 4.12 and 4.13 were refused by the workspace free issue limit (HTTP 400, request `a696c79b3cea15c9`): they are `pending` in the manifest, so `plan --check` gives exit 3 (`no-baseline` for the two) until Reconcile publishes them.

