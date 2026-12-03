---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
  - step-e-01-assess (r2)
  - step-e-02-apply-edit (r2)
lastStep: step-e-02-apply-edit (r2)
lastSaved: '2026-12-03'
storyId: '1.2'
storyKey: 1-2-install-the-control-plane-with-one-helm-command-durable-stor
storyFile: _bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md
contract: STORY-1.2
contractRevision: 2
contractStatus: draft (r1 approved in change pmvzyyrz, superseded by r2)
detectedStack: fullstack (Rust control plane, SvelteKit web app, Helm chart, mise task tests)
generationMode: AI generation (the story adds no UI flow to record)
executionMode: sequential (one writer; one fresh-context reviewer subagent afterwards)
generatedTestFiles:
  - control-plane/tests/migrate.rs
  - control-plane/tests/readiness.rs
  - control-plane/tests/queue.rs
  - control-plane/tests/instance.rs
  - mise-tasks/check/chart.test.mjs
  - web/e2e/install.spec.ts
  - web/e2e/durability.spec.ts
  - web/e2e/airgap.spec.ts
supportFiles:
  - control-plane/tests/blackbox/mod.rs
  - control-plane/tests/blackbox/database.rs
  - control-plane/tests/blackbox/s3_stub.rs
  - web/e2e/cluster.ts
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md
  - _bmad-output/planning-artifacts/epics.md (Story 1.2; NFR4, NFR10, ARCH2-5, ARCH8, ARCH19, ARCH22, ARCH34)
  - _bmad-output/planning-artifacts/architecture.md (Data boundary)
  - _bmad-output/implementation-artifacts/epic-1-context.md
  - _bmad-output/implementation-artifacts/deferred-work.md
  - docs/agent-readiness.md (Contract CI Wiring)
  - project-context.md
  - _bmad/custom/story-contract.md
  - _bmad/custom/jj-vcs.md
  - _bmad/custom/linear-workflow.md
  - _bmad/custom/scripts/validate_story_contract.py
  - _bmad/linear/projects/armoury.json
  - TEA knowledge: test-quality, test-levels-framework, test-priorities-matrix, data-factories, component-tdd, test-healing-patterns, selector-resilience, timing-debugging, playwright-cli, fixture-architecture, network-first, ci-burn-in
acceptanceCriteria:
  - { id: AC-1, idSource: supplied, text: 'One helm upgrade --install with default values and no --wait/--atomic starts the control plane, Postgres-AGE and SeaweedFS on bound PVCs; the migration Job succeeds; readyz reports ready' }
  - { id: AC-2, idSource: supplied, text: 'armoury migrate as armoury_owner: River, then sqlx, graph, grants, bucket, in that order; second run changes nothing; armoury_app owns and creates nothing; retry then non-zero naming the host; no password in output' }
  - { id: AC-3, idSource: supplied, text: 'readyz 503 not_ready naming the dependency until schema, database and bucket are ready, then 200 with the schema version; healthz 200 throughout; probes use readyz and healthz' }
  - { id: AC-4, idSource: supplied, text: 'Bundled database: both logins and AGE; owner and application passwords in separate Secrets; control-plane Pod references only the application Secret; bundled images pinned by digest' }
  - { id: AC-5, idSource: supplied, text: 'River =0.5.0: a committed transactional enqueue runs; a rolled-back enqueue never runs; fallback graphile_worker' }
  - { id: AC-6, idSource: supplied, text: 'External Postgres-AGE and S3 values render no bundled storage object; control plane and Job read the external host, endpoint and Secrets' }
  - { id: AC-7, idSource: supplied, text: 'External database: migrate succeeds with exactly the documented owner rights and fails naming each missing precondition' }
  - { id: AC-8, idSource: supplied, text: 'Marker row and marker object survive deletion of the control-plane, Postgres and SeaweedFS Pods (NFR10)' }
  - { id: AC-9, idSource: supplied, text: 'A browser receives the SPA at / and healthz and instance answer from the same origin' }
  - { id: AC-10, idSource: supplied, text: 'airGapped: true renders an egress NetworkPolicy; control plane ready under it; other outbound connections fail; instance reports the mode read-only; defaults and overrides (NFR4)' }
  - { id: AC-11, idSource: supplied, text: 'Separate agent port 8443 with its own Service: LoadBalancer, NodePort or ClusterIP with a TLS-passthrough Ingress; documentation states the TLS-termination limit' }
  - { id: AC-12, idSource: supplied, text: 'mise run ci:e2e deploys built images to a fresh namespace or pr-<n>, runs install, same-origin, durability and air-gap specs, deletes the namespace; mise run e2e runs no destructive spec' }
  - { id: AC-13, idSource: supplied, text: 'README and chart documentation: one-line install, values with defaults, CNI requirement, exact external database rights' }
