---
title: 'Story 2.3: Central SBOM generation with Syft'
type: 'feature'
created: '2026-12-05'
status: 'done'
baseline_commit: 'd692bb7467cc2a13f6cd4d617a959b1dfeec2002'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-3-central-sbom-generation-with-syft'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Story 2.2 records image digests as artifacts, but nothing knows what is inside them. Grype (Story 2.4), Home coverage (2.9) and Software (2.11) need one SBOM per image, made the same way for the whole fleet.

**Approach:** A new `tools` module runs pinned CLIs (timeout, stderr capture). An `inventory` River job per artifact runs `syft <ref> -o syft-json` with the connection's credentials in the environment, stores the SBOM content-addressed in the object store, indexes its packages and appends `sbom.generated` to the ledger. A failure marks the artifact `sbom_failed` and retries with backoff. A bounded `sbom` queue limits concurrent Syft runs.

## Boundaries & Constraints

**Always:**
- The enumeration transaction that records an image also enqueues its SBOM job when the artifact has no SBOM in state `done` (new or earlier artifacts); the job is unique per artifact while not finalised (ARCH4).
- Syft runs with a cleared environment: only `HOME`, `TMPDIR` and the working folder (one temporary folder per run, removed after), `SYFT_CHECK_FOR_APP_UPDATE=false`, `SYFT_REGISTRY_AUTH_AUTHORITY`, `SYFT_REGISTRY_AUTH_USERNAME`/`_PASSWORD` or `SYFT_REGISTRY_AUTH_TOKEN`, and `SYFT_REGISTRY_INSECURE_USE_HTTP=true` for an `http` connection. No configuration file of the host is read. Argv holds no secret.
- Argv: `registry:<host>/<repository>@<digest> -o syft-json --platform linux/amd64`, so a multi-platform index gives the same SBOM on every node.
- The Syft version comes from the SBOM's own `descriptor.version`. The SBOM object key is `sha256/<hex>` of its bytes (`blob::Store::put_content`); the ledger entry has `payload_digest` `sha256:<hex>`, `tool_versions` `{"syft": "<v>"}` and a payload with artifact ID, image digest, object key and package count.
- Success commits in one transaction: SBOM row `done`, packages replaced, ledger entry. A failure stores the reason (stderr tail, at most 500 bytes, secrets redacted with `Failure::redacted`).
- Retry: `backoff` of `enumerate.rs` (1 min, doubled, at most 1 h); never discarded (`max_attempts` 32767, the last attempt snoozes, as in Story 2.2).
- Syft timeout 20 min, job timeout 25 min; shutdown cancels the run and kills Syft.
- `inventory.sboms` calls `evidence.enable_history`; `inventory.sbom_packages` carries the "not evidence" marker (rebuildable from the stored SBOM, whose digest is in the ledger).

**Never:**
- No API operation, UI or count for SBOMs (Home coverage is Story 2.9, Software detail 2.11); no Grype (2.4), no re-enumeration schedule (2.5), no package archives or OCI artifacts (2.6 to 2.8).
- No SBOM from outside the control plane: no endpoint takes an SBOM, and only the worker writes `inventory.sboms`.
- No `unwrap`/`expect` outside tests; no edit of generated code.

**Decisions (unattended, 2026-12-05):**
- "Visible as a coverage gap" means the stored `sbom_failed` state with its reason, which Story 2.9 counts ("coverage … failed") and shows. This story adds no API or UI.
- "Keyed by digest" means the content-addressed object key (ARCH32). An image digest under two connections gets two SBOMs (`ponytail:` one Syft run each; upgrade path: reuse a `done` SBOM of the same digest).
- Workers: Helm value `sbom.workers` (empty default) sets `ARMOURY_SBOM_WORKERS`; when unset, `std::thread::available_parallelism()` (it reads the cgroup CPU quota), at least 2. The control-plane chart defaults gain `limits.cpu: "2"` and `limits.memory: 2Gi` (Syft shares the container memory), so the default is 2 workers.
- The root file system stays read-only: an `emptyDir` at `/tmp` (`sbom.scratchSizeLimit`, default `20Gi`) holds Syft's layer downloads.
- Syft 1.57.2: the image pins the release archives by SHA-256 from `syft_1.57.2_checksums.txt` (amd64 and arm64) and checks them with `sha256sum -c`; `mise.toml` pins the same version (`aqua:anchore/syft`) for the tests and the gate.
- Risk `normal`: SBOM generation is not authentication, authorisation, identity, signing or tamper evidence (the ledger is Story 2.1), and `flow.json` does not list 2.3.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| New image | enumeration records `a@sha256:…` | one SBOM job; SBOM stored, packages indexed, one `sbom.generated` | N/A |
| Known image, no SBOM | re-enumeration of an artifact from before this story | job enqueued once (unique) | N/A |
| Known image, SBOM `done` | re-enumeration | no job | N/A |
| Syft exits non-zero | manifest unknown, 401 | `sbom_failed`, reason, retry after 1, 2, 4 … 60 min | artifact kept |
| Syft hangs | past 20 min | process killed, `sbom_failed` "timed out" | retried |
| Echoed secret | Syft stderr holds the password or token | reason shows `[redacted]` | N/A |
| Later success | after `sbom_failed` | row `done`, reason cleared, ledger entry | N/A |
| Connection deleted | artifact without connection | `sbom_failed` "connection deleted"; job completes, no retry | artifact kept |

