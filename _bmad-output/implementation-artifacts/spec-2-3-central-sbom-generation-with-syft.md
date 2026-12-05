---
title: 'Story 2.3: Central SBOM generation with Syft'
type: 'feature'
created: '2026-12-05'
status: 'ready-for-dev'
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
- [ ] T1 `control-plane/migrations/0010_sboms.sql`, `postgres/migrate.rs` -- `inventory.sboms` (artifact_id PK FK, status `done`/`sbom_failed`, object_key, sbom_digest, syft_version, package_count, failure_reason, failed_at, generated_at; CHECKs per status), history; `inventory.sbom_packages` (artifact_id FK cascade, name, version, package_type, purl; indexes on name and purl), marker; grants -- AC 1, 2, 3
- [ ] T2 new `control-plane/src/tools/mod.rs` -- `run(Invocation { program, args, env, timeout, workdir })` -> stdout and stderr tail; `env_clear`, `kill_on_drop`; errors `Spawn`, `TimedOut`, `Exit { code, stderr }`; unit tests with a shell-script fake -- AC 1, 3
- [ ] T3 new `control-plane/src/inventory/sbom/{mod.rs,store.rs}` -- `Sbom` job args and worker (target and credentials, `pull_access`, Syft env and argv, parse `descriptor.version` and `artifacts[]`, `put_content`, one success transaction; failure row and backoff; deleted connection); `workers()` default -- AC 1-4
- [ ] T4 `enumerate.rs`, `enumerate/record.rs`, `discovery.rs`, `evidence/mod.rs`, `inventory/mod.rs` -- enqueue in the enumeration transaction; `pull_access`; `Fact` fields -- AC 1, 2
- [ ] T5 `control-plane/src/main.rs` -- worker, `sbom` queue, workers setting, Syft program -- AC 4
- [ ] T6 `control-plane/Dockerfile`, `mise.toml`, `mise.lock` -- pinned, checksum-verified Syft 1.57.2 -- AC 1
- [ ] T7 `charts/armoury/` -- `sbom.workers`, `sbom.scratchSizeLimit`, `/tmp` `emptyDir`, control-plane limits, README (workers, memory, air-gap: Syft reaches only the connection's registry) -- AC 4
- [ ] T8 tests (AC-to-test), `AGENTS.md` layout (`tools/`, `inventory/sbom/`), `deferred-work.md`

**Deferred work this story owns or touches:** DW-82 (accepted; the SBOM job copies the never-discarded pattern: extend its Detail), DW-80 item (5) and DW-59 (`control-plane/tests/`: only `blackbox/registry_stub.rs` and `mod.rs` change, not the listed parsers).

**Acceptance Criteria:**

1. **Given** a discovered image digest without an SBOM **When** the SBOM job runs **Then** the `tools` module runs the pinned Syft CLI (`syft <ref> -o syft-json`) with registry credentials in per-invocation env, a timeout and stderr capture (FR2, ARCH7) **And** the SBOM is stored in the object store via the `blob` module, keyed by digest, with the Syft version recorded **And** the pinned Syft binary is added to the control-plane image and verified against its published checksum (ARCH7) **And** Syft runs only in the control plane; no SBOM produced elsewhere is used (ARCH31, NFR12).
2. **Given** a successful SBOM **When** it is stored **Then** its packages are indexed for querying, and an evidence entry records digest, SBOM content hash and Syft version.
3. **Given** Syft fails or times out **When** the job ends **Then** the artifact is marked `sbom_failed` with the captured reason and retried with backoff; it stays visible as a coverage gap, not dropped.
4. **Given** many pending images **When** SBOM jobs run **Then** they use a bounded worker pool so the control plane stays responsive; the default worker count is the CPU limit of the control-plane pod, at least 2 (Helm value, PROC2).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `tools/tests.rs::{a_run_past_its_timeout_is_killed_and_reported, only_the_given_environment_reaches_the_tool, stderr_is_captured_on_failure}`; `inventory/sbom/tests.rs::{syft_gets_credentials_in_env_never_in_argv, the_image_and_the_gate_pin_the_same_syft}`; `tests/sbom.rs::an_image_gets_an_sbom_from_the_pinned_syft` (served binary, registry stub with a real image, real Syft, S3 stub: object under its content key, Syft version stored); `tests/sbom.rs::enumeration_enqueues_one_sbom_job_per_image_without_one`; review check: no operation in `api/openapi.yaml` takes an SBOM | unit, served binary + DB | |
| 2 | `tests/sbom.rs::an_image_gets_an_sbom_from_the_pinned_syft` (packages rows; ledger entry digest, `payload_digest`, `tool_versions`) | served binary + DB | |
| 3 | `tests/sbom.rs::{a_failing_syft_marks_sbom_failed_and_retries, a_later_success_clears_sbom_failed}`; `inventory/sbom/tests.rs::a_secret_in_stderr_is_redacted`; `tools` timeout test | served binary + DB, unit | |
| 4 | `inventory/sbom/tests.rs::workers_default_to_the_cpu_limit_and_at_least_two`; `mise-tasks/check/chart.test.mjs::sbom workers, scratch volume and limits` | unit, chart render | |

## Implementation Notes

## Spec Change Log

- 2026-12-05 -- Unattended: kept all goals at the step-1 scope check (one user goal; the four ACs in `epics.md` set the scope).
- 2026-12-05 -- Unattended: the intent gaps (where `sbom_failed` is visible, the meaning of "keyed by digest", the worker default, the scratch volume and limits, the platform of a multi-platform index, risk) took the recommended option; recorded under Decisions. Spec about 3,500 tokens, inside the 4,000 target.
- 2026-12-05 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-05 -- Linear: tasks T1-T8 published as INF-210 to INF-217 under INF-33 (Todo, Epic 2 milestone); INF-33 moved to In Progress; `plan --check` exit 0 before and after.

## Review Triage Log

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