---

# ATDD Checklist - Epic 1, Story 1.2: Install the control plane with one Helm command, durable storage included

**Contract:** STORY-1.2, Revision 2, Risk high. Revision 1 was approved on 2026-12-03 (change `pmvzyyrz`); Correct Course r2 superseded it. The r2 section below records the r2 ATDD work.
**Story file:** `_bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md`
**ATDD changes:** r1 `uykssnns`; r2 `kykvmtvv`, both `test(story-1.2): add acceptance tests` (2026-12-03).

The story contract is the requirements oracle. This checklist supports it and does not compete with it.
The sections after the r2 section are the r1 record. Where they differ from r2, r2 applies.

## Revision 2 (Edit mode, 2026-12-03)

Source: `_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-03.md` (approved by Daniel). Daniel confirmed the Edit-mode scope and harness design A in this session.

| Item | Result |
| --- | --- |
| `validate --phase draft` before any edit | VALID (r2, Build status `ready-for-dev`) |
| P1 (B1) | `mise-tasks/check/chart.test.mjs` VAL-6 now requires the element `-master.telemetry=false`. The `test.skip` marker stays; Build T7 removes it. |
| P2 (B3) | `blackbox/mod.rs` has `secret()`: two `RandomState` hashes as 32 hex characters. `Settings` has a new field `s3_secret_access_key`. `Database` holds `owner_password` and `app_password`, made in `create`. The three literal constants are gone. |
| P2 oracle strength | VAL-2 still checks that neither password nor the S3 secret key is in the output of both runs. VAL-3 and VAL-9 check the password that the binary received. No assertion was removed. |
| Scope | Only these four files changed. `s3_stub.rs`, `readiness.rs`, `queue.rs`, `instance.rs`, the e2e specs and `cluster.ts` are unchanged. |

### r2 verification (actual runs, after the last edit)

Evidence directory: `_bmad-output/implementation-artifacts/evidence/1-2/`.

| Check | Result | Evidence |
| --- | --- | --- |
| VAL-6 in a temporary copy without `test.skip` (copy deleted) | PASS against the chart, which has `-master.telemetry=false` | `atdd-r2-val-6-unskipped.log` |
| `mise run check:test-db` | exit 0; 6 passed: VAL-2, VAL-3, VAL-4, VAL-5, VAL-9 and the STORY-1.1 `val_3_age` | `atdd-r2-test-db.log` |
| `mise run check:codeql` | exit 0, "codeql: no results" (B3 resolved without a dismissal) | `atdd-r2-codeql.log` |
| `mise run check:test-rust` | exit 0; 8 passed, including VAL-12 | `atdd-r2-test-rust.log` |
| `mise run check:rust` | exit 0 (rustfmt, clippy `-D warnings`, cargo deny) | `atdd-r2-rust.log` |
| `mise run check:test-tasks` | exit 0; 23 passed, 1 skipped (VAL-6, planned) | `atdd-r2-test-tasks.log` |
| `mise run check:contracts` | exit 0 | `atdd-r2-contracts.log` |

Red phase: the r1 record below is the red evidence. The implementation already exists (change `zlurskkq`), so r2 shows green, as the change proposal requires.

### r2 CI naming check

No test name, VAL ID, file or suite changed. The r1 CI naming check below still applies: VAL-2, VAL-3, VAL-4, VAL-5 and VAL-9 report through `rust-db.xml`; VAL-12 runs in the fast tier (`.config/nextest.toml`); VAL-6 reports through `tasks.xml`.

### r2 independent review

A fresh-context reviewer subagent checked the r2 diff: no blocker, no should-fix. Notes, no action:

- VAL-9 now checks the password of each failing database. This is stricter than one shared constant.
- The VAL-2 check for the application password cannot fail for `migrate`, because `migrate` never receives it. The r1 constant had the same gap; it stays as defence in depth.
- `secret()` uses `RandomState`, which `std` calls "unlikely" to repeat. That is sufficient for test credentials.

