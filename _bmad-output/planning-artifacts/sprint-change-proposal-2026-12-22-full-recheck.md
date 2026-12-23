# Sprint Change Proposal 2026-12-22: a full re-check in place of the database delta

- Status: applied 2026-12-23 in the unattended run of Story 4.15, each item as recommended (Daniel decided the
  substance on 2026-12-22; `story-lifecycle.md` "Unattended loop"). Daniel can still edit an item. Mode: batch.
- Item 6 is open at step 2: the lab has no node with 8 cores (its usable workers have 4), so the delta code stays.
- Trigger: Story 4.15 planning. Daniel chose on 2026-12-22: build Grype with the upstream hash fix, size the control
  plane at 8 CPU cores for about 3,000 images, and always check all images again.
- Scope: moderate. The words of Stories 4.1, 4.2, 4.6, 4.8 and 4.15, ARCH6, ARCH7 and ARCH28 in `epics.md`, and seven
  places in `architecture.md`. No PRD change: FR7 and NFR5 do not name a delta. No UX change.

## 1. Issue summary

Armoury compares two Grype DBs (`grype db diff`) to select the SBOMs that a feed update touches. The measurements of
2026-12-22 show that this comparison costs more than it saves at the scale anchor (3,030 images):

- It takes 24 to 28 min on the lab, whatever the size of the change.
- It selects almost everything. By package key, the 1-day update (B to C) touches 29 of the 30 base images, and the 7-day
  update (A to B) touches 28. The dev instance had 28 % for one day, with other images.
- Each Grype run hashes the whole 3.8 GB DB two times, because of a defect (anchore/grype issue 3946). With the fix, 4
  cores do 3,030 scans in 53 to 60 min, so about 1,400 scans in the time of one comparison (Grype only).

On 8 cores a full re-check is estimated at 26 to 55 min. **This is an estimate, not a measurement:** the lower value is
half of the 4-core Grype time, and the upper value allows for the rest of the system, which was about 2 times slower
than the isolated test in the old `perf:reeval` rows.

## 2. Impact analysis

- **Stories 4.2 and 4.8** stay done; their text gets the amendment. The code change is in Story 4.15.
- **Removed code** (Story 4.15): `reeval/delta.rs`, the 4 GB DB copy, the selection by match keys and its index, and the
  model equivalence test. The tables stay (migrations are forward only; old runs stay readable).
- **Deferred work that closes with it:** DW-145 (a comparison that always fails) and the DB copy of DW-179.
- **Storage:** each update stores a new scan result for each image, about 0.9 GB at 3,030 images (308 KiB on average, not
  compressed). A delta that selects 93 to 97 % costs almost the same. Compression would give about 90 MB; it is a
  separate item (new ledger entry), because it changes how evidence objects are stored.
- **Evidence:** each update writes one `scan.completed` entry for each image. An unchanged finding gets no history version.
- **Small fleets** gain most: 400 images need about 7 min on 4 cores (Grype only), against about 25 min for the comparison.
- **Large fleets:** at some size above the scale anchor a delta can win again. Nobody asks for that today.

## 3. Detailed change proposals

### Item 1: Story 4.2, AC 1 and AC 2 (`epics.md`)

```
AC 1 OLD: **Then** `reeval` computes the delta from the previous version with `grype db diff ...`, selects only the
stored SBOMs containing those packages through the package index, and re-matches that subset ...
AC 1 NEW: **Then** `reeval` re-matches every stored SBOM in scope with `scan`'s Grype matcher (FR7, ARCH6; amended
2026-12-22: Story 4.15 removed the database delta)
AC 2 OLD: delta re-evaluation and a full rescan ... produce identical findings (equivalence test ...)
AC 2 NEW: **Given** a fixture fleet and two real database versions **When** re-evaluation runs **Then** each SBOM's
findings are those of one Grype run on that SBOM alone with the new version (FR6)
```

The title and "no image is pulled and no SBOM is regenerated" stay. `reeval_equivalence.rs` changes to the new AC 2.

### Item 2: Story 4.15, AC 2 and AC 3 (`epics.md`)

```
AC 2 OLD: **Then** the previous Grype DB is still present, so the update is a delta, not a full re-check.
AC 2 NEW: **Then** the update needs no previous Grype DB: the re-evaluation is the same as without the restart.
AC 3 OLD: **Then** both rows are `pass`, and a 1-day delta is also recorded; only then is a separate bound ...
AC 3 NEW: **Then** both rows are `pass` on the documented size for the scale anchor (8 CPU cores), with the re-match
time, the OSV pass in `fleet` mode and the size of the bundle recorded.
```

AC 1 also gets the corrected cause: the 57 s of 2026-12-21 came from a dev Pod with a full page cache; the fixed cost of
a scan is the double hash.

### Item 3: Story 4.8, AC 1 (`epics.md`)

Add: "(amended 2026-12-22: Story 4.15 chose the full re-check; there is no delta stage or subset to measure)". The rule
"45 minutes or less" stays as the check of that choice.

### Item 4: other references (`epics.md`)

- ARCH6: re-evaluation re-matches every stored SBOM with `scan`'s matcher; the delta is removed, with the numbers above.
- ARCH7: "credentials go via per-invocation env, never argv" becomes "credentials never go in argv (Syft: environment;
  cosign: a Docker config of the call)". This corrects a line that the change of 2026-12-21 left. ARCH7 also names the
  patched Grype.
- ARCH28 R2: "re-eval delta throughput" becomes "re-evaluation throughput". FR7 line: "(feed-delta join)" is removed.
- Story 4.1, AC 4: two versions stay on disk "so a scan that runs during an update keeps its database".
- Story 4.6: "feed-delta re-evaluation" becomes "re-evaluation".

### Item 5: `architecture.md`

The same decision in seven places: "Re-evaluation is a feed-delta join", R2, R11 (evaluated: the load was the hash, so no
sidecar), the job queue line, the Grype line (the delta or full decision, with the numbers), the `reeval` folder line and
"Feed update → re-evaluation". The cosign line gets the per-call Docker config. New: the Grype build with the patch, how
the version names it, and when the patch goes away (the first release with the fix).

### Item 6: the order of work in Story 4.15

1. Build the fixed Grype, set the workers from the CPU limit, and switch re-evaluation to full. Keep the old code.
2. Measure a full re-check on a small evaluated fleet, on a node with 8 cores.
3. Only if the projection is 45 min or less: remove the delta code, then run `mise run perf:reeval` one time on each path.

If step 2 is above 45 min, the work stops and Daniel decides again.

## 4. Recommended approach

Direct adjustment. Effort: moderate, and the code gets smaller. Risk: the 8-core time is not measured yet; item 6 limits
that risk, because nothing is deleted before the measurement.

## 5. Handoff

- Daniel: approve, edit or skip each item. Provide a lab node with 8 or more cores for step 2 and for the final run.
- Agent: apply the approved text, finish the Story 4.15 plan, then ask for the plan approval (CHECKPOINT 1).
