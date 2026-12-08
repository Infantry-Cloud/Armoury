# Scale anchor: initial evaluation and read latency (NFR1, NFR3)

`mise run perf:scale-anchor` appends one row per run: `pass`, `miss: <gates>`, `smoke` or `smoke miss: <gates>`,
or `fail at <step>` (`seed`, `build`, `deploy`, `logs`, `driver`). An interrupted run (Ctrl-C or SIGTERM)
adds no row. It is never part of `mise run check`, `ci:*` or `mise run e2e`.

- **Fleet (D1):** `fleet-registry.yaml`: 300 repositories × 10 tags on 30 public bases (linux/amd64, pinned by digest,
  no Docker Hub), plus the 30 base repositories: 3,030 images. Each tag adds one small unique layer, so each
  image has its own digest and its base's packages. `ARMOURY_SCALE_REPOSITORIES` and `ARMOURY_SCALE_TAGS` change
  the size; below 300 × 10, or with the test-only `ARMOURY_SCALE_WARMUP_S` / `ARMOURY_SCALE_WINDOW_S` below 600 /
  3600, the row is `smoke` and never `pass`.
- **Install (D3):** default chart values in a fresh `armoury-perf-*` namespace, deleted on every exit.
- **Gates:**
  - **Throughput:** projected completion ≤ 18 h after connect, from at least 1 h of throughput after a 10-minute
    warm-up. Projected = window end + remaining ÷ window rate (checked artifacts per hour). A projection above
    18 h at the window end stops the run (D2); a run done after 18 h is also a `throughput` miss, and a run not
    done 24 h after connect is a `completion` miss.
  - **Read p95 ≤ 500 ms** for each of posture, findings (`limit=50`, pages 1 and 2) and artifacts (`limit=25`,
    pages 1 and 2), read in-cluster every 10 s (Home's poll, D4) from connect to stop. An errored read counts its
    time (a timeout at least 30 s), and any error is an `<endpoint> errors` miss.
  - **Estimate:** `checking.estimate_seconds` at the first reading with 10 % checked is within ±25 % of the actual
    remaining time. Done = `checking.active` false with the full fleet in scope. Not measured is a miss.
- **Tool costs (D5):** from the control-plane log, `spawn_ms` and `run_ms` of each Syft (`SBOM generated`) and
  Grype (`SBOM scanned`) run, p50 and p95, and the worker counts of `SBOM generation configured` and `scanning
  configured`. Spawn is the fork/exec only, not the tool's start-up. Grype DB open = the median Grype run on SBOMs
  with ≤ 5 packages minus spawn, so it also includes Go start-up and a minimal match; Syft has no DB. No Syft or
  Grype run, or no DB-open sample, is a `tool costs` miss.
- **Other:** time to enumerate the full fleet (DW-84), one ledger verification at the end (DW-76),
  control-plane restarts and OOM kills (DW-86), the final coverage and the read count with its errors.
- **A miss is a blocking finding (D6):** raise it in
  `_bmad-output/implementation-artifacts/deferred-work.md` with severity high. The row states the R11
  evaluation: each stage's rate (workers ÷ mean run) and whether a long-lived Go matcher sidecar, without the
  per-scan spawn and DB open, would lift throughput. The story measures; it does not tune.
- **Revision:** the Git `HEAD` commit; with jj, the parent of the working-copy change that ran.

| Date (UTC) | Revision | Fleet | Result | Throughput | Read p95 | Estimate at 10 % | Tool costs | Other |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-08T09:30Z | c607188cc010 | 20 × 3 + 30 bases (90) | smoke | window 1m 00s–6m 00s: 24/h · projected 3.8 h · done 53m 41s | posture 118 ms · findings 132 ms · artifacts 62 ms | at 10m 30s: 51m 47s vs actual 43m 11s (+20 %) | Syft spawn 1 ms, run 6.4 s p50 / 20.5 s p95 (90) · Grype spawn 0 ms, DB open 61.2 s, run 65.2 s p50 / 77.4 s p95 (90) · workers SBOM 2, scan 2 | enumerated 0m 10s · verification 20 ms (intact, 272 entries) · restarts 0, OOM 0 · checked 90, failed 0, unsupported 0 · reads 1,580 (errors 0) |
| 2026-12-08T11:10Z | c607188cc010 | 300 × 10 + 30 bases (3,030) | miss: throughput, estimate | window 10m 00s–1.2 h: 88/h · projected 34.6 h · stopped (throughput) at 1.2 h | posture 280 ms · findings 242 ms · artifacts 172 ms | not measured | Syft spawn 1 ms, run 6.1 s p50 / 24.2 s p95 (745) · Grype spawn 1 ms, DB open 67.2 s, run 79.0 s p50 / 127.3 s p95 (95) · workers SBOM 2, scan 2 | enumerated 1m 20s · verification 146 ms (intact, 3,866 entries) · restarts 0, OOM 0 · checked 93, failed 0, unsupported 0 · reads 2,067 (errors 0) · R11: SBOM stage 644/h (2 workers), scan stage 87/h (2 workers); a Go matcher sidecar saves 67193 ms per scan (spawn + DB open), scan stage 461/h; the scan stage bounds throughput, so the sidecar would lift it to about 461/h |
