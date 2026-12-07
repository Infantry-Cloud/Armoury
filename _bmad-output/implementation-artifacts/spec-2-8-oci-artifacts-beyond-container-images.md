---
title: 'Story 2.8: OCI artifacts beyond container images'
type: 'feature'
created: '2026-12-07'
status: 'done'
baseline_commit: '17615a7f6b77a1cd1204cc75b8c6508b676af9a8'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-8-oci-artifacts-beyond-container-images'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Registry enumeration records every tag's digest as an `image`. Helm charts, AI models, cosign signatures and attestations then go to Syft as images and fail their SBOM for ever (DW-87), or are not known as what they are.

**Approach:** Enumeration reads the manifest of each new digest once and classifies it by media type: an image stays `image`, anything else becomes `oci_artifact` with its media type, through the same connection. A type that Syft can catalogue (Docker AI models, `--from oci-model`) is SBOM'd and scanned by the same pipeline; any other type gets the SBOM state `unsupported`, a coverage gap, and no retry.

## Boundaries & Constraints

**Always:**
- Classification (pure function, `registry/media.rs`) gives the artifact's media type:
  - image manifest (has `config`): `artifactType`, else `config.mediaType` when it is not an image config type, else the first layer type that is not an image layer type (`application/vnd.oci.image.layer.`*, `application/vnd.docker.image.rootfs.`*), else `config.mediaType`;
  - index (has `manifests`): `artifactType`, else the first entry's `artifactType` when every entry has one (a referrers index), else the index `mediaType` (or the OCI index type when absent);
  - neither, or a body that does not parse: no media type.
