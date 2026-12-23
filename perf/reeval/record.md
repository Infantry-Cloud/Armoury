# Re-evaluation within one hour at the scale anchor (NFR5, ARCH6)

`mise run perf:reeval` appends one row per run: `pass`, `miss: <gates>`, `smoke` or `smoke miss: <gates>`, or
`fail at <step>` (`seed`, `build`, `deploy`, `env`, `logs`, `bundle`, `driver`). An interrupted run (Ctrl-C or
SIGTERM) adds no row. It is never part of `mise run check`, `ci:*` or `mise run e2e`.

- **Path (D3):** one instance re-evaluates A → B once, so one run measures one path: `online` (default) or
  `ARMOURY_REEVAL_SOURCE=bundle` (air-gapped). Each run needs free places for two control-plane Pods during the rollout
  (`12Gi` of ephemeral storage each); without them the row is `fail at env`, so run one path at a time on a small cluster.
- **Fleet:** the Story 2.13 fleet (`perf/scale-anchor/fleet-registry.yaml`), 300 × 10 + 30 bases;
  `ARMOURY_SCALE_REPOSITORIES` and `ARMOURY_SCALE_TAGS` change it, and below 300 × 10 the row is `smoke`.
- **Databases (D1):** `databases.json` pins A (built 2026-12-09), B (2026-12-16, a 7-day delta, both schema
  v6.1.10) and C (2026-12-17, v6.1.11, the re-check after a restart) by path and SHA-256 from `grype.anchore.io`. The feed gate
  checks each archive at start; a missing one fails the run at `seed`.
- **Feed gate (D2, `feed-gate.mjs`):** lists A, B or C at `/grype/latest.json`, proxies only the pinned archives,
  and proxies KEV, EPSS, the CVE List, OSV and the end-of-life data (Story 4.9), each closed (503) or open, noting
  its first request after an open.
  A CVE List baseline missing from its `cve_<day>_0000Z` release is served from the day's other releases (DW-178).
- **Columns (Story 4.15, 2026-12-23):** each new DB re-checks every stored SBOM, so a row has no diff, match keys
  or choice. Rows before this date measure the delta of Story 4.2, and their "Full re-check" column is the choice of
  ARCH6; now that column is the re-check after a Pod restart. A row names the size of the control plane first.
- **Install:** default chart values with the documented size for the scale anchor, limits 8 CPU and `10Gi`
  (`ARMOURY_REEVAL_CPU`, `ARMOURY_REEVAL_MEMORY`), deployed with `airGapped: true` and egress to DNS, the fleet registry and
  (online) the gate only. Online, `kubectl set env` then sets `ARMOURY_AIR_GAPPED=false`, the gate's
  `ARMOURY_TEST_*` URLs, `ARMOURY_FEEDS_UPDATE_INTERVAL=1m`, `ARMOURY_ENRICHMENT_UPDATE_INTERVAL=2m` and `ARMOURY_OSV_MODE=fleet`: the
  measured instance is connected, but no Pod of it ever reaches a public source, so every feed's first load
  happens through the gate. Bundle: `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS` gets a key pair made by the pinned
  workstation cosign; its private key and password reach the cluster as Secret files.
- **Size:** a node with fewer cores than the CPU limit gives fewer scan workers (`available_parallelism`), so the
  row shows the worker count that the control plane logs. At the scale anchor, a count other than 8 is a miss (`size`).
- **Stages (D4), from control-plane log timestamps:** start = B's `Grype DB activated` (online) or the upload
  start of bundle B (bundle: the import counts); done = `fleet evaluated against the Grype DB` for B. Subset = its
  `selected` of the checked fleet, which must be the whole fleet; re-match = `re-evaluation started` → done. The
  bundle path also records the size of bundle B (DW-194).
- **Enrichment re-join (D6, online):** every source stays closed until the fleet is on B, then all five open at
  once. Joins are at read time, so each re-join = its first proxied request after the open → the first posture
  read whose `as_of` for that feed is from the open on (a first load: the CVE List baseline, OSV records of every
  finding alias). End of life is not in the posture (O15): its re-join ends at the first artifact-detail read
  whose `end_of_life` source `at` is from the open on (Story 4.9). Each closes again at that read.
