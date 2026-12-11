# CI latency on the ARC runners (R25), 2026-12-01

Times are wall clock from the GitHub Actions job records and job logs.

| Run | Layout | `cluster` job | CodeQL | `contracts` result | `ci-gate` |
| --- | --- | --- | --- | --- | --- |
| 46532655773 | 3 vCPU workers, no caches, CodeQL inside `cluster` | 55.7 min | 37 min | 56 min | 57 min |
| 46685996365 attempt 2 | 7 vCPU workers, warm cargo cache, CodeQL inside `cluster` | 21.2 min | 14.1 min | about 22 min | 22.5 min |
| 46721441066 | CodeQL in its own `codeql` job | 9.2 min | 16.7 min (job) | 10.6 min | 18.3 min |
| 46727698289 attempt 3 | Two 2-CPU runners per worker, mise tools on the cache volume | 8.6 min | 16.6 min (job) | 10.0 min | 18.0 min |

Last run in detail:

- `mise-action` step: 34-59 s per job, down from about 3 min (742 MB GitHub cache download).
- `cluster`: Rust 1.8 min, web 1.2 min, `api` and `test-db` 1.4 min, `test-tasks-cluster` 2.6 min (VAL-7: `gen:api` twice through Okteto).
- `codeql` job: Rust database create 7.4 min (of which the extractor's crate graph load 5.6 min), finalize 3.6 min, Actions and JavaScript analysis 1.2 min, Rust analysis 4.4 min.

Cause of the CodeQL time: the Rust database holds the type signatures of all 393 crates in
`Cargo.lock` (156 MiB of relations, 42 MiB source archive) for 1648 lines of project Rust code.
`rust.cargo_features=default` saved 11 % in a local test and was not adopted.

Known limitation: the first job after a mise version change can fail with
`mv: cannot create regular file '/cache/armoury/mise/bin/mise': File exists` when two jobs install
the mise binary at the same time. A rerun passes.

Resolved 2026-12-11: ARC jobs no longer use `mise-action`. `mise-tasks/ci/mise-binary` keeps each
mise version in `$MISE_DATA_DIR/self/<version>/`, so a job that wants another version never replaces
the file that a parallel job runs (CI run 48643152216, `e2e` attempt 1).