Linear: the 1.2 tasks INF-124 to INF-133 are still `todo`, and no ATDD obligation exists. r2 needs no Linear write.

### r2 locks

At the r2 approval, lock the eight planned test files plus `--file` for `control-plane/tests/blackbox/mod.rs`, `control-plane/tests/blackbox/database.rs` and `web/e2e/cluster.ts`, as in r1. After approval, Build may only remove the VAL-6 `test.skip`.

## Preflight

| Item | Result |
| --- | --- |
| `validate --phase draft` before any edit | VALID |
| Build status | `ready-for-dev` (CHECKPOINT 1, 2026-12-03) |
| Mode | Create. No earlier checklist for this story exists. |
| Stack | `fullstack`: Rust (nextest), node:test task tests, Playwright e2e. |
| Test frameworks | nextest with the `ci-db` database group, node:test with JUnit, Playwright with JUnit. All exist from Story 1.1. |
| Playwright Utils | `@seontechnologies/playwright-utils` is not in `web/package.json`, so the mandate does not apply. Specs import `@playwright/test`, as the locked `smoke.spec.ts` does. |
| Contract testing (Pact) | Not relevant: no Pact artifact, dependency or broker exists. |
| Linear | `_bmad/linear/projects/armoury.json` has no agreed ATDD obligation for Story 1.2 (INF-24 is the story, INF-124 to INF-133 are its tasks). No Linear write was made. |
| Workflow deviations | One scaffold per mechanical VAL-*, named with its VAL ID. The contract fixes the planned test names. AC IDs are in each file header. Manual VAL-* rows are checked as procedures. |

## Probes in the dev cluster (2026-12-03)

Every probe Pod and the probe namespace `armoury-ci-atdd-20261203174329` were created by this run and are deleted.

| ID | Finding | Evidence | Effect |
| --- | --- | --- | --- |
| P1 | A database owner cannot use AGE without `USAGE` on schema `ag_catalog`. `create_graph` also needs `ag_catalog` in the `search_path`. | `permission denied for schema ag_catalog` as a non-superuser owner. After `GRANT USAGE ON SCHEMA ag_catalog TO <owner> WITH GRANT OPTION`, the owner ran the 8 River migrations, created tables and the graph, and granted to the application login. | The grant is part of the documented rights in `blackbox/database.rs` (VAL-9, VAL-15). |
| P2 | The dev vCluster serves DNS on backend port 1053, from Pods that `kube-system`/`k8s-app=kube-dns` does not select. | Seven NetworkPolicy variants: only a rule with port 1053 and `namespaceSelector: {}` (or no `to`) allowed DNS. | Daniel kept the standard DNS rule. `ci:e2e` passes a DNS rule through `networkPolicy.extraEgress`. |
| P3 | `weed mini` 4.56 reports telemetry by default. | Start log: "Reporting anonymous cluster statistics to https://telemetry.seaweedfs.com". | AC-4 and VAL-6 require `-telemetry=false`. |
| P4 | `weed mini` serves filer, WebDAV and admin ports without authentication. | Another Pod read a stored object through ports 8888 and 7333; the S3 port returned 403 without keys. | Deferred by Daniel (`deferred-work.md`). |
| P5 | `okteto test` containers have `KUBECONFIG` with a token, `kubectl` at `/okteto/bin`, and all needed rights. They do not run in the target namespace. | Access reviews allowed Pods (get, delete, exec, ephemeral containers), Secrets, StatefulSets, Jobs, PVCs and NetworkPolicies. | The specs use `kubectl`. Short Service names get the full name. |
| P6 | Ephemeral containers work through the vCluster in a `runAsNonRoot` Pod. An egress policy blocks `1.1.1.1:80`, `1.1.1.1:53` and `kubernetes.default.svc.cluster.local:443`. The test container reaches all three. | Exit code and log read back; `nc -z -w 5` returned in 5 s for blocked targets. | VAL-13 uses these targets and the same-time control. |
| P7 | The SigV4 helper works against SeaweedFS 4.56. `psql` over the local socket works in the AGE image with a superuser password. | Create bucket, put and get returned 200; a wrong key returned 403; insert and select of a marker row. | VAL-10 uses both mechanisms. |
| P8 | River `=0.5.0` passes the commit and rollback proof today. | `val_5_committed_jobs_run_and_rolled_back_jobs_never_run` passed in 17.5 s against the AGE Pod (with `--run-ignored`). | The `graphile_worker` fallback of AC-5 is not expected. |