- **OSV pass (DW-194, online):** in `fleet` mode, from the activation of the OSV snapshot to `fleet evaluated against
  OSV`. The task waits for it, at most 1 h, before it restarts the Pod.
- **After a restart (D5, online, last):** the task lists C and deletes the control-plane Pod; its emptyDir goes with
  it, so the new Pod has only C (Story 4.15 AC 2). Timed from C's activation until done or 60 minutes; when not done,
  the `SBOM scanned` lines give `not done (N of M, projected X)`. The cell also says if it kept the 45-minute margin,
  on which the choice of the full re-check rests (ARCH6, `architecture.md`).
- **Gates:** the online or bundle bound, each enrichment re-join, the OSV pass and the re-check after a restart,
  ≤ 1 h; a stage not measured or not done, or a run that finished with rescans not re-evaluated (`not_reevaluated`
  above 0), is a miss. Also a miss: the fleet not fully checked on A (`initial evaluation`), a run that left out
  software (`<path> subset`), posture never showing the fleet on B (`<path> posture`), a feed with no refused request
  before its open (`<feed> not closed`) and no bundle size. The driver waits at most 3 h for each phase (`ARMOURY_REEVAL_PHASE_S` shortens it for a smoke run; it
  decides no gate), and enrichment and the re-check after a restart run even when B was not reached.
- **Other, without a gate (D8):** the initial evaluation on A (DW-111), the read p95s on the evaluated fleet
  (DW-109; posture, findings and artifacts every 10 s from the end of the initial evaluation to the
  restart), one ledger verification (DW-76), control-plane restarts and OOM kills without the deliberate one
  (DW-86), and the database size before connect, on A and on B (DW-146).
- **A miss is a blocking finding:** raise it in `_bmad-output/implementation-artifacts/deferred-work.md` with
  severity high. The row states the R11 evaluation: subset × mean Grype run ÷ scan workers against 1 h,
  with and without the per-scan saving of a long-lived matcher sidecar. The story measures; it does not tune.
- **Revision:** the Git `HEAD` commit; with jj, the parent of the working-copy change that ran.