- An artifact is an `image` when its media type is one of the OCI or Docker image config types, the OCI index or the Docker manifest list; else `oci_artifact`. No media type is an `image` (the pre-2.8 rule), read again in the next run.
- `HEAD` per tag stays. A `GET` by digest happens only for a digest that the repository does not have with a media type yet (`Known`: present artifacts, digest -> media type). A digest recorded before 2.8 (no media type) is read once and reclassified in place. `not_found` on the `GET` skips the digest as on `HEAD`; `invalid_response` (a body that fails its digest or does not parse) records an `image` without a media type; other failures fail the run as now.
- `artifact.discovered` gains `media_type` (additive; old entries unchanged).
- The SBOM job: an `oci_artifact` whose media type Syft cannot catalogue gets `inventory.sboms` status `unsupported` (reason in plain words with the media type), without a connector or Syft; the job completes. Enumeration enqueues SBOM jobs only for artifacts without a `done` or `unsupported` SBOM.
- Docker AI models (config media type prefix `application/vnd.docker.ai.model.config.`, Syft's own rule) run `syft <host>/<repo>@<digest> --from oci-model -o syft-json` with the same credential environment as images.

**Never:** No new connection kind or API field, no referrers API call, no blob pull by Armoury, no change to image classification or the image Syft call, no UI (Home and Software render gaps in 2.9 and 2.11), no edit of existing ledger entries.

**Decisions (unattended, 2026-12-07):**
- Kept all goals at the scope check: one user goal (everything in a registry under management).
- The gap is a data state here (`unsupported`, like `no_database` in 2.4); the gap row and its copy go to Story 2.9 (new deferred entry), as 2.6 and 2.7 left artifact UI to 2.11.
- Signatures and attestations follow AC 3 as `oci_artifact` gaps (DW-87); whether 2.9 shows them apart is for 2.9 and UX.
- One `GET` per new digest is the cost of the media type (on Docker Hub a `GET` counts as a pull); known digests cost nothing more.
- Risk `normal`: no auth, crypto or tamper-evidence change; `flow.json` does not list 2.8.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Multi-arch image | OCI index, entries with `platform` | `image`, media type the index type; SBOM as before | N/A |
| Helm chart | config `application/vnd.cncf.helm.config.v1+json` | `oci_artifact`, that media type; SBOM `unsupported` | no retry |
| Cosign signature | image config, layer `…cosign.simplesigning.v1+json` | `oci_artifact`, the layer type; `unsupported` | no retry |
| AI model | config `application/vnd.docker.ai.model.config.v0.1+json` | `oci_artifact`; Syft `--from oci-model`; SBOM `done`, scan | Syft failure: `sbom_failed`, backoff |
| Pre-2.8 row | `image`, `media_type` NULL, chart digest | read once, set `oci_artifact`; job writes `unsupported` | N/A |
| Unreadable manifest | `GET` body fails digest check | `image`, no media type; read again next run | Syft decides; gap visible |

</frozen-after-approval>

## Code Map

- `control-plane/migrations/0016_oci_artifacts.sql` -- new: `artifacts.artifact_type` CHECK adds `oci_artifact`; `media_type text CHECK (media_type <> '')` on artifacts and history; `oci_artifact` needs a media type, `package` has none; `artifacts_image_digest_check` becomes "not `package` -> sha256". `sboms.status` adds `unsupported`; the reason CHECK (`sboms_check1`, verify in `pg_constraint`) covers `sbom_failed` and `unsupported`. History tables have no CHECKs.
- `control-plane/src/inventory/registry/media.rs` (+ `media/tests.rs`) -- new: the manifest fields read with serde (`mediaType`, `artifactType`, `config.mediaType`, `layers[].mediaType`, `manifests[].artifactType`), `classify(&[u8]) -> Option<String>`, `is_image(&str)`.
- `control-plane/src/inventory/registry/mod.rs` -- `images(repository, known)`: after the tag `HEAD`s, `pull_manifest_raw` by digest (accept OCI manifest and index, Docker v2 manifest and list) for unknown digests; `Image` gains `media_type`. Keep the ponytail note (DW-84).
- `control-plane/src/inventory/connector.rs` -- `Item` gains `media_type` (None for packages); `measures()` also true for `Registry` (rename to say "reads known"); the Registry `syft_input` arm takes the model call for a model media type; `Subject` gains `media_type`.
- `control-plane/src/inventory/enumerate.rs`, `enumerate/record.rs` -- `known` reads digest -> media type for a registry connection; `record_image` writes `oci_artifact` when `!is_image`, updates `artifact_type`/`media_type` when the new media type is set and differs, adds `media_type` to the ledger payload, and skips the SBOM job for `done` or `unsupported`. `record.rs` is 306 lines: move `record_image` to `enumerate/record/artifact.rs` if it passes 330.
- `control-plane/src/inventory/sbom/{mod.rs,store.rs,syft.rs}` -- `store::Artifact` gains `artifact_type`, `media_type`; `store::unsupported(pool, id, media_type)`; `generate` checks before the connector; `syft::artifact_source(media_type) -> Option<&str>` and the `--from` argument on `syft_call`.
- `control-plane/tests/blackbox/{registry_image.rs,registry_stub.rs}` -- builders for a Helm chart, a cosign signature, a referrers index and a model (GGUF v3 header with `general.name`, `general.version`; Syft 1.57.2 reads it: spike 2026-12-07 gave package `tinymodel 1.0`, type `model`). The stub serves any added manifest; `{}` stays for fake digests.
- `control-plane/tests/oci_artifacts.rs` -- new served tests.
- `AGENTS.md` -- `src/inventory/` layout line: `registry/media.rs` (Story 2.8).

## Tasks & Acceptance

**Execution:**
- [x] T1 `migrations/0016_oci_artifacts.sql` -- types, media type, `unsupported` -- AC 1, 3
- [x] T2 `inventory/registry/{media.rs,media/tests.rs,mod.rs}` -- classification and the `GET` for unknown digests; unit table for every matrix row and Docker v2 forms -- AC 1
- [x] T3 `inventory/{connector.rs,enumerate.rs,enumerate/record.rs}` -- known media types, `oci_artifact` rows, reclassification, ledger field, SBOM job rule -- AC 1, 3
- [x] T4 `inventory/sbom/{mod.rs,store.rs,syft.rs}` (+ unit tests) -- `unsupported`, the model Syft call -- AC 2, 3
- [x] T5 `tests/blackbox/`, `tests/oci_artifacts.rs` -- served tests -- AC 1, 2, 3
- [x] T6 `AGENTS.md`, `deferred-work.md` (DW-87 progress, new 2.9 gap-row entry)

**Deferred work this story owns or touches:** owns DW-87 (signatures and attestations fail for ever; fixed here). Touches DW-84 (one `HEAD` per tag; adds one `GET` per new digest, extend), DW-86 (SBOM memory, unchanged), DW-59 (`registry_stub.rs` keeps its parser, extend).

**Acceptance Criteria:**
- Given a registry connected in Story 2.2, when enumeration finds OCI artifacts that are not container images (identified by artifact/media type), then they are recorded as artifacts of type `oci_artifact` with their media type, using the existing registry credentials — no second connection (FR1, FR29).
- Given an OCI artifact whose content Syft can catalogue, when the SBOM job runs, then it is pulled, SBOM'd and scanned through the same pipeline.
- Given an OCI artifact type Syft cannot catalogue, when it is discovered, then it appears as a coverage gap ("N pieces of software of a type we can't check yet", with `<media type>` small as the technical term — copy to confirm with UX) rather than being skipped or shown as clean (FR5, NFR8).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `tests/oci_artifacts.rs::non_image_artifacts_are_recorded_with_their_media_type` (Bearer stub with an image, a Helm chart, a signature and a referrers index: types, media types, ledger `media_type`, one `GET` per digest over two runs; a pre-2.8 NULL row reclassified); `registry/media/tests.rs` classification table and unusable types; `registry/tests.rs` (unreadable, vanished and refused `GET`) | served + unit | pass (`check:test-db` 123/123; unit `media::tests` 2/2) |
| 2 | `tests/oci_artifacts.rs::a_model_is_pulled_sbomd_and_scanned` (real Syft with the stub's credentials, fake Grype: SBOM `done` with package `tinymodel`, scan `done`); `sbom/syft/tests.rs` model argv and env | served + unit | pass (real Syft 1.57.2: `tinymodel 1.0`, type `model`; scan `done`) |
| 3 | `tests/oci_artifacts.rs::an_uncatalogued_type_is_unsupported_not_skipped` (chart and signature: SBOM `unsupported` with the media type in the reason, no Syft call, no open SBOM job after a second run); gap row copy: Story 2.9 (DW-103) | served | pass for the data state (`unsupported` with the media type); the Home row that shows it is Story 2.9 (DW-103) |

## Implementation Notes

- `record_image` moved to `enumerate/record/artifact.rs` (`artifact::record`): with the reclassification it would pass 330 lines. Its upsert returns the stored `artifact_type` and `media_type`, so the `artifact.discovered` entry of a returned digest whose manifest is now unreadable records the row as stored.
- An unreadable manifest (`invalid_response` on the `GET`: digest mismatch or a body that is no manifest) records `image` with no media type; a later read reclassifies it. `store::unsupported` overwrites `sbom_failed` (a pre-2.8 row) but never `done`; the reason reads "Armoury cannot check this type of software yet (<media type>)".
- The model call skips the manifest read for a platform (only an image index needs one): `syft <host>/<repo>@<digest> --from oci-model -o syft-json`.

## Spec Change Log

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal).
- 2026-12-07 -- Unattended: intent gaps (gap shown as data until 2.9, signatures as gaps, one `GET` per new digest) took the recommended option; recorded under Decisions.
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage. Spec about 2,800 tokens, inside the 4,000 target.
- 2026-12-07 -- Linear: tasks T1-T6 published as INF-247 to INF-252 under INF-38 (Todo, Epic 2 milestone); INF-38 moved to In Progress; `plan --check` exit 0 before and after.
- 2026-12-07 -- Build: `record_image` moved to `enumerate/record/artifact.rs` (inside the Code Map rule: it would pass 330 lines). New deferred entry DW-103 (Home gap row, Story 2.9); progress on DW-87, DW-84, DW-59.
- 2026-12-07 -- Build verification: `mise run check:test-db` 123 passed (3 new in `oci_artifacts.rs`); `mise run check` exit 0. Dev (`mise run dev:migrate`, migration 16): `ghcr.io/stefanprodan/podinfo` reclassified in place to 76 `image` (SBOM `done`) and 71 `oci_artifact` (43 cosign signatures, 15 notary signatures, 3 sigstore bundles, 10 referrers indexes typed `application/vnd.oci.empty.v1+json` by their first entry), all SBOM `unsupported` with no open SBOM job; `ghcr.io/stefanprodan/charts/podinfo` gave 53 Helm charts as `oci_artifact`, SBOM `unsupported`, ledger `media_type` set (test connection deleted afterwards).
- 2026-12-07 -- Process note: the implementation subagent ran `jj restore` (an operation that stays with the user, `jj-vcs.md`) to undo its own `cargo fmt --all` edits of the generated API crate inside `@` (op 19:01:01). Nothing else changed: the story diff holds no generated file. Matrix audit: every row has a covering test (`registry/media/tests.rs`, `registry/tests.rs` for the unreadable manifest, `tests/oci_artifacts.rs`); the model's Syft failure uses the shared `sbom_failed` path (`tests/sbom_failures.rs`).
- 2026-12-07 -- Review 1 (four layers on `anthropic/claude-fable-5-2`): 26 findings, no loopback. Build applied rows 1-10 itself (the subagent tool cannot resume the implementation session). Deferred: rows 11-15 (DW-84, DW-103, DW-96, DW-104, DW-105). Correction to the matrix audit line above: the unreadable-manifest unit test did not tell a digest failure from `{}` until row 4's patch; it does now. New unit tests ran and passed: `cargo test -- inventory::registry inventory::sbom inventory::enumerate` 31/31.
- 2026-12-07 -- After the review patches: `mise run check` exit 0 (test-rust 193/193, web 418/418, api in sync); `mise run check:test-db` 123/123 (565 s, 9 slow; the three `oci_artifacts` tests pass). Dev: the deployment rebuilt at 19:51:37 after the last Rust edit; its re-enumeration left all 7 connections `ok` (ghcr.io at 19:52:44); present artifacts: 76 `image` (SBOM `done`), 192 `oci_artifact` (`unsupported`, the deleted chart connection's rows included), 325 `package`; no registry artifact without a media type; schema version 16.
- 2026-12-07 -- Build done: spec `done`, sprint status `review`. Linear: INF-38 and INF-247 to INF-252 moved to In Review with activity notes (marker cycle `sppoqrxq`); `plan --check` exit 0. Not pushed: the loop's close stage pushes `develop` and closes the story.
- 2026-12-07 -- Close stage: the dev loop was not running (`localhost:8080` refused), so `mise run dev` started it again. Unattended: the stage started the stopped dev loop instead of a stop, because AGENTS.md says to fix an unhealthy loop first. Then `/api/v1/readyz` 200 (schema 16); the files synchronised and `cargo run` found the build fresh, so the deployment serves `d644dd73`.
- 2026-12-07 -- Close checks on the final code (`sppoqrxq`, `d644dd736d42`): `mise run check` exit 0 (test-rust 193/193, web 418/418, api in sync); `mise run e2e` 43/43 (6.4 min, no DW-102 first-load failure). Dev data after the restart's re-enumeration: 76 `image` (SBOM `done`), 192 `oci_artifact` (`unsupported`), 325 `package` (`done`); no registry row without a media type; no failed or retryable River job, so DW-87 holds.
- 2026-12-07 -- Push: `jj push --bookmark develop` (fast checks 76/76) moved `develop` from `7a97b0830819` to `d644dd736d42`.
- 2026-12-07 -- CI run 47910273391 on `d644dd736d42`, attempt 1: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. https://github.com/Infantry-Cloud/Armoury/actions/runs/47910273391
- 2026-12-07 -- Closed (closure record `xymzkotl`): `sprint-status.yaml` `done`; Linear INF-38 and INF-247 to INF-252 Done with activity notes (marker `done:d644dd73`); `plan --check` exit 0. DW-87 resolved; new DW-106 for its low residual shapes. Not pushed: the closure record goes out with the next push.

### Closure (2026-12-07)

Closed under `_bmad/custom/story-lifecycle.md` step 6 (plan `umumornv`, implementation `sppoqrxq`, closure record `xymzkotl`).

- Review: Build review layers (four layers on `anthropic/claude-fable-5-2`; triage rows 1 to 10 patched, rows 11 to 15 deferred, rows 16 to 26 rejected or false). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open.
- Local gate on the final code (`d644dd736d42`): `mise run check` exit 0; `check:test-db` 123/123 (Build); `mise run e2e` 43/43 on the dev deployment (`/api/v1/readyz` 200, schema 16).
- Push: `develop` moved from `7a97b0830819` to `d644dd736d42`.
- CI: run 47910273391 (`d644dd736d42`) green on attempt 1, `ci-gate` with CodeQL. https://github.com/Infantry-Cloud/Armoury/actions/runs/47910273391
- Deferred work: DW-87 resolved. Its two low residual shapes (an empty index, an unreadable manifest) moved to the new DW-106 (`inventory/registry/media.rs`). No open entry has Story 2.8 as owner. Open from this story with other owners: DW-103 (medium, Story 2.9), DW-104 (low, Story 2.13), DW-105 (low, `tests/oci_artifacts.rs`); extended: DW-84 (Story 2.13), DW-96 (Story 2.11), DW-59.

## Review Triage Log

Review 1 (2026-12-07, `anthropic/claude-fable-5-2`: Blind Hunter, Edge Case Hunter, Verification Gap, Acceptance Auditor) on `17615a7f..@`. No intent gap or bad spec, so no loopback.

| # | Finding (layers) | Verdict | Route and evidence |
|----|----|----|----|
| 1 | Empty, NUL or over-long media type violates `media_type <> ''`: the repository fails every run (BH, ECH, AA) | medium | patch: `media.rs::usable` treats such a value as absent; `a_type_that_cannot_be_stored_counts_as_absent` |
| 2 | `"layers": null` fails the parse, so the artifact stays an image (ECH) | low | patch: `layers: Option<Vec<_>>`; covered by the same test |
| 3 | `GET` 404 skip and the failure of other codes have no test (VG, AA) | medium | patch: `registry/tests.rs::a_manifest_get_skips_a_vanished_digest_and_fails_on_a_refusal` |
| 4 | The unreadable-manifest test passes even without digest checking: `{}` already classifies to None (AA) | low | patch: the stub now serves a valid Helm manifest under the wrong digest |
| 5 | Matrix row 1 asserted with the module's own constants (AA) | low | patch: literal media types in `media/tests.rs` |
| 6 | Test 1's wait loop falls through on timeout; test 3 re-enumerates before jobs finalise, so "no retry" can pass vacuously (ECH, AA, BH) | low | patch: the loop asserts; `sbom_jobs_finalised` before the second run |
| 7 | The unreadable-manifest warning logs the raw message, without `redacted` or its length cut (BH, ECH, AA) | low | patch: `failure.redacted(&self.secrets())` |
| 8 | `unsupported` is final with no re-check path; no log line (BH) | low | patch: `ponytail:` note in `record/artifact.rs`, `tracing::info!` in `sbom/mod.rs` |
| 9 | Chart README "SBOM generation" says images only (BH) | low | patch: the OCI artifact paragraph and "artifact `sbom_failed`" |
| 10 | Three-line doc comments; `mod artifact;` between `use` groups (BH) | low | patch: trimmed to 2 lines, `mod` first |
| 11 | 429 or 5xx on a `GET` fails the repository; a large Docker Hub repository may never converge after the upgrade (BH, ECH) | medium | defer: the spec rule says "other failures fail the run as now"; recorded in DW-84 (Story 2.13) |
| 12 | Settings → Connections counts `oci_artifact`s as "N images" (VG, AA) | medium | defer: the spec allows no UI or API change; recorded in DW-103 (Story 2.9) |
| 13 | A model scan is `done` with no finding, since no Grype matcher covers `model` (BH) | maybe-false | defer: DW-96 (Story 2.11); settle by a real Grype run on a model SBOM |
| 14 | `unsupported` jobs wait behind Syft jobs and count in `scan.backlog()` (BH) | low | defer: DW-104 (Story 2.13) |
| 15 | Rules without a test: a returned digest that is now unreadable keeps its type; `unsupported` never overwrites `done`; the new CHECKs (VG, AA) | low | defer: DW-105 |
| 16 | An empty index (`"manifests": []`) still goes to Syft as an image (BH, ECH) | low | reject: rare, and the fix adds a branch against the spec's index rule; noted in DW-87 |
| 17 | A model with an `artifactType` becomes `unsupported` (BH, ECH, AA) | false | `ai/smollm2:latest` on Docker Hub (checked 2026-12-07) has no `artifactType`; its config type decides, as the test model's does |
| 18 | `NotFound` on the `GET` marks a still-tagged row removed (BH, ECH) | false | the spec rule: the same skip as a `HEAD` 404 (a digest untagged between the two reads) |
| 19 | An image with one extra non-image layer becomes `oci_artifact` (ECH) | maybe-false | reject: the spec's layer rule; no real image with such a layer seen (podinfo: 76 images stay images) |
| 20 | A pre-2.8 image with a `done` SBOM reclassified as `oci_artifact` keeps its SBOM and scan (ECH) | low | reject: Syft did catalogue it, so its SBOM and scan are true |
| 21 | A model whose Syft run fails retries for ever (ECH) | false | the matrix row says "Syft failure: `sbom_failed`, backoff", as for images |
| 22 | Reclassification writes no ledger entry; `unsupported` writes none (BH) | false | `inventory.artifacts_history` records the change; `sbom_failed` has no ledger entry either |
| 23 | `failure_reason` holds English copy; `failed_at` for a non-failure; `unwrap_or_default` gives "()" (BH) | false | the `sbom_failed` pattern; `artifacts_oci_artifact_check` guarantees a media type |
| 24 | `Known` has two meanings; `record::known` and `reads_known` decide twice (BH) | low | reject: one call site, typed by the connector's `ArtifactKind` |
| 25 | `Served::answer` serves a manifest in any repository (BH, VG) | low | reject: a test double; no assertion depends on it |
| 26 | Record keeping: AC 3 "pass" is data only; the Change Log overstated the unreadable-row test (BH, AA) | low | reject as a code change: Build fixes the AC table and Change Log text below |

## Verification

**Commands:**
- `mise run check:test-rust` -- unit tests pass
- `mise run check:test-db` -- served tests pass, existing enumeration and SBOM tests unchanged
- `mise run check` -- exit 0

**Manual checks:**
- Dev: connect `ghcr.io/stefanprodan/podinfo` (DW-87 evidence: 43 signatures, 25 attestations) and a Helm chart repository; the signatures and charts are `oci_artifact` with SBOM `unsupported`, the images `done`.