## Independent review and decisions (2026-12-03)

I challenged the draft contract. Daniel decided each point in the session. The contract records the decisions under "Decisions (user, 2026-12-03, TEA ATDD)" and in the Spec Change Log.

| ID | Finding | Resolution |
| --- | --- | --- |
| F1 | VAL-13 needed one test to span the air-gapped redeploy (not feasible). | Approved: same-time control from the test container; three named blocked targets. |
| F2 | AC-4 "only the application Secret" conflicts with the S3 keys. No check for a default password. Telemetry (P3). | Approved: AC-4 and VAL-6 edited. |
| F3 | No mechanical guard that `okteto.yaml` installs with one command and default values. | Approved: new VAL-17. |
| F4 | DNS rule cannot work in the dev vCluster (P2), nor on OpenShift. | Daniel: keep the standard rule; `extraEgress` in `ci:e2e`; AC-13 and VAL-15 document it. |
| F5 | `helm` waits 5 minutes for a hook Job; `migrate` retries for 10 minutes. | Daniel: document it (AC-13, VAL-15). |
| F6 | SeaweedFS ports without authentication (P4). | Daniel: defer with a record. |
| F7 | Fourth AC-7 precondition (`ag_catalog`) and order evidence for VAL-2. | Daniel: not approved. The grant stays in the documented rights; AC-7 keeps three negative cases. |

A fresh-context reviewer subagent then checked the edited contract and the scaffolds (two blockers, seven should-fix items, eight notes):

| ID | Finding | Resolution |
| --- | --- | --- |
| B1 | `kubectl exec` put the context and namespace flags after `--`, so `exec` ignored them. | Fixed: the flags go before the subcommand (`web/e2e/cluster.ts`). |
| B2 | Story 1.3 returns 401 for `/api/v1/*` without a session, except sign-in and health. VAL-11, VAL-12 and VAL-13 read `instance` without a session. | Daniel: `instance` needs no session, like health (Decision edited). |
| S1 | Exact-body equality on `instance` breaks when the resource gets a field. | Fixed: the tests read `air_gapped` only. |
| S2 | Playwright runs spec files in parallel; the durability spec deletes Pods. | Recorded for T8: `workers: 1` (Code Map). |
| S3 | VAL-4 also requires that a message names no other dependency. | Daniel approved the VAL-4 wording; the test allows the schema in the database message. |
| S4 | VAL-3 uses a listener that closes each connection, and requires an exit no earlier than the timeout. | Daniel approved the VAL-3 wording. |
| S5 | VAL-16 external case did not assert "no bundled Pod selected". | Fixed: assertion added. |
| S6 | VAL-8 failed on a Service without ports. | Fixed. |
| S7 | The harness clears the environment, so every later setting needs a default. | Recorded under Interfaces. |
| N1-N8 | Normative environment names; file-based exclusion; shared Pod label; bucket-create count beyond the oracle; quoted `--set`; CronJob images; probe records. | Design Notes and Code Map updated; the count assertion removed; the tokenizer and the image check fixed; this checklist holds the probe records. |

## Red-phase scaffolds

