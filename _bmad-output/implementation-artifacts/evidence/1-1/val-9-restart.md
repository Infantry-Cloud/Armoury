# VAL-9: dev loop, stop, restart and edit again (recorded 2026-11-30)

Test Architect observation record, jj change `roqpuyym`. The procedure ran from `/tmp/val-9-run.sh` with `mise exec --`.
Script output: `val-9-restart-observation.log` (runs 1-2) and `val-9-restart-observation-2.log` (runs 3-4).
Dev logs: `val-9-run1-dev.log` to `val-9-run4-dev.log`. Every source edit was temporary and was reverted.

| Run | What happened | Result |
| --- | --- | --- |
| 1 (15:42) | `mise run dev`: chart deployed (`STATUS: deployed`); Pods run Okteto Registry images with `@sha256:`; the control plane runs `armoury-control-plane-dev`; `GET /` 200 `text/html` `<title>Armoury</title>`; `GET /api/v1/healthz` `{"status":"ok"}` | PASS |
| 1, edit 1 | Message changed to `control plane listening (val-9 edit 1)`: only `armoury v0.1.0` compiled, 3.86 s; the new message was logged; revert rebuilt `armoury` only | PASS |
| 1, stop | SIGTERM to `okteto up`: it stopped; dev mode stays active (`armoury-control-plane` replicas 0) | as expected |
| 2 (16:01) | Restart failed: `helm upgrade` conflict `conflict with "okteto" using apps/v1: .spec.replicas`, `Error deploying application` | **FAIL (defect)** |
| fix | The control-plane chart no longer sets `replicas` (Kubernetes default 1), so Helm does not reclaim the field that `okteto up` sets to 0 | change `roqpuyym` |
| 3 (16:09) | Restart with dev mode still active: chart deployed; healthz ready in 60 s | PASS |
| 3, edit 3 | Only `armoury v0.1.0` compiled, 3.27 s; new message logged | PASS |
| 4 (16:10) | Stop, then restart again: chart deployed; healthz ready in 80 s | PASS |
| 4, edit 4 (first edit after restart) | Only `armoury v0.1.0` compiled, 3.66 s; new message logged | PASS |

Across runs 1, 3 and 4 the only `Compiling` lines are `armoury v0.1.0` and, at the first start of run 1, `armoury-httpapi v0.1.0`: no dependency crate rebuilt.
`pgrep -x` found none of `docker`, `dockerd`, `podman`, `containerd`, `colima`, `kind`, `postgres` and `buildkitd`, before run 1, before run 3 and after run 4.
In run 3, one `GET /` got a connection reset while `cargo watch` restarted the server, 4 s after healthz first answered. The next healthz call returned `{"status":"ok"}`.

The fresh-install case of the chart fix: `chart-replicas-fix-ci-e2e.log` (`ci:e2e` exit 0, smoke test 1 passed, namespace deleted).