| Date (UTC) | Revision | Path | Fleet | Result | Re-evaluation | Enrichment re-join | Full re-check | Other |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-18T12:11Z | d83f8756cf2b | bundle | 10 × 2 + 30 bases (50) | fail at driver | - | - | - | - |
| 2026-12-18T15:18Z | d83f8756cf2b | online | 10 × 2 + 30 bases (50) | smoke miss: delta not re-evaluated | online 26m 23s (activation → done) · diff 20m 54s · subset 46 of 50 (keys 15,992, IDs 38,405) · re-match 5m 00s · not re-evaluated 46 | KEV 0m 06s · EPSS 0m 16s · CVE List 3m 06s · OSV 0m 19s | finished 0m 50s with 4 of 50 re-checked · choice delta | initial evaluation on A 3m 50s · read p95 posture 115 ms · findings 326 ms · artifacts 64 ms (2,365 reads, errors 0) · verification 160 ms (intact, 161 entries) · restarts 0, OOM 0 · database 12 MB → 19 MB → 19 MB · R11: SBOM stage 1365/h (4 workers), scan stage 933/h (2 workers); a Go matcher sidecar saves 3939 ms per scan (spawn + DB open), scan stage 1906/h; the scan stage bounds throughput, so the sidecar would lift it to about 1365/h |
| 2026-12-18T15:41Z | d83f8756cf2b | bundle | 10 × 2 + 30 bases (50) | fail at driver | - | - | - | - |
| 2026-12-18T17:21Z | d83f8756cf2b | bundle | 10 × 2 + 30 bases (50) | smoke miss: bundle not re-evaluated | bundle 33m 31s (upload start → done) · import 5m 15s · diff 21m 03s · subset 46 of 50 (keys 15,992, IDs 38,405) · re-match 7m 00s · not re-evaluated 46 | - | - | initial evaluation on A 4m 10s · read p95 posture 93 ms · findings 219 ms · artifacts 43 ms (2,255 reads, errors 0) · verification 34 ms (intact, 163 entries) · restarts 0, OOM 0 · database 12 MB → 460 MB → 461 MB · R11: SBOM stage 1231/h (4 workers), scan stage 767/h (2 workers); a Go matcher sidecar saves 7859 ms per scan (spawn + DB open), scan stage 4699/h; the scan stage bounds throughput, so the sidecar would lift it to about 1231/h |
| 2026-12-18T18:48Z | d83f8756cf2b | bundle | 10 × 2 + 30 bases (50) | fail at bundle | - | - | - | - |
| 2026-12-18T19:20Z | d83f8756cf2b | online | 10 × 2 + 30 bases (50) | smoke miss: delta diff | online 16m 32s (activation → done) (mode full) · diff - · subset 50 of 50 · re-match 3m 30s | KEV 0m 04s · EPSS 0m 23s · CVE List 3m 33s (baseline rerouted, DW-178) · OSV 0m 17s | done 4m 08s (50 of 50, full) · choice full | initial evaluation on A 5m 30s · read p95 posture 337 ms · findings 361 ms · artifacts 100 ms (863 reads, errors 3) · verification 370 ms (intact, 241 entries) · restarts 1, OOM 0 · database 12 MB → 19 MB → 20 MB · R11: not evaluated (no diff, subset, scan worker count or Grype runs were logged) |
| 2026-12-18T19:46Z | d83f8756cf2b | bundle | 10 × 2 + 30 bases (50) | smoke | bundle 30m 42s (upload start → done) · import 3m 20s · diff 23m 27s · subset 46 of 50 (keys 15,992, IDs 38,405) · re-match 3m 30s | - | - | initial evaluation on A 4m 10s · read p95 posture 357 ms · findings 797 ms · artifacts 106 ms (825 reads, errors 0) · verification 68 ms (intact, 239 entries) · restarts 0, OOM 0 · database 12 MB → 460 MB → 462 MB |
| 2026-12-18T20:22Z | d83f8756cf2b | online | 10 × 2 + 30 bases (50) | smoke miss: delta diff | online 20m 32s (activation → done) (mode full) · diff - · subset 50 of 50 · re-match 4m 00s | KEV 0m 04s · EPSS 0m 24s · CVE List 3m 34s (baseline rerouted, DW-178) · OSV 0m 23s | done 4m 16s (50 of 50, full) · choice full | initial evaluation on A 5m 20s · read p95 posture 169 ms · findings 326 ms · artifacts 78 ms (948 reads, errors 3) · verification 173 ms (intact, 241 entries) · restarts 1, OOM 0 · database 12 MB → 19 MB → 20 MB · R11: not evaluated (no diff, subset, scan worker count or Grype runs were logged) |
| 2026-12-18T23:09Z | d83f8756cf2b | bundle | 300 × 10 + 30 bases (3,030) | fail at driver | - | - | - | - |
| 2026-12-19T06:22Z | d83f8756cf2b | online | 300 × 10 + 30 bases (3,030) | miss: delta, delta re-match, delta posture | online not done (activation → done, projected 4.3 h) · diff 27m 48s · subset 2,828 of 3,030 (keys 15,992, IDs 38,405) · re-match - (1,945 rescanned in 2.6 h, projected 3.8 h) | KEV 0m 30s · EPSS 0m 46s · CVE List 6m 01s · OSV 0m 32s | not done (638 of 3,030, projected 4.8 h) · choice delta | initial evaluation on A 5.5 h · read p95 posture 2.9 s · findings 7.2 s · artifacts 177 ms (4,650 reads, errors 0) · verification 378 ms (intact, 12,358 entries) · restarts 0, OOM 0 · database 12 MB → 327 MB → 373 MB · R11: diff 27m 48s + 2,828 selected × 11.5 s mean Grype run ÷ 2 scan workers = 5.0 h against 1 h; a long-lived matcher sidecar saves 5.5 s per scan (spawn + DB open): 2.8 h, so it would not bring it under 1 h; it does not shorten the diff |
| 2026-12-19T06:54Z | d83f8756cf2b | bundle | 300 × 10 + 30 bases (3,030) | miss: bundle, bundle re-match, bundle posture | bundle not done (upload start → done, projected 20.5 h) · import 4m 43s · diff 23m 31s · subset 2,828 of 3,030 (keys 15,992, IDs 38,405) · re-match - (368 rescanned in 2.6 h, projected 20.1 h) | - | - | initial evaluation on A 4.3 h · read p95 posture 1.7 s · findings 5.3 s · artifacts 191 ms (5,150 reads, errors 0) · verification 682 ms (intact, 9,689 entries) · restarts 0, OOM 0 · database 12 MB → 769 MB → 786 MB · R11: diff 23m 31s + 2,828 selected × 14.4 s mean Grype run ÷ 2 scan workers = 6.1 h against 1 h; a long-lived matcher sidecar saves 5.3 s per scan (spawn + DB open): 4.0 h, so it would not bring it under 1 h; it does not shorten the diff |
| 2026-12-20T00:23Z | b87ad0d689d5 | online | 300 × 10 + 30 bases (3,030) | miss: delta, delta re-match, delta posture | online not done (activation → done, projected 18.6 h) · diff 24m 39s · subset 2,828 of 3,030 (keys 15,992, IDs 38,405) · re-match - (430 rescanned in 2.8 h, projected 18.1 h) | KEV 0m 26s · EPSS 0m 37s · CVE List 7m 25s · OSV 0m 31s · End of life 0m 04s | not done (795 of 3,026, projected 3.8 h) · choice delta | initial evaluation on A 4.3 h · read p95 posture 1.9 s · findings 4.9 s · artifacts 185 ms (5,525 reads, errors 0) · verification 385 ms (intact, 9,823 entries) · restarts 0, OOM 0 · database 12 MB → 327 MB → 340 MB · R11: diff 24m 39s + 2,828 selected × 13.4 s mean Grype run ÷ 2 scan workers = 5.7 h against 1 h; a long-lived matcher sidecar saves 5.5 s per scan (spawn + DB open): 3.5 h, so it would not bring it under 1 h; it does not shorten the diff |
| 2026-12-21T23:05Z | cf8f584ed59f | online | 300 × 10 + 30 bases (3,030) | fail at driver | - | - | - | - |
| 2026-12-23T16:28Z | f38d1ee6e86a | online | 10 × 2 + 30 bases (50) | fail at env | - | - | - | - |
| 2026-12-23T16:28Z | f38d1ee6e86a | bundle | 10 × 2 + 30 bases (50) | fail at env | - | - | - | - |
| 2026-12-23T17:07Z | f38d1ee6e86a | online | 10 × 2 + 30 bases (50) | smoke | online 2m 26s (activation → done) · subset 50 of 50 · re-match 2m 00s | KEV 0m 10s · EPSS 0m 19s · CVE List 3m 19s · OSV 0m 19s · End of life 0m 10s · OSV pass (fleet mode) 0m 16s, 50 artifacts, 27 findings | done 1m 40s (50 of 50) · within the 45 min margin | size 8 CPU / 10Gi (4 scan workers) · initial evaluation on A 4m 40s · read p95 posture 193 ms · findings 321 ms · artifacts 87 ms (355 reads, errors 0) · verification 181 ms (intact, 247 entries) · restarts 0, OOM 0 · database 12 MB → 20 MB → 21 MB |
| 2026-12-23T17:42Z | f38d1ee6e86a | bundle | 10 × 2 + 30 bases (50) | smoke | bundle 9m 56s (upload start → done) · bundle 231 MB · import 8m 46s · subset 50 of 50 · re-match 1m 00s | - | - | size 8 CPU / 10Gi (4 scan workers) · initial evaluation on A 3m 40s · read p95 posture 124 ms · findings 268 ms · artifacts 88 ms (45 reads, errors 0) · verification 150 ms (intact, 245 entries) · restarts 0, OOM 0 · database 13 MB → 466 MB → 468 MB |