| File | Test (planned check name) | VAL / AC | Inactive state | Activated by |
| --- | --- | --- | --- | --- |
| `web/e2e/install.spec.ts` | `fresh install is ready with bundled storage @VAL-1` | VAL-1 / AC-1, AC-12 | `test.skip` | T8 removes `.skip` |
| `control-plane/tests/migrate.rs` | `val_2_migrate_prepares_the_database_once` | VAL-2 / AC-2 | `#[ignore = "…"]` line | T1 and T2 remove the line |
| `control-plane/tests/migrate.rs` | `val_3_migrate_retries_then_names_the_host` | VAL-3 / AC-2 | `#[ignore = "…"]` line | T1 removes the line |
| `control-plane/tests/readiness.rs` | `val_4_readyz_follows_the_schema_version` | VAL-4 / AC-3 | `#[ignore = "…"]` line | T2 and T3 remove the line |
| `control-plane/tests/queue.rs` | `val_5_committed_jobs_run_and_rolled_back_jobs_never_run` | VAL-5 / AC-5 | `#[ignore = "…"]` line | T4 removes the line |
| `mise-tasks/check/chart.test.mjs` | `VAL-6 bundled install separates the logins and pins every image` | VAL-6 / AC-4, AC-3 | `test.skip` | T7 removes `.skip` |
| `mise-tasks/check/chart.test.mjs` | `VAL-7 external values render no bundled storage` | VAL-7 / AC-6 | `test.skip` | T7 removes `.skip` |
| `mise-tasks/check/chart.test.mjs` | `VAL-8 agent port has its own Service in each exposure mode` | VAL-8 / AC-11 | `test.skip` | T7 removes `.skip` |
| `control-plane/tests/migrate.rs` | `val_9_external_owner_needs_exactly_the_documented_rights` | VAL-9 / AC-7 | `#[ignore = "…"]` line | T1 and T2 remove the line |
| `web/e2e/durability.spec.ts` | `stored data survives pod deletion @VAL-10` | VAL-10 / AC-8 | `test.skip` | T8 removes `.skip` |
| `web/e2e/install.spec.ts` | `serves the web app and the API from one origin @VAL-11` | VAL-11 / AC-9 | `test.skip` | T8 removes `.skip` |
| `control-plane/tests/instance.rs` | `val_12_instance_reports_the_air_gap_mode_read_only` | VAL-12 / AC-10 | `#[ignore = "…"]` line | T3 removes the line |
| `web/e2e/airgap.spec.ts` | `air-gapped control plane makes no outbound connections @VAL-13` | VAL-13 / AC-10 | `test.skip` | T9 removes `.skip` |
| `mise-tasks/check/chart.test.mjs` | `VAL-16 egress policy follows the air-gap mode` | VAL-16 / AC-10 | `test.skip` | T7 removes `.skip` |
| `mise-tasks/check/chart.test.mjs` | `VAL-17 okteto deploys the chart with one helm command and default values` | VAL-17 / AC-1 | `test.skip` | T7 removes `.skip` |

Support files:

- `control-plane/tests/blackbox/mod.rs` and `database.rs` run the binary and create the databases. They are locked with `--file`. `database.rs` holds the documented rights.
- `web/e2e/cluster.ts` reads cluster state with `kubectl`. It is locked with `--file`.
- `control-plane/tests/blackbox/s3_stub.rs` is a test double and is **not** locked. Dev can extend its wire format for the S3 client. Code Review must compare it with this change.
- `Cargo.toml`, `control-plane/Cargo.toml`, `Cargo.lock`: dev-dependencies `riverqueue =0.5.0`, `serde`, `serde_json` and the `tokio` `time` feature, so the scaffolds compile. `cargo deny` passes.

### Red-phase verification (actual runs, 2026-12-03)

- **Skipped state:** `mise run check:fast` passes with the scaffolds. `node --test` reports 5 skipped chart tests. Playwright lists the four new tests. nextest leaves the six Rust tests ignored.
- **Rust, activated with `--run-ignored only` against a run-unique AGE Pod:**
  - VAL-2, VAL-3 and VAL-9 fail because today's binary has no `migrate` subcommand (`Error: binding 0.0.0.0:8080`).
  - VAL-4 and VAL-12 fail because the binary ignores `ARMOURY_LISTEN_ADDR` ("the control plane does not listen on 127.0.0.1:<port>").
  - VAL-5 passes (P8). It is a proof of the River library and needs no Armoury code. It stays ignored until T4.
- **Chart tests, activated in a temporary copy:** VAL-6 fails with "expected exactly one Postgres-AGE StatefulSet". VAL-7 and VAL-8 fail with `ENOENT` for the `ci/` value files. VAL-16 fails on `ARMOURY_AIR_GAPPED`. VAL-17 is a guard: it passes on today's `okteto.yaml`.
- **Proof that the chart tests can pass:** a correct fake chart in a temporary tree passes all five tests. Each of 29 defects fails its test:
  - VAL-6: telemetry on; the control plane reads the owner Secret; a default password; one password in every database Secret; an image by tag; hook deleted on success; no `pre-upgrade` hook; readiness on `healthz`; a 10Gi volume.
  - VAL-7: external values keep the bundled Postgres; the control plane reads the external owner Secret.
  - VAL-8: Ingress mode keeps `LoadBalancer`; no Service on port 8443.
  - VAL-16: DNS to any destination; the policy restricts ingress; Job Pods not selected; a port-only rule; `networkPolicy.enabled` ignored; the flag not passed; a database rule to every Pod; bundled Pod rules with external values.
  - VAL-17: `--wait`; `--atomic`; a values file; an extra `--set`; a hidden second key; a quoted foreign key; a second `helm` command.
  - This proof found one defect in the scaffold (key order in the `extraEgress` comparison), which is fixed.