</frozen-after-approval>

## Code Map

- `control-plane/src/inventory/enumerate/record.rs` -- `record_image` upserts an artifact (returns id only when inserted or tags changed: read the id otherwise); enqueue `Sbom { artifact_id }` with `ctx.client()` (riverqueue 0.5 `WorkContext::client`) `.insert(..).tx(&mut transaction)`; `repository()` needs the client passed from `enumerate.rs::run`.
- `control-plane/src/inventory/enumerate.rs` -- pattern to copy for the new worker: `JobArgs` attrs, `backoff`, last-attempt `Snooze`, `WorkCancelled` on the cancellation token, `Failure` + `redacted` secrets.
- `control-plane/src/inventory/discovery.rs::Session::open` -- gives the registry base URL and `RegistryAuth` (Basic, Bearer from ECR/Google exchange, Anonymous); add `Session::pull_access()` -> (authority `host[:port]`, http?, auth) for Syft. `store.target(id)` and `keys.open` give target and credentials (see `Enumerator::run`).
- `control-plane/src/inventory/mod.rs` -- `Failure::new`, `redacted`, `Credentials::secrets`, `Inventory` (add the `blob::Store`), one `thiserror` `Error` (add `Tool`, `Blob`).
- `control-plane/src/evidence/mod.rs::{Fact, append}` -- add `payload_digest: Option<String>` and `tool_versions: serde_json::Value`; existing callers pass `None` and `json!({})`.
- `control-plane/src/blob/content.rs::put_content` -- returns `sha256/<hex>`; idempotent.
- `control-plane/src/main.rs:128-142` -- add the `Sbom` worker and queue `sbom` with `QueueConfig::new(workers)`; read `ARMOURY_SBOM_WORKERS`, `ARMOURY_SYFT` (program, default `syft`; tests only).
- `control-plane/migrations/0010_sboms.sql` (new), `postgres/migrate.rs::grant` (line ~216: app `SELECT, INSERT, UPDATE, DELETE` on the two tables).
- `control-plane/Dockerfile` -- new `syft` stage (debian, `TARGETARCH`, `sha256sum -c`); copy `/usr/local/bin/syft` into the `dev` and runtime stages.
- `charts/armoury/charts/control-plane/{values.yaml,templates/deployment.yaml}`, `charts/armoury/{values.yaml,templates/_storage.tpl or _helpers.tpl (armoury.settings)}`, `README.md`; render tests in `mise-tasks/check/chart*.test.mjs` with `chart-render.mjs`.
- `control-plane/tests/blackbox/{registry_stub.rs,mod.rs}` -- stub has manifest `HEAD` only; add a real image (manifest by digest, config and one uncompressed tar layer with `lib/apk/db/installed`) in a new `blackbox/registry_image.rs` (stub is 372 lines). Served-binary tests that count `river.river_job` rows filter `kind = 'inventory.enumerate'` (corrected, not weakened).
- `mise.toml` (+ `mise.lock`) -- `"aqua:anchore/syft" = "1.57.2"`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `control-plane/migrations/0010_sboms.sql`, `postgres/migrate.rs` -- `inventory.sboms` (artifact_id PK FK, status `done`/`sbom_failed`, object_key, sbom_digest, syft_version, package_count, failure_reason, failed_at, generated_at; CHECKs per status), history; `inventory.sbom_packages` (artifact_id FK cascade, name, version, package_type, purl; indexes on name and purl), marker; grants -- AC 1, 2, 3
- [x] T2 new `control-plane/src/tools/mod.rs` -- `run(Invocation { program, args, env, timeout, workdir })` -> stdout and stderr tail; `env_clear`, `kill_on_drop`; errors `Spawn`, `TimedOut`, `Exit { code, stderr }`; unit tests with a shell-script fake -- AC 1, 3
- [x] T3 new `control-plane/src/inventory/sbom/{mod.rs,store.rs}` -- `Sbom` job args and worker (target and credentials, `pull_access`, Syft env and argv, parse `descriptor.version` and `artifacts[]`, `put_content`, one success transaction; failure row and backoff; deleted connection); `workers()` default -- AC 1-4
- [x] T4 `enumerate.rs`, `enumerate/record.rs`, `discovery.rs`, `evidence/mod.rs`, `inventory/mod.rs` -- enqueue in the enumeration transaction; `pull_access`; `Fact` fields -- AC 1, 2
- [x] T5 `control-plane/src/main.rs` -- worker, `sbom` queue, workers setting, Syft program -- AC 4
- [x] T6 `control-plane/Dockerfile`, `mise.toml`, `mise.lock` -- pinned, checksum-verified Syft 1.57.2 -- AC 1
- [x] T7 `charts/armoury/` -- `sbom.workers`, `sbom.scratchSizeLimit`, `/tmp` `emptyDir`, control-plane limits, README (workers, memory, air-gap: Syft reaches only the connection's registry) -- AC 4
- [x] T8 tests (AC-to-test), `AGENTS.md` layout (`tools/`, `inventory/sbom/`), `deferred-work.md`

**Deferred work this story owns or touches:** DW-82 (accepted; the SBOM job copies the never-discarded pattern: extend its Detail), DW-80 item (5) and DW-59 (`control-plane/tests/`: only `blackbox/registry_stub.rs` and `mod.rs` change, not the listed parsers).

**Acceptance Criteria:**

1. **Given** a discovered image digest without an SBOM **When** the SBOM job runs **Then** the `tools` module runs the pinned Syft CLI (`syft <ref> -o syft-json`) with registry credentials in per-invocation env, a timeout and stderr capture (FR2, ARCH7) **And** the SBOM is stored in the object store via the `blob` module, keyed by digest, with the Syft version recorded **And** the pinned Syft binary is added to the control-plane image and verified against its published checksum (ARCH7) **And** Syft runs only in the control plane; no SBOM produced elsewhere is used (ARCH31, NFR12).
2. **Given** a successful SBOM **When** it is stored **Then** its packages are indexed for querying, and an evidence entry records digest, SBOM content hash and Syft version.
3. **Given** Syft fails or times out **When** the job ends **Then** the artifact is marked `sbom_failed` with the captured reason and retried with backoff; it stays visible as a coverage gap, not dropped.
4. **Given** many pending images **When** SBOM jobs run **Then** they use a bounded worker pool so the control plane stays responsive; the default worker count is the CPU limit of the control-plane pod, at least 2 (Helm value, PROC2).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `tools/tests.rs::{a_run_past_its_timeout_is_killed_and_reported, dropping_a_running_run_kills_the_tool, only_the_given_environment_reaches_the_tool, stderr_is_captured_on_failure, a_secret_cut_by_the_tail_leaves_no_fragment, a_missing_program_is_a_spawn_error, a_bare_name_is_located_on_the_given_path}`; `inventory/sbom/tests.rs::{syft_gets_credentials_in_env_never_in_argv, the_image_and_the_gate_pin_the_same_syft, the_sbom_gives_the_syft_version_and_its_packages, a_start_removes_the_run_folders_a_killed_process_left}`; `inventory/sbom/syft/tests.rs::the_platform_is_amd64_when_the_index_has_it_else_its_first_child`; `tests/sbom.rs::an_image_gets_an_sbom_from_the_pinned_syft` (served binary, registry stub with a real image, real Syft, S3 stub: object under its content key, Syft version stored); `tests/sbom.rs::enumeration_enqueues_one_sbom_job_per_image_without_one`; `tests/sbom_runs.rs::syft_on_path_makes_the_sbom`; review check: no operation in `api/openapi.yaml` takes an SBOM (no API change in this story) | unit, served binary + DB | pass (`check:test-rust` 121/121, `check:test-db` 80/80 on the final code; dev: 75 SBOMs `done`) |
| 2 | `tests/sbom.rs::an_image_gets_an_sbom_from_the_pinned_syft` (packages rows; ledger entry digest, `payload_digest`, `tool_versions`); `inventory/sbom/syft/tests.rs::package_values_fit_the_database_and_its_indexes` | served binary + DB, unit | pass |
| 3 | `tests/sbom_failures.rs::{a_failing_syft_marks_sbom_failed_and_retries (no history after three same failures, no password in `river_job.errors`), a_later_success_clears_sbom_failed (run folders removed), a_deleted_connection_ends_the_job_with_its_reason}`; `tests/sbom_runs.rs::an_object_store_outage_marks_sbom_failed_until_it_recovers`; `inventory/sbom/tests.rs::{a_secret_in_stderr_is_redacted, unreadable_credentials_and_a_late_attempt_read_plainly}`; `inventory/sbom/syft/tests.rs::a_reason_is_the_same_on_every_attempt`; `tools` timeout test | served binary + DB, unit | pass |
| 4 | `inventory/sbom/tests.rs::{workers_default_to_the_cpu_limit_and_at_least_two, the_insert_options_pin_queue_uniqueness_and_attempts}`; `tests/sbom_runs.rs::{one_worker_runs_one_syft_at_a_time, zero_sbom_workers_refuse_to_start}`; `mise-tasks/check/chart-sbom.test.mjs::sbom workers, scratch volume and limits` (`3Gi`, `workers: 0` rendered) | unit, served binary + DB, chart render | pass (`check:test-tasks` 70/70, `check:test-db` 80/80; dev: 2 concurrent Syft runs under the 2-CPU limit) |

## Implementation Notes

## Spec Change Log

- 2026-12-05 -- Unattended: kept all goals at the step-1 scope check (one user goal; the four ACs in `epics.md` set the scope).
- 2026-12-05 -- Unattended: the intent gaps (where `sbom_failed` is visible, the meaning of "keyed by digest", the worker default, the scratch volume and limits, the platform of a multi-platform index, risk) took the recommended option; recorded under Decisions. Spec about 3,500 tokens, inside the 4,000 target.
- 2026-12-05 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-05 -- Linear: tasks T1-T8 published as INF-210 to INF-217 under INF-33 (Todo, Epic 2 milestone); INF-33 moved to In Progress; `plan --check` exit 0 before and after.

- 2026-12-05 -- Build: the worker settings live in the control-plane subchart (`control-plane.sbom.workers`, `control-plane.sbom.scratchSizeLimit`, set as container env and the `/tmp` volume), because the subchart Deployment cannot read umbrella values; README documents both.
- 2026-12-05 -- Build: the chart render test is `mise-tasks/check/chart-sbom.test.mjs` (`chart.test.mjs` is at 432 lines); the served failure tests are `tests/sbom_failures.rs` with the SBOM helpers in `tests/blackbox/sbom.rs`; `tests/blackbox/database.rs` made `Store::object_store` public so a test reads the stored SBOM. No listed DW-59 parser changed.
- 2026-12-05 -- Build: `failed_at` is when the current failure reason first showed: a retry with the same reason writes no row change and so no history version (hourly retries would add one each). A failure never overwrites a `done` SBOM. The failure tests use a fake Syft script (echoes the password from its env); the later success swaps it for the real Syft.
- 2026-12-05 -- Build: added `inventory::Error::Detached` (a job without its River client cannot enqueue) and `Failure::redacted_tail` (redacts first, then keeps the last 500 bytes); `tools::Output` holds stdout only, since stderr matters only on a failure. `tools::locate` resolves `syft` on the control plane's own PATH, since Syft's cleared environment has none.
- 2026-12-05 -- Build, dev environment: `mise run dev:migrate` built both images (Syft 1.57.2 archive `sha256sum -c` OK), the migration Job completed, `readyz` 200 at schema 10. An edit of the `ghcr.io` `stefanprodan/podinfo` connection enqueued 143 `inventory.sbom` jobs (one per artifact, queue `sbom`); a second edit kept 143 (unique). The running `okteto up` container still had the earlier dev image without Syft, so all 143 show `sbom_failed` "Syft could not run: the tool did not start: No such file or directory"; restart `mise run dev` to load the new dev image, then the jobs succeed on their next retry (at most 1 h, or set them due).
- 2026-12-05 -- Review fix G1: the worker reads the digest's manifest through the session (`Registry::manifest`, oci-client, same auth; a failure is a registry failure); an index gets `--platform linux/amd64` when it has that child, else its first child's `os/arch[/variant]`; a single image manifest gets no `--platform`. README updated.
- 2026-12-05 -- Review fix G2: before redaction, Syft's `[NNNN] ` line prefix is stripped and the run folder path reads `<run folder>`, so the same failure stores the same reason.
- 2026-12-05 -- Review fix G3: after a cut, `tools::read_tail` drops the partial first line of the kept tail (all of it when it has no newline).
- 2026-12-05 -- Review fix G4: `serve` removes every `armoury-syft-*` folder under the temp folder before the queue starts (`inventory::sweep_run_folders`, warns on failure). Served tests give each server its own `TMPDIR` so the sweep never touches another test's run.
- 2026-12-05 -- Review fix G5: control-plane `limits.memory` default `3Gi`; README: without a CPU limit the default worker count is the node's CPU count.
- 2026-12-05 -- Review fix G6: the Deployment renders `ARMOURY_SBOM_WORKERS` for any non-empty value, `0` included (nil guarded); chart test for `0`.
- 2026-12-05 -- Review fix G7: README air-gap text names the layer hosts (Docker Hub CDN, ECR S3 layer bucket, `pkg-containers.githubusercontent.com`) to add to `networkPolicy.extraEgress`.
- 2026-12-05 -- Review fix G8: `ARMOURY_SYFT` renamed `ARMOURY_TEST_SYFT` (warns when set); `serve` logs an error when the located Syft is not a file and starts anyway (made a warning after the review: an ERROR at start failed `sign_in.rs::a_session_lookup_without_the_database_fails_closed_with_an_error_log`, which requires no error before its request; test unchanged).
- 2026-12-05 -- Review fix G9: a `credentials_unreadable` registry failure stores its message alone; the dead `Error::Keyring` arm of `reason()` is gone.
- 2026-12-05 -- Review fix G10: `generate` runs under the worker's own 24 min timeout; expiry is `Error::Late` (new variant), stored through `failed` as "SBOM generation did not finish within 24 min and was stopped".
- 2026-12-05 -- Review fix G11: `parse` removes `\0` from name, version, type and purl, stores a purl above 2,000 bytes as NULL, skips a package whose name is above 2,000 bytes, and warns with the count of changed packages (migration 0010 unchanged).
- 2026-12-05 -- Review fix G12: new `tests/sbom_runs.rs` (one worker, no overlap; `ARMOURY_SBOM_WORKERS=0` refused; Syft on PATH; object store outage then recovery); run folders checked gone in `a_later_success_clears_sbom_failed`; no history and no password in `river_job.errors` in `a_failing_syft_marks_sbom_failed_and_retries` (its fake now prints Syft's prefix and the run folder; the argv assertion now expects no `--platform` for the single-manifest stub image, per G1); `tools` drop-kills test; `tests/sbom.rs` uses a plain `UPDATE`.
- 2026-12-05 -- Review fix G13: the stub's manifest and blob routing moved to `registry_image.rs` (`Served`; `registry_stub.rs` 389 lines); enumeration unit tests moved to `enumerate/tests.rs` (`enumerate.rs` 280 lines); `Workdir` precedes `Generator`. New Syft unit tests live in `inventory/sbom/syft/tests.rs`.
- 2026-12-05 -- Review fix G14: the pin test checks the Dockerfile `SYFT_SHA256_*` against `mise.lock`'s linux-x64 and linux-arm64 Syft checksums and the locked version against `mise.toml` and the Dockerfile.
- 2026-12-05 -- Unattended: review finding G1 (no `linux/amd64` variant) touched the frozen Argv rule; it took the recommended fix (read the manifest, then pick the platform) instead of a loopback, because the rule's stated purpose (the same SBOM on every node for a multi-platform index) holds and only images that failed before now get an SBOM. The frozen block is unchanged.
- 2026-12-05 -- Unattended: the review patches were applied by a fresh worker (the subagent tool has no resume action). Its `cargo fmt --all` reformatted the generated server crate; `mise run gen:api` rewrote it, and the diff of `httpapi/server/generated`, `auth/generated` and `web/src/lib/api` is empty again.
- 2026-12-05 -- Unattended: 4 findings deferred into existing entries (DW-86 scratch eviction, DW-40 proxy and CA for Syft, DW-81 exchanged-token redaction) and one new entry from the dev check (DW-87: signatures and attestations enumerated as images); 4 rejected; the rest patched (Review Triage Log).
- 2026-12-05 -- Verification after the review patches: `mise run check` all steps passed (`test-rust` 121/121, `check:web` 413/413, `api` generated code matches); `mise run check:test-db` 80/80; `mise run check:test-tasks` 70/70. Not run: `check:codeql`, `ci:e2e`, `mise run e2e` (close stage).
- 2026-12-05 -- Dev environment (`mise run dev`, `readyz` 200 at schema 10; the dev Pod sources hash the same as the local tree and the binary is newer than every source file). The running `okteto up` container still had the dev image from before this story, so Syft 1.57.2 was installed into it by `kubectl exec` at `/usr/local/bin/syft` from the release archive after `sha256sum -c` (the same file and sum as the Dockerfile; the next `okteto up` uses the new dev image). The 143 waiting SBOM jobs were made due by SQL. Result: 75 artifacts `done` (Syft 1.57.2, 8,040 packages with purls, 75 `sbom.generated` entries with distinct `payload_digest` and `{"syft": "1.57.2"}`); 68 `sbom_failed` with plain reasons, 43 cosign signatures ("unsupported layer media type") and 25 attestation manifests ("missing architecture or OS"), which are OCI artifacts, not images (DW-87). At most 2 Syft runs at a time: the container's cgroup `cpu.max` is `200000 100000` (2 CPUs, the new chart limit, which `okteto up` keeps; `nproc` 4), so finding 46 is settled: the dev container now builds on 2 CPUs. Syft argv in `ps` held only the reference, `-o syft-json` and `--platform` for indexes; no credential. History rows stayed at one version per state change (143 for 143 artifacts).
- 2026-12-05 -- Status `done` (Build complete); sprint status `review`. Linear: INF-33 and its tasks INF-210 to INF-217 moved to In Review, each with an activity note (story comment `5f35ba53`, marker `in-review:vtoqlyvu`); `plan --check` exit 0 before and after. The close stage runs next.
- 2026-12-05 -- Close stage on `f76497c7b71b`: `mise run check` exit 0; `api/v1/readyz` 200 at schema 10; dev Pod sources hash the same as the local tree; `mise run e2e` 43/43. Pushed `develop` (`ada36c548e92` to `f76497c7b71b`). CI run 47510768867: `fast` passed; `codeql` failed with 2 `rust/cleartext-logging` results in `inventory/sbom/tests.rs:126,130` (assertion messages printed the redacted stderr); `cluster` failed with "Disk quota exceeded" on `/cache/armoury/cargo-target` while it linked the test binaries.
- 2026-12-05 -- Close fix (change `xqssoqzk`, `9d45fc43d3b7`): the two assertions keep their conditions and lose their messages. `mise run check:codeql` no results; `mise run check` exit 0; `mise run e2e` 43/43 (the served binary is unchanged: the file is `#[cfg(test)]`). Pushed `develop` to `9d45fc43d3b7`.
- 2026-12-05 -- BLOCKED: CI run 47512902105 on `9d45fc43d3b7` is red. `fast` passed; `cluster` (job 145651994031), `codeql` and `e2e` failed in the `mise-action` step: "Failed to install core:rust@1.100.0: Disk quota exceeded (os error 122) at path /cache/armoury/xdg/mise/…". The ARC shared cache volume (GitOps devops/arc) is full; no repository task ran. Likely cause: this story's `tokio` features (`process`, `io-util`) gave new Cargo unit hashes for most crates, and nothing prunes old units in `/cache/armoury/cargo-target`. Story stays `review`; it closes after Daniel frees the volume and a rerun of `ci-gate` is green.
- 2026-12-05 -- Unattended: the close stage stopped at the red `ci-gate` (the "Unattended loop" rule: stop and report when a stage cannot finish without a green check). Rejected options: a third push (the volume is still full, and only one push per close), a workflow step that deletes the shared cache (a CI design and devops/arc change), and `done` on a red result. The infrastructure defect is DW-88 (high, owner Daniel). After Daniel frees the volume and reruns run 47512902105 green, the close stage resumes: `sprint-status.yaml` and Linear `done`, CI run record, deferred-work close, `mise run clean`.
- 2026-12-05 -- Unattended (continue message): checked again through the GitHub Actions MCP; no new run or rerun exists, and run 47512902105 is still red. The recommended option stays "stop and report": the agent has no write access to Actions and no permission to clear the devops/arc cache volume (AGENTS.md D3), and the rule never allows `done` on a red result.
- 2026-12-05 -- Unattended (second continue message): no new run or rerun; run 47512902105 is still red (attempt 1). Same decision: the stage stays stopped at the DW-88 blocker.
- 2026-12-06 -- Daniel grew the ARC cache PVC `arc-runners-cache` from 20Gi to 60Gi (GitOps `devops/arc/values.yaml`, his push); Argo CD `arc-ops-microcloud-k8s` Synced and Healthy; `/cache` 60G, 21G used. DW-88 lowered to medium (pruning still open). Unattended: the agent cannot rerun a job (read-only Actions access), so it pushed `develop` forward to this record change (`zwtslqut`) for a new `ci-gate` run (jj-vcs.md: after a red job, push `develop` again).
- 2026-12-06 -- Close stage resumed on `94d6fc4bc4fa` (`develop`, change `zwtslqut`; `@` empty, so this is the final patch): `mise run check` exit 0 (`test-rust` 121/121, `check:web` 413/413, `api` generated code matches). `mise run dev` restarted the dev Pod on the new dev image (Syft 1.57.2 on `PATH`); `localhost:8080/readyz` and `/api/v1/readyz` 200 at schema 10; the dev Pod sources hash the same as the local tree, and the binary started after the newest source file; `mise run e2e` 43/43. Dev data unchanged: 75 SBOMs `done` (8,040 packages), 68 `sbom_failed` (DW-87). CI run 47595080138 on `94d6fc4bc4fa`: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. No new push: `develop` already held the final patch.
- 2026-12-06 -- Closed (closure record `tpnuzlly`): `sprint-status.yaml` `done`; Linear INF-33 and INF-210 to INF-217 Done with activity notes. No open deferred entry has Story 2.3 as owner; see "Closure".

### Closure (2026-12-06)

Closed under `_bmad/custom/story-lifecycle.md` step 6, in the unattended loop (fix change `xqssoqzk`, CI record change `zwtslqut`, closure record `tpnuzlly`).

- Review: Build review layers (iteration 1, 46 findings: 4 deferred into existing entries, 4 rejected, the rest patched; one dev-check entry DW-87). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open.
- Local gate on the final patch `94d6fc4bc4fa`: `mise run check` exit 0. `mise run check:codeql` had no results on `9d45fc43d3b7`; the later change `zwtslqut` changes only `_bmad-output` files.
- Dev environment: `localhost:8080/readyz` 200 at schema 10; the synced sources in the dev Pod have the same hash as the local tree, and the dev binary started after the newest source file. `mise run e2e` 43/43 passed.
- Push: `jj push --bookmark develop` moved `develop` from `ada36c548e92` to `f76497c7b71b`, then to `9d45fc43d3b7`, then to `94d6fc4bc4fa`.
- CI: run 47510768867 (`f76497c7b71b`) was red on `codeql` (fixed in `xqssoqzk`) and on `cluster` (full runner cache). Run 47512902105 (`9d45fc43d3b7`) was red because the ARC cache volume was full (DW-88). Run 47595080138 on `develop` commit `94d6fc4bc4fa`: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded (2026-12-06T02:10:37Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47595080138. The `build` run 47595080142 also succeeded.
- Deferred work: no open entry has Story 2.3 as owner. Open from this story, each with another owner: DW-86 (low, Story 2.13), DW-87 (medium, Story 2.8) and DW-88 (medium, Daniel: runner cache pruning). Extended by this story: DW-40, DW-59, DW-80, DW-81, DW-82 (`accepted`).

## Review Triage Log

Review iteration 1 (2026-12-05, model `anthropic/claude-fable-5-2`, diff `/tmp/story-2-3-review.patch` without `mise.lock` and `_bmad-output`, 102 kB). Layers: blind (B), edge case (E), verification gap (V), acceptance (A). Groups: G1 platform of a non-amd64 image; G2 failure reason varies per attempt; G3 secret cut at the stderr tail; G4 Syft folders after a hard kill; G5 worker count and memory; G6 `workers: 0` in the chart; G7 blob hosts in the air-gap README; G8 Syft program setting; G9 unreadable-credentials reason; G10 job timeout leaves no reason; G11 package values the index refuses; G12 missing tests; G13 file size and order; G14 checksum test.

| # | Finding | Verdict | Evidence | Route |
|---|---------|---------|----------|-------|
| 1 | B: an image without a `linux/amd64` variant never gets an SBOM | medium | Syft 1.57.2 run here: `amd64/alpine` without `--platform` on arm64 fails "no child with platform linux/arm64"; with the fixed flag an arm64-only index or manifest fails the same way, hourly for ever | patch G1 |
| 2 | B: the same-reason guard fails for real Syft stderr | medium | Syft prefixes lines with elapsed seconds (`[0001] ERROR …`, seen here) and the run folder path is unique per run, so each retry writes a history version | patch G2 |
| 3 | B: a secret cut at the 4096-byte head survives redaction | medium | `read_tail` cuts before `redacted_tail` replaces; a fragment matches no secret and can reach `failure_reason`, history and the log | patch G3 |
| 4 | B: Syft folders leak after a hard kill | low | `Workdir` is removed only by `Drop`; the `/tmp` emptyDir outlives a container restart | patch G4 |
| 5 | B: a huge image can evict the Pod through the emptyDir limit | medium | kubelet evicts on `sizeLimit`; the job is never dropped, so it repeats; not reproduced | defer (DW-86 extended, Story 2.13) |
| 6 | B: fallback worker count unbounded without a CPU limit; memory tight; `workers: 0` dropped | medium | `available_parallelism` gives node cores without a limit (AC 4 names the CPU limit, so the fallback stays); 2 runs at about 1 GiB plus the server under `2Gi`; `with` drops 0 | patch G5 (memory `3Gi`, README), G6 |
| 7 | B: README air-gap text ignores registries that serve layers from other hosts | low | enumeration only reads manifests; Syft downloads blobs, which Docker Hub, ECR and GHCR redirect to other hosts | patch G7 |
| 8 | B: a missing Syft shows only per job; `ARMOURY_SYFT` is not named as a test setting | low | `locate` falls back to the bare name with no warning; other test-only settings are `ARMOURY_TEST_*` and warn | patch G8 |
| 9 | B: unreadable credentials read as a registry failure; dead `Keyring` arm | low | `reason()` prefixes "the registry refused or failed:" to the `credentials_unreadable` failure | patch G9 |
| 10 | B: River's job timeout records no reason | low | the token fires on the 25 min timeout too; `work` returns `WorkCancelled` without `failed` | patch G10 |
| 11 | B: test gaps (folder removal, drop kills Syft, `river_job.errors`, served timeout) | medium | no assertion reads them; the served timeout is covered by the `tools` timeout test | patch G12 (served timeout rejected: the unit test covers the kill) |
| 12 | B: `enumerate.rs` 309 lines, `registry_stub.rs` 430 lines, `Workdir` after its use | low | AGENTS.md 300-line band; contracts at the top | patch G13 |
| 13 | E: job timeout leaves no `sbom_failed` reason | low | same as 10 | patch G10 |
| 14 | E: reason varies by prefix and run folder | medium | same as 2 | patch G2 |
| 15 | E: index without `linux/amd64` | medium | same as 1 | patch G1 |
| 16 | E: a NUL or an over-long name or purl fails the whole success transaction | medium | Postgres text refuses `\0`; a btree entry above about 2.7 kB fails (`sbom_packages_name`, `_purl`); a crafted image then retries for ever | patch G11 |
| 17 | E: secret split by the stderr cut | medium | same as 3 | patch G3 |
| 18 | E: stale Syft folders | low | same as 4 | patch G4 |
| 19 | E: scratch eviction | medium | same as 5 | defer (DW-86) |
| 20 | E: fallback workers without a CPU limit | medium | same as 6 | patch G5 |
| 21 | E: 2 workers under `2Gi` | medium | same as 6 | patch G5 |
| 22 | E: `workers: 0` dropped by `with` | low | same as 6 | patch G6 |
| 23 | E: `HTTPS_PROXY` or `SSL_CERT_FILE` not passed to Syft | low | the chart sets neither (no proxy or CA value); a private CA is DW-40 | defer (DW-40 extended) |
| 24 | E: README claim about egress | low | same as 7 | patch G7 |
| 25 | V: the `ARMOURY_SBOM_WORKERS` bound is never run | medium | no served test sets it; `QueueConfig::new(100)` passes every test | patch G12 |
| 26 | V: Syft on `PATH` (the image's way) never runs | medium | every served test sets `ARMOURY_SYFT`; the dev run had no Syft | patch G12; dev check after review |
| 27 | V: folder removal not observed | medium | deleting `Drop for Workdir` passes every test | patch G12 |
| 28 | V: object-store failure untested | medium | swapping `put_content` and `store::done` passes every test | patch G12 |
| 29 | V: drop or cancel does not show the kill | medium | removing `kill_on_drop` passes every test | patch G12 (unit); served SIGTERM rejected: no graceful-stop helper, same as enumeration |
| 30 | V: exchanged ECR or Google token redaction on the SBOM path | medium | needs a token-exchange stub in the blackbox | defer (DW-81 extended) |
| 31 | V: no assertion that repeated same failures add no history | medium | dropping the guard passes both tests | patch G12 (with G2) |
| 32 | V other: unreadable-credentials wording | low | same as 9 | patch G9 |
| 33 | V other: secret at the stderr cut | medium | same as 3 | patch G3 |
| 34 | V other: workers without a CPU limit | medium | same as 6 | patch G5 |
| 35 | A: no `linux/amd64` platform | medium | same as 1 | patch G1 |
| 36 | A: the image's own Syft never made an SBOM | medium | the dev container still has the old image | dev check after review (Syft installed in the running container, see Change Log) |
| 37 | A: AC 4 bound untested | medium | same as 25 | patch G12 |
| 38 | A: Helm value path `control-plane.sbom.*` differs from the Decision's `sbom.*` | low | Helm subchart values are under the subchart key; README and Change Log name the full path; no other `sbom.*` value was ever documented | reject |
| 39 | A: timeouts, shutdown and last-attempt snooze untested | low | constants are configuration; the drop kill gets a test (G12); last attempt is DW-82 (accepted) | reject |
| 40 | A: checksum test checks shape only | low | any 64-hex value passes | patch G14 |
| 41 | A: "no SBOM from elsewhere" has no test | low | no operation takes an SBOM today; a review check by design | reject |
| 42 | A: Syft folders after a hard kill | low | same as 4 | patch G4 |
| 43 | A: `ARMOURY_SYFT` without a warning | low | same as 8 | patch G8 |
| 44 | A: file sizes, DW-60 | low | same as 12 | patch G13 |
| 45 | A: a test repeats the worker's upsert | low | `tests/sbom.rs` copies `store::done`'s SQL | patch G12 |
| 46 | A: chart CPU limit may throttle the dev loop | maybe-false | settle with `nproc` in the dev container after the next `okteto up`; `okteto.yaml` sets only `limits.memory` | reject (check during the dev run) |

## Design Notes

```text
work(Sbom{artifact_id}) -> artifact + connection target + credentials (deleted -> failed, Complete)
  session = Session::open(...)                 # ECR/Google token exchange as in enumeration
  out = tools::run(syft registry:host/repo@digest -o syft-json --platform linux/amd64, env, 20 min)
  key = blob.put_content(out.stdout)           # sha256/<hex>
  tx: sboms done; delete+insert packages; evidence.append(sbom.generated, payload_digest, {syft})
  error -> tx: sboms sbom_failed, reason (redacted); Err -> River retries at backoff(attempt)
```

## Verification

**Commands:**
- `mise run check:test-rust`, `mise run check:test-db`, `mise run check:chart`, `mise run check:test-tasks` -- all pass.
- `mise run check` -- all steps pass.

**Manual checks:**
- `mise run dev` deploy (the dev image has Syft); after `mise run dev:migrate`, `readyz` 200 at schema 10; edit the `ghcr.io` `stefanprodan/podinfo` connection (re-enumeration enqueues the existing artifacts); see `inventory.sboms` rows `done` with packages and `sbom.generated` entries; a listed missing tag shows nothing new; check that no Syft argv in the Pod's process list holds a secret.
