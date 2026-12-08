# Sprint Change Proposal 2026-12-08: the heavy Rust gate steps run on Okteto

- Status: approved by Daniel, 2026-12-08 (one answer for the batch). Not built yet: the build starts when the
  scale-anchor run of DW-111 ends, because its image builds and test containers load the same lab.
- Trigger: DW-116. On 2026-12-08 the Rust build folder of the workstation reached 27 GiB and a Story 3.1
  build session stopped with `ENOSPC`. Daniel chose option B: move `check:test-db` and the local CodeQL
  check to Okteto, and keep `check:fast` on the workstation.
- Mode: batch. One approval covers section 4.
- Scope: moderate. Two gate steps change where they run. No product code, no story and no AC changes.
  It is a mechanism change of Agent Readiness, so only Daniel's explicit decision authorises it.

## 1. Issue summary

`docs/agent-readiness.md` says: "`mise run check` is the handoff gate on the workstation". Okteto builds
the images and runs the dev control plane and the browser tests. But two heavy steps compile the Rust
workspace on the workstation:

- `check:test-db` builds the control plane and its database test program, then runs 132 tests against a
  database Pod through a port-forward.
- `check:codeql` (local) builds a CodeQL database for Rust in its own build folder.

Each agent stage runs them, so the workstation holds several builds. Change `build: keep a build small
on disk` (2026-12-08) already made one build small (2.1 GiB, was 5.9 GiB) and gave the folder a limit.
This proposal removes the two heaviest builds from the workstation.

One more fact supports the move: on 2026-12-08 a `check:test-db` run failed 91 of 132 tests with
connection resets while another task used the same workstation. The port-forward is the weakest part
of that step.

## 2. Impact analysis

| Area | Impact |
| --- | --- |
| Epics, PRD, architecture, UX | No change. |
| `docs/agent-readiness.md` | New decision SD-22. The gate table says where each step runs. D7 ("no local container") already allows an `okteto test` container. |
| `mise-tasks/check/test-db` | Runs the tests in an `okteto test` container that reaches the database Pod inside the cluster. No port-forward. |
| `mise-tasks/check/codeql` | The local call runs in an `okteto test` container. `ci:codeql` on the ARC runners does not change. |
| `okteto.yaml`, `control-plane/Dockerfile` | Two new test containers and one image stage with the gate tools. |
| `check:fast`, `jj push` | No change: no cluster is necessary. |
| CI | No change. `ci:cluster` and `ci:codeql` already run on the cluster runners; they keep the direct call. |
| Task tests | `cluster-context.test.mjs` (the explicit context rule, D3) and `check.test.mjs` get the new calls. |
| Workstation | Holds the build of `check:rust` and `check:test-rust` only. |
| Lab | Needs CPU and a cache volume for the build. The Okteto Resource Manager must not shrink the request (DW-111). |

## 3. Approach

Direct adjustment of two tasks. The pattern exists: `gen:api` runs its generator as an `okteto test`
container and takes the result back as an artifact.

- **Effort:** small to medium. The work is in the test container (tools, cache, source upload), not in
  the tests.
- **Risk:** medium for speed. A warm local `check:test-db` takes about 9 minutes; the lab can be slower.
  The build measures it before the old path goes away.
- **Kept:** the same nextest profile, the same test database Pod manifest, the same JUnit file name.

Options that were not chosen: (A) keep both steps local with the size limit; (C) move every Rust step,
which makes `jj push` need the cluster.

## 4. Changes

### 4.1 `docs/agent-readiness.md`

- New row SD-22: "`check:test-db` and the local `check:codeql` run in `okteto test` containers. The
  workstation compiles Rust for `check:rust` and `check:test-rust` only (DW-116). Decided by Daniel,
  2026-12-08."
- "Aggregate gate": the sentence about the workstation names the two steps that run on Okteto. The
  `test-db` and `codeql` rows of the table say "in an `okteto test` container (SD-22); direct in CI".
- The JUnit table: `rust-db.xml` returns as an `okteto test` artifact for a local run.

### 4.2 `control-plane/Dockerfile` and `okteto.yaml`

- A new image stage `gate` on the pinned Rust image: `cargo-nextest`, Syft and Grype (the tests run
  both), and the CodeQL CLI. Each tool has the version of `mise.toml` and a checksum, as Syft and Grype
  have today. `check:pins` then compares the versions, as it does for Syft and Grype.
- `test.test-db`: runs `cargo nextest run --profile ci-db --workspace --locked` with `DATABASE_URL` set
  to the database Pod inside the cluster. `caches`: the Cargo registry and the build folder.
  `artifacts`: the JUnit file.
- `test.codeql`: runs the same database-create and analyse commands as the task does today. `caches`:
  its build folder. `artifacts`: the SARIF files, so the dismissal check stays in the task.
- Each container has an explicit CPU and memory request, and the annotation
  `dev.okteto.com/resource-manager: "false"`, so that a past run cannot change the request (DW-111).

### 4.3 `mise-tasks/check/test-db`

1. Create the run-unique database Pod and wait for Ready, as today.
2. Read the Pod IP. Do not start a port-forward.
3. With `CI` set: run `cargo nextest` directly, as today (the ARC runner is inside the cluster).
   Without `CI`: run `okteto test test-db` with the explicit context, namespace and a unique name, and
   pass the database address.
4. Copy the returned JUnit file to `rust-db.xml`.
5. Delete the Pod on every exit, as today.

### 4.4 `mise-tasks/check/codeql`

Without `CI`, the database create and analyse commands run through `okteto test codeql`. The rule on
`query-filters`, the dismissal check and the result report stay in the task and read the returned
SARIF files. `mise-tasks/clean` no longer removes a local CodeQL build folder.

### 4.5 Tests and documents

- `mise-tasks/cluster-context.test.mjs`: the `test-db` and `codeql` cases expect an `okteto test` call
  with `--context` and `--namespace`, and no `cargo` call without `CI`.
- `mise-tasks/check/chart.test.mjs`: the list of allowed Okteto settings, if a `--var` is new.
- `AGENTS.md`, "Development loop": `check:test-db` and `check:codeql` need the Okteto context and build
  nothing on the workstation.
- `deferred-work.md`: DW-116 resolved when the criteria below hold.

## 5. Open points for the build (each one is settled by a measurement, not by a guess)

1. **Source upload.** `okteto test` sends its `context` folder to the container. The folder must hold
   the workspace without `target`, `node_modules` and `web/build`. `gen:api` uses a scratch folder,
   because Okteto runs `git` inside a Git repository; the build checks if that rule matters here.
2. **Cache size.** The build folder moves to a cache volume. It needs the same limit rule as the
   workstation (`clean --if-above`), or the volume fills.
3. **Speed.** Measure a cold and a warm run of each step. If a warm `test-db` run takes more than
   20 minutes on the lab, report it before the local path is removed.
4. **Syft, Grype and `go` in the container.** The served tests run the pinned Syft and Grype. Their
   versions in the image must equal `mise.toml`.
5. **A lab without capacity.** When the cluster cannot schedule the container, the step fails with a
   clear message. It does not fall back to a local build without a word.

## 6. Handoff and success criteria

- **Scope class:** moderate; one change by the agent after approval, outside a story.
- **Success:**
  - `mise run check:test-db` passes 132 tests with no `cargo` process on the workstation.
  - `mise run check:codeql` gives the same results as the CI `codeql` job on the same commit.
  - `mise run check:fast` and `jj push` work with the cluster unreachable.
  - A warm run of each step is measured and recorded in DW-116.
  - CI is green with no workflow change.