- **e2e specs** cannot run yet: no deployment has `readyz`, bundled storage or a policy. Their mechanisms were proven one by one (P5, P6, P7).
- **Locks:** for all 15 planned tests, removing the skip marker keeps the `lock_digest`. The validator sees each test as skipped before the removal and as active after it.
- **Static checks:** `cargo fmt`, `cargo clippy --all-targets -D warnings`, `cargo deny`, Prettier, ESLint and strict `tsc` on `web/e2e` pass.
- No probe file is in the jj change.

### Interfaces the scaffolds impose (Dev must follow them)

- **Binary configuration.** `armoury` reads only these variables: `ARMOURY_DB_HOST`, `ARMOURY_DB_PORT`, `ARMOURY_DB_NAME`, `ARMOURY_DB_USER`, `ARMOURY_DB_PASSWORD`, `ARMOURY_DB_SSLMODE`, `ARMOURY_S3_ENDPOINT`, `ARMOURY_S3_BUCKET`, `ARMOURY_S3_REGION`, `ARMOURY_S3_PATH_STYLE`, `ARMOURY_S3_ACCESS_KEY_ID`, `ARMOURY_S3_SECRET_ACCESS_KEY`, `ARMOURY_AIR_GAPPED`, `ARMOURY_LISTEN_ADDR` (new), `ARMOURY_WEB_ROOT`. `armoury migrate` also reads `ARMOURY_DB_APP_USER` and `ARMOURY_MIGRATE_TIMEOUT` (`3s`, `30s`, `10m`).
- **Later settings need a default.** The harness clears the environment. A later story that adds a required setting, or a listener on a fixed port, breaks VAL-4 and VAL-12 and needs a STORY-1.2 revision.
- **The control plane starts without a database.** It serves `healthz`, `instance` and a 503 `readyz` while the database port is closed. `readyz` follows a change within 30 seconds, without a restart.
- **`migrate` messages.** A missing right must name it: the words "create" and "schema"; "age" and "extension"; the name of the missing application login. With no database answer it retries until its timeout and names the host.
- **Documented rights (VAL-9, VAL-15).** Two `LOGIN` roles; the owner owns the database; `CREATE EXTENSION age`; `GRANT USAGE ON SCHEMA ag_catalog TO <owner> WITH GRANT OPTION`. The chart documentation must list exactly these.
- **Chart value files (Dev-owned).** `charts/armoury/ci/external-values.yaml` sets `db.external.example`, `https://s3.external.example`, `external-owner-secret`, `external-app-secret` and `external-s3-secret`. `ci/agent-nodeport-values.yaml` selects `NodePort`. `ci/agent-ingress-values.yaml` sets class `passthrough-class`, host `agents.external.example` and annotation `example.test/tls-passthrough: "true"`. The files set only documented values; Code Review inspects them.
- **Chart structure.** The Postgres Pod reads the owner, application and superuser Secrets. The SeaweedFS Pod and the control plane read the S3 Secret. The control-plane container is named `control-plane` and gets the `ARMOURY_*` variables directly or from a ConfigMap. The egress policy selects the Deployment and Job Pods through `matchLabels` (use a shared Pod label that is not the Deployment selector). It selects no storage Pod.
- **Egress rules.** Every rule names its destination and its ports. An external database or object store by host name therefore needs an address rule in `networkPolicy.extraEgress`.
- **e2e run.** `mise run e2e` sets `ARMOURY_KUBE_CONTEXT` and `ARMOURY_NAMESPACE` and excludes `durability.spec.ts` and `airgap.spec.ts` by file. `ci:e2e` runs the spec files with `workers: 1`. The air-gap run sets `ARMOURY_E2E_PROBE_IMAGE` (busybox by digest). No `@destructive` tag: a tag changes the reported name.
- **Two `okteto test` runs, one `e2e.xml`.** The second run must not overwrite the first report. A spec that a run does not select must not be reported as skipped. If Dev prefers a seventh report, route the wiring change to Vera (AR).

## AC → VAL → artifact map

