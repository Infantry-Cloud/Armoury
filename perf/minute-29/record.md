# Minute 29: install to a visibly checking posture (NFR1)

`mise run perf:minute-29` appends one row per run: pass, miss, or `fail at <step>` / `miss at <step>`
(past 30 minutes) for the step that failed. A failed row shows that step as `(unfinished)`, and its
Total runs to the failure. An interrupted run (Ctrl-C or SIGTERM) adds no row.

- **Rule:** from the start of `okteto deploy` to the moment Home shows the Checking band ("X of Y
  checked (Z%)") and the Checked gauge, and Software shows a "Not checked yet" row, in one signed-in
  browser session, in under 30 minutes. From Story 3.6 the run goes on until the agent reports: Home
  shows "1 cluster reporting" and the "Running, not matched" gap row, and Software shows "Deployed 1"
  with line 2 "minute-29 · 1 copy", still within the 30 minutes.
- **A miss is a blocking finding** against the install path: raise it in
  `_bmad-output/implementation-artifacts/deferred-work.md` with severity high. It is never accepted.
- **Steps:** `prepare` (image build, seeded registry and workload, browser; not counted), `install`
  (`okteto deploy --no-build --wait`; the rows before 07:15Z on 2026-12-08 also include a cached
  image rebuild, because Okteto smart builds find no git metadata), `ready` (`/api/v1/readyz` 200), `sign-in`, `connect` (the seeded registry,
  Sign-in "No credentials (public)", catalogue mode), `home`, `software`; from Story 3.6 `agent`
  (Settings → Connections, Add a cluster `minute-29`, the token from the one-liner, then
  `okteto deploy --no-build --wait --var ARMOURY_AGENT_TOKEN=<token>`: the agent's Helm install through
  Okteto) and `runtime` (Home and Software show the agent's report).
- **Revision:** the Git `HEAD` commit; with jj, the parent of the working-copy change that ran.
- **Seed:** `seed-registry.yaml`, ten public images (linux/amd64) pinned by digest, and from Story 3.6
  `seed-workload`: podinfo 7.0.0 by its linux/amd64 manifest digest, the digest the seed copies (DW-133).

| Date (UTC) | Revision | Result | Total | Steps |
| --- | --- | --- | --- | --- |
| 2026-12-08T06:44Z | 332d4d3a9e73 | pass | 2m 31s | prepare 1m 53s (not counted) · install 2m 06s · ready 0m 06s · sign-in 0m 15s · connect 0m 00s · home 0m 00s · software 0m 00s |
| 2026-12-08T06:50Z | 332d4d3a9e73 | pass | 2m 26s | prepare 1m 42s (not counted) · install 1m 56s · ready 0m 09s · sign-in 0m 17s · connect 0m 00s · home 0m 00s · software 0m 00s |
| 2026-12-08T07:10Z | 332d4d3a9e73 | pass | 2m 36s | prepare 1m 44s (not counted) · install 2m 09s · ready 0m 08s · sign-in 0m 17s · connect 0m 00s · home 0m 00s · software 0m 00s |
| 2026-12-08T07:15Z | 332d4d3a9e73 | pass | 1m 51s | prepare 1m 01s (not counted) · install 1m 25s · ready 0m 07s · sign-in 0m 17s · connect 0m 00s · home 0m 00s · software 0m 00s |
| 2026-12-10T14:20Z | 28377a2d9743 | pass | 6m 54s | prepare 2m 10s (not counted) · install 1m 34s · ready 0m 10s · sign-in 0m 20s · connect 0m 00s · home 0m 00s · software 0m 00s · agent 0m 47s · runtime 4m 00s |
| 2026-12-10T18:31Z | 669a3ff67ad5 | pass | 6m 32s | prepare 5m 07s (not counted) · install 1m 34s · ready 0m 08s · sign-in 0m 14s · connect 0m 00s · home 0m 00s · software 0m 00s · agent 0m 47s · runtime 3m 45s |