| AC | VAL | Method | Artifact or procedure | Owner |
| --- | --- | --- | --- | --- |
| AC-1 | VAL-1, VAL-17 | mechanical | `web/e2e/install.spec.ts`; `mise-tasks/check/chart.test.mjs` | Dev |
| AC-2 | VAL-2, VAL-3 | mechanical | `control-plane/tests/migrate.rs` | Dev |
| AC-3 | VAL-4, VAL-6 | mechanical | `control-plane/tests/readiness.rs`; `mise-tasks/check/chart.test.mjs` (probes) | Dev |
| AC-4 | VAL-6 | mechanical | `mise-tasks/check/chart.test.mjs` | Dev |
| AC-5 | VAL-5 | mechanical | `control-plane/tests/queue.rs` | Dev |
| AC-6 | VAL-7 | mechanical | `mise-tasks/check/chart.test.mjs` | Dev |
| AC-7 | VAL-9 | mechanical | `control-plane/tests/migrate.rs`, `control-plane/tests/blackbox/database.rs` | Dev |
| AC-8 | VAL-10 | mechanical | `web/e2e/durability.spec.ts` | Dev |
| AC-9 | VAL-11 | mechanical | `web/e2e/install.spec.ts` | Dev |
| AC-10 | VAL-12, VAL-13, VAL-16 | mechanical | `control-plane/tests/instance.rs`; `web/e2e/airgap.spec.ts`; `mise-tasks/check/chart.test.mjs` | Dev |
| AC-11 | VAL-8 (+ VAL-15 for the documentation clause) | mechanical + manual | `mise-tasks/check/chart.test.mjs`; documentation inspection | Dev / Test Architect |
| AC-12 | VAL-1, VAL-14 | mechanical + manual | `web/e2e/install.spec.ts`; `ci:e2e` and `e2e` demonstration record | Dev |
| AC-13 | VAL-15 | manual | documentation inspection against `blackbox/database.rs` | Test Architect |

Manual obligations:

- **VAL-14 (Dev, demonstration).** Procedure, oracle, evidence, owner and reason are exact. Add to the record: the Pod names and restart counts before and after `mise run e2e`.
- **VAL-15 (Test Architect, inspection).** The rights list to compare is `Database::create` in `control-plane/tests/blackbox/database.rs`. The record must also show the `extraEgress` DNS note and the hook-timeout note.

Evidence location for all records: `_bmad-output/implementation-artifacts/evidence/1-2/`.

## CI naming check (passes, 2026-12-03)

| VAL | Planned test | Suite and step | Report | Job |
| --- | --- | --- | --- | --- |
| VAL-2, VAL-3, VAL-4, VAL-5, VAL-9, VAL-12 | `val_<n>_…` | nextest database group, `test-db` | `rust-db.xml` | `cluster` |
| VAL-6, VAL-7, VAL-8, VAL-16, VAL-17 | `VAL-<n> …` | node:test, `test-tasks` | `tasks.xml` | `cluster` |
| VAL-1, VAL-10, VAL-11, VAL-13 | `… @VAL-<n>` | Playwright through `okteto test`, `ci:e2e` | `e2e.xml` | `e2e` |

- I ran `mise-tasks/ci/junit-contract` on real reports of the scaffolds. It bound the five node:test cases, the four Playwright cases and the two sampled nextest cases (VAL-3, VAL-12) to `STORY-1.2` with the full planned identity.
- The nextest database group is `package(armoury) & kind(test)`, so all four new Rust files run in `test-db`. `instance.rs` needs no database; T10 can narrow the selector, but the test must stay in a reported suite.
- `chart.test.mjs` needs `helm` and `yq`, which mise pins. The `test-tasks` step already runs under mise.
- STORY-1.1 has its own `@VAL-10` (`smoke.spec.ts`). The adapter binds by contract, file and name, so the two do not mix.
- Condition for T9: both `okteto test` runs reach `e2e.xml` (see Interfaces).

## Residual risks (no contract change)

- **R1.** The e2e specs are locked before a deployment exists. Their mechanisms are proven separately, but a defect needs Correct Course.
- **R2.** `1.1.1.1` must be reachable from the cluster. If it is not, VAL-13 fails at its control with a clear message.
- **R3.** After `ci:e2e`, a `pr-<n>` preview stays air-gapped until its next deploy.
- **R4.** A switch to `graphile_worker` changes the locked `queue.rs`, so it needs a new Revision. P8 makes this unlikely.
- **R5.** The rights of `armoury_app` on River tables and on the graph are not proven here. The first story with a job or a graph query must prove them.
- **R6.** The default DNS rule and the migration Job under the policy are proven by render only (`deferred-work.md`).
- **R7.** Bundled SeaweedFS ports without authentication (`deferred-work.md`).
- **R8.** `helm` reports a hook timeout after 5 minutes on a slow database start; the documentation states it (AC-13).
- **R9.** AC-2 "in that order" has no direct oracle (Daniel's decision); Code Review inspects it.

## Implementation checklist (per task)

- [ ] T1: `postgres` module and `armoury migrate`. Remove `#[ignore]` from VAL-3; red, then green. VAL-2 and VAL-9 turn green with T2.
- [ ] T2: `blob` module and bucket creation. Remove `#[ignore]` from VAL-2 and VAL-9; red, then green in `test-db`.
- [ ] T3: `readyz`, `instance`, error envelope, `ARMOURY_LISTEN_ADDR`. Remove `#[ignore]` from VAL-4 and VAL-12; red, then green.
- [ ] T4: remove `#[ignore]` from VAL-5 and run it in `test-db`. The dev-dependency exists already.
- [ ] T5, T6: chart (subcharts, Secrets, Job, policy, probes, agent Service).
- [ ] T7: `charts/armoury/ci/*.yaml`. Remove `.skip` from VAL-6, VAL-7, VAL-8, VAL-16 and VAL-17; red, then green.
- [ ] T8: `playwright.config.ts` (`workers: 1`), `mise-tasks/e2e` (file-based exclusion, context and namespace). Remove `.skip` from VAL-1, VAL-10 and VAL-11.
- [ ] T9: `okteto.yaml` (`airGapped`, `extraEgress`, `ARMOURY_E2E_PROBE_IMAGE`), `ci:e2e` (second deploy, one `e2e.xml`). Remove `.skip` from VAL-13. Run the VAL-14 demonstration.
- [ ] T10: documentation (VAL-15 is for the reviewer), nextest selector.

After approval, the only allowed edit to a locked file is removing its skip markers.

## Running the tests

```sh
mise run check                                   # test-db runs the Rust tests; test-tasks runs chart.test.mjs
node --test mise-tasks/check/chart.test.mjs      # VAL-6, VAL-7, VAL-8, VAL-16, VAL-17
mise run e2e                                     # VAL-1, VAL-11 against mise run dev (no destructive spec)
mise run ci:e2e                                  # all e2e specs in a fresh namespace
```

## Workflow checklist validation (step 5)

The TEA `checklist.md` items pass, with these recorded deviations:

- **One scaffold per mechanical VAL-*, not per AC.** The contract fixes the planned test names, so the leaf titles carry the VAL ID. The AC IDs are in each file header and in the map above.
- **Two scaffolds pass when activated today.** VAL-5 proves a library and needs no Armoury code (P8). VAL-17 is a guard for a rule that today's `okteto.yaml` already meets; mutation runs prove that it can fail. Both stay skipped until their task.
- **No data factory, faker or merged fixture.** The tests use run-unique names (process ID, time, `randomUUID`). Playwright Utils is not installed.
- **No `data-testid` or mock list.** The story adds no UI element. The only test double is `s3_stub.rs`.
- **No effort estimate.** The Build spec holds the task plan.
- **Final runs after the last edit:** `mise run check:fast` exit 0 (19 task tests pass, 5 skipped); `mise run check:test-db` 1 passed, 6 skipped; activated VAL-3 and VAL-12 fail; activated VAL-6, VAL-7, VAL-8 and VAL-16 fail. The activated database tests (VAL-2, VAL-4, VAL-9) were run red before the last assertion-only edits; those edits are after the failing line.

## Status and next step

- **Test Architect review: passed** (Murat, TEA ATDD session 2026-12-03). The draft was challenged, probed in the dev cluster and reviewed by a fresh-context reviewer. Every blocker is fixed or decided. Red runs, mutation runs and the CI naming check are recorded above.
- **Product approval: given** by Daniel in this session, for intent, scope, ACs, risk, oracles and the manual VAL-14 and VAL-15, with the edits that he selected.
- The separate JJ APPROVAL change records the digest and the `### Locked Tests` table: the eight planned test files plus `control-plane/tests/blackbox/mod.rs`, `control-plane/tests/blackbox/database.rs` and `web/e2e/cluster.ts`.
- Next: resume `bmad-build` with the spec path, after approved-phase validation passes.
