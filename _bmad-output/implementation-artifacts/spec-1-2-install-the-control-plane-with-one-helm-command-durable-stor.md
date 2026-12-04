---
title: 'Story 1.2: Install the control plane with one Helm command, durable storage included'
type: 'feature'
created: '2026-12-03'
status: 'done'
route: 'dispatch'
baseline_commit: '917cd406c503206b114d2c6f3c69c5eff5048162'
review_loop_iteration: 0
story_key: '1-2-install-the-control-plane-with-one-helm-command-durable-stor'
context:
  - '{project-root}/_bmad/custom/instructions/implementation.md'
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-context.md'
  - '{project-root}/docs/agent-readiness.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Acceptance Contract

- Contract ID: STORY-1.2
- Revision: 2
- Risk: high

### Intent

A SecOps engineer must get a running control plane with one `helm install` and no tickets to the platform team. Today the chart deploys only a stateless control plane. Add bundled Postgres-AGE and SeaweedFS on persistent volumes, a migration Job that prepares the schema with two separate logins, a readiness signal tied to the schema version, the River job queue proof, opt-in external database and object store, an air-gapped mode with no outbound connections, and a separate agent port. Prove install, durability, same origin and air gap against real images in `mise run ci:e2e`.

### Scope

- In scope: local subcharts `postgres-age` and `seaweedfs` in `charts/armoury`; umbrella values for `airGapped`, the bundled or external database and object store; generated passwords in Secrets; the `armoury migrate` subcommand and its Helm hook Job; capability modules `postgres` (pool, migration runner, AGE bootstrap, grants), `blob` (S3 client), `health` (`healthz`, `readyz`) and `instance` (`GET /api/v1/instance`); `control-plane/migrations/`; the River transactional enqueue test; the agent port Service and optional TLS-passthrough Ingress; the optional egress NetworkPolicy; chart render tests; Playwright install, durability, same-origin and air-gap specs; `okteto.yaml`, `mise-tasks/ci/e2e` and `mise-tasks/e2e` changes; README and chart documentation.
- Out of scope: product tables (sessions 1.3, ledger and partitions 2.1); the maintenance CronJob (2.1); the River client and worker loop in the running control plane (the first story with a real job); the agent listener and mTLS (3.1); health sizes and PVC headroom (2.x); chart publication, signing and default release image digests (Epic 10); the static outbound check (10.3); HA.

### Boundaries & Constraints

**Always:** pin every crate (`=x.y.z`), npm package and image (by `@sha256` digest, also in chart values); follow ARCH25 (capability modules, `main.rs` wiring only, one `thiserror` enum per capability, no `unwrap`/`expect` outside tests and startup); change `api/openapi.yaml` and run `mise run gen:api`, never edit generated code; pass explicit Okteto and kube contexts and namespaces (D3); keep `mise run dev` working (PROC3); keep the locked STORY-1.1 tests passing unchanged.

**Never:** `--wait`, `--atomic` or `--rollback-on-failure` in the documented install or in `okteto.yaml`; the owner password or a superuser password in the control-plane Pod; credentials in logs, Helm output (`NOTES.txt`) or the repository; an upstream third-party chart dependency; any outbound connection from the control plane except to the configured database and object store; destructive e2e specs (Pod deletion, redeploy) outside a namespace that `ci:e2e` created or the preview `pr-<n>`; `helm` against a cluster from a task (deployments go through Okteto).

**Decisions (agent-owned, recorded):**

- Liveness stays `GET /api/v1/healthz` (200 while serving). Readiness is a new `GET /api/v1/readyz`: 200 `{"status":"ready","schema_version":<n>}` when the database answers, the applied sqlx schema version is at least the version compiled into the binary and the configured bucket exists; otherwise 503 with the error envelope, code `not_ready`, and a message that names the failing dependency. Both are unauthenticated (Story 1.3 exempts health).
- The air-gap mode is `GET /api/v1/instance`, which returns `{"air_gapped": <bool>}` from the deployment configuration. The API has no operation that changes it. It needs no session and declares no role, like the health operations (user decision, TEA ATDD).
- The schema version is the highest applied `sqlx` migration. The first migration creates the AGE graph `armoury`. Grants are re-applied on every `armoury migrate` run, so a replaced external application login gets its rights. No product table is created in this story.
- `armoury migrate` runs River migrations (`riverqueue-migrate`), then `sqlx` migrations, then grants, then creates the bucket when it does not exist. It retries the first database connection for up to 10 minutes (`ARMOURY_MIGRATE_TIMEOUT`, default `10m`), then exits non-zero naming the host and the last error. The Job is a `post-install,pre-upgrade` hook with delete policy `before-hook-creation`, so a failed Job stays for inspection.
- Bundled Postgres runs `apache/age:release_PG18_1.8.0` (digest pinned) as a StatefulSet with a PVC mounted at `/var/lib/postgresql`; its init script creates `armoury_owner` (owns database `armoury`, `CREATEDB` not granted), `armoury_app` and the AGE extension. The superuser password is in a third Secret that only the Postgres Pod reads.
- Bundled SeaweedFS runs `chrislusf/seaweedfs:4.56` (digest pinned) as a single-node StatefulSet (`weed mini`, S3 on 8333, admin UI off) with a PVC at `/data`; its S3 keys are in a Secret.
- Generated passwords and keys use `lookup` so `helm upgrade` keeps them. PVC defaults: Postgres 20Gi, SeaweedFS 50Gi, the cluster default StorageClass.
- The agent port is 8443, container port name `agent`. Default Service type `LoadBalancer`; values select `NodePort` or an Ingress with TLS passthrough (class, host and annotations from values; the Service is then `ClusterIP`).
- External database values name host, port, database, SSL mode, both login names and two existing Secrets. External object store values name endpoint, bucket, region, path style and one existing Secret. Either external block disables its bundled subchart.
- Install, durability, same-origin and air-gap checks are Playwright specs in `web/e2e/`, run by `okteto test` inside `ci:e2e`, so their results reach the existing `e2e.xml` report (Contract CI Wiring unchanged). Specs that read Kubernetes state use the test container's namespace credentials. `mise run e2e` runs only the non-destructive specs.
- Durability deletes the control-plane, Postgres and SeaweedFS Pods, because the data lives in the storage Pods.
- `ci:e2e` deploys the default values, runs the install, same-origin and durability specs, then redeploys the same namespace with `airGapped: true` through `okteto deploy` and runs the air-gap specs.
- The River proof is a database-group integration test. If it cannot pass, the queue switches to `graphile_worker` (pinned) in this story and the test proves the same behaviour.
- The egress NetworkPolicy selects the control-plane Pods and the migration Job Pods. It allows DNS to the cluster DNS Pods, the database host and port, the object store host and port, and the rules listed in `networkPolicy.extraEgress` (for external endpoints given by address). `networkPolicy.enabled` is empty by default, which means "follow `airGapped`"; `true` or `false` overrides it.
- The air-gap e2e spec checks egress from inside the control-plane Pod's network namespace with an ephemeral container (pinned busybox digest), so no extra Pod matches the Deployment selector.

**Decisions (user, 2026-12-03):**

- OQ-1 → The README documents the future published one-liner `helm install armoury oci://ghcr.io/infantry-cloud/charts/armoury --namespace armoury --create-namespace` and states that it works from the first release (Epic 10). The install test proves the same chart with only the image references set by Okteto.
- OQ-2 → The chart ships an optional egress NetworkPolicy that is on by default when `airGapped` is true. The proof uses the dev cluster's NetworkPolicy enforcement, which Daniel enabled on 2026-12-03 (see Assumptions).
- Spec size → Daniel kept the full spec (about 7,500 tokens) and all goals of the epics story.

**Decisions (user, 2026-12-03, TEA ATDD):**

- VAL-13 control → One test cannot span the air-gapped redeploy. The control is the test container, which the policy does not select: it connects to the blocked targets in the same test. The blocked targets are `1.1.1.1:80`, `1.1.1.1:53` and `kubernetes.default.svc.cluster.local:443`.
- DNS rule → The policy allows DNS (UDP and TCP 53) to the Pods `k8s-app=kube-dns` in `kube-system`. The dev vCluster serves DNS on backend port 1053 from Pods that this rule does not select (probe 2026-12-03), so the air-gapped redeploy in `ci:e2e` passes a DNS rule through `networkPolicy.extraEgress`. The default DNS rule is proven by render only. The chart documentation names `extraEgress` for other DNS setups.
- Chart oracles → AC-4 means the database Secrets when it says "only the application Secret" (the control plane also reads the S3 keys). The chart has no default password. The bundled SeaweedFS runs with `-master.telemetry=false`, because `weed mini` reports telemetry by default (NFR4); `weed mini` 4.56 has no `-telemetry` flag.
- Deploy guard → VAL-17 checks that `okteto.yaml` installs the chart with one `helm` command and sets only the image references, `airGapped` and `networkPolicy.extraEgress`.
- Hook timeout → `helm` waits 5 minutes for a hook Job by default, and `migrate` retries for 10 minutes. The chart documentation states this and names `--timeout`.
- SeaweedFS ports → `weed mini` serves its filer, WebDAV and admin ports without authentication (probe 2026-12-03). Hardening is deferred (`deferred-work.md`); this story does not change scope.
- Instance access → `GET /api/v1/instance` needs no session, like `healthz` and `readyz`: the flag is one boolean and is not sensitive, and Story 1.3 returns 401 for other operations without a session. Story 1.3 exempts it together with health.
- Oracle wording → VAL-3 uses an address where no database answers (a listener that closes each connection) and requires an exit no earlier than the timeout. VAL-4 states, for each case, the dependency that the `readyz` message names and the ones that it must not name.
- Not approved → a fourth AC-7 precondition (owner `USAGE` on schema `ag_catalog`) and order evidence for VAL-2. AC-7, VAL-2 and VAL-9 keep their text.

### Sources

- [Source: _bmad-output/planning-artifacts/epics.md#Story 1.2: Install the control plane with one Helm command, durable storage included]
- [Source: _bmad-output/planning-artifacts/epics.md#ARCH2, ARCH3, ARCH4, ARCH5, ARCH8, ARCH19, ARCH22, ARCH34, PROC2, NFR4, NFR10]
- [Source: _bmad-output/planning-artifacts/architecture.md#Data boundary (line 482); #Complete Project Directory Structure; #Implementation Patterns]
- [Source: _bmad-output/implementation-artifacts/epic-1-context.md]
- [Source: docs/agent-readiness.md#Aggregate gate; #Contract CI Wiring; D3]

### Assumptions and Dependencies

- The STORY-1.1 gate, Okteto dev loop and `ci:e2e` work (Story 1.1 done).
- Okteto namespaces of the dev cluster get dynamically provisioned ReadWriteOnce volumes from the default StorageClass (`ceph-rbd`; probe PVC bound and written on 2026-12-03).
- `okteto test` containers carry Kubernetes credentials for their namespace (Okteto documentation).
- The dev cluster enforces NetworkPolicy: the vCluster syncs its policies to the host's Cilium (`sync.toHost.networkPolicies`, IaC `stacks/deploy/dev/vcluster-k8s.yaml`, applied by Daniel on 2026-12-03). On 2026-12-03 a Pod selected by a deny-all egress policy could not reach `1.1.1.1`, and an unselected Pod could (probe namespace created and deleted).
- crates.io, npmjs, Docker Hub and the Okteto Registry are reachable during development and CI.

### Acceptance Criteria

- AC-1 [P0]: Given a fresh namespace and default values (only the image references set from the build), when the chart is installed with one `helm upgrade --install` without `--wait` or `--atomic`, then the control plane, the bundled Postgres-AGE and the bundled SeaweedFS start, both storage Pods use bound PersistentVolumeClaims, the migration Job succeeds, and the control plane reports ready on `GET /api/v1/readyz` without a second command.
- AC-2 [P0]: Given the migration Job, when it runs as `armoury_owner`, then it applies River migrations, then `sqlx` migrations, creates the AGE graph `armoury`, grants `armoury_app` its rights and creates the bucket if absent, in that order; a second run changes nothing and exits 0; `armoury_app` owns no schema or table and cannot create one; with the database unreachable it retries until its timeout (default 10 minutes), then exits non-zero naming the host; no password appears in its output.
- AC-3 [P0]: Given the control plane running as `armoury_app`, when `GET /api/v1/readyz` is called before the schema version reaches the compiled version, or while the database or bucket is unreachable, then it returns 503 with the error envelope, code `not_ready` and a message naming the dependency; once all three are ready it returns 200 with the schema version; `GET /api/v1/healthz` returns 200 throughout; the chart's readiness probe uses `readyz` and the liveness probe uses `healthz`.
- AC-4 [P0]: Given the bundled database, when the chart renders, then it creates both logins and the AGE extension, the owner and application passwords are generated (the chart has no default password) and are in two separate Secrets, of the database Secrets the control-plane Pod references only the application Secret, the migration Job references the owner Secret, the bundled SeaweedFS runs with telemetry off, the bundled images are `apache/age:release_PG18_1.8.0` and `chrislusf/seaweedfs:4.56` pinned by digest, and every rendered image carries `@sha256:`.
- AC-5 [P0]: Given the River queue (`riverqueue =0.5.0`), when a test enqueues a job inside a database transaction and commits, then a worker runs it; when a job is enqueued in a transaction that rolls back, then it never runs within the observation window that saw the committed job run. If this cannot pass, the queue is `graphile_worker` and the same test passes.
- AC-6 [P0]: Given values for an external Postgres-AGE and an external S3 endpoint, when the chart renders, then no bundled Postgres or SeaweedFS object (StatefulSet, Service, PVC, Secret) is rendered, and the control plane and the migration Job read the external host, endpoint and the named existing Secrets.
- AC-7 [P0]: Given an external database with two logins and the AGE extension installed by an administrator, when `armoury migrate` runs with an owner login that has exactly the rights the chart documentation lists, then it succeeds; when one listed precondition is missing (owner cannot create schemas, AGE extension absent, application login absent), then it exits non-zero with a message naming that precondition.
- AC-8 [P0]: Given a running install with a marker row stored in Postgres and a marker object stored in the bucket, when the control-plane, Postgres and SeaweedFS Pods are deleted and rescheduled, then the control plane reports ready again and both markers read back unchanged (NFR10).
- AC-9 [P0]: Given the running control plane, when a browser requests `/`, then it receives the SPA, and `/api/v1/healthz` and `/api/v1/instance` answer from the same origin.
- AC-10 [P0]: Given an install with `airGapped: true`, when the control plane runs and serves requests, then the chart renders an egress NetworkPolicy for the control-plane and migration Job Pods that allows only DNS, the configured database and object store and the values-listed extra rules, the control plane reports ready under that policy, any other outbound connection from the control-plane Pod fails, and `GET /api/v1/instance` returns `{"air_gapped": true}`; with default values no policy renders and `instance` returns `false`; `networkPolicy.enabled` overrides the default in both modes; no API operation changes the mode (NFR4).
- AC-11 [P1]: Given the chart values, when the chart renders, then the control plane exposes a separate agent port 8443 through its own Service, `LoadBalancer` by default, `NodePort` when selected, or a `ClusterIP` Service with an Ingress for TLS passthrough when selected; the chart documentation states that an Ingress that ends TLS is not supported for the agent port because the control plane ends mTLS itself (listener in Story 3.1).
- AC-12 [P1]: Given `mise run ci:e2e`, when it runs, then it deploys the built images into a fresh namespace (or the `pr-<n>` preview), runs the install, same-origin, durability and air-gap specs there, and deletes the namespace afterwards; `mise run e2e` against `ARMOURY_NAMESPACE` runs no destructive spec.
- AC-13 [P1]: Given the README and the chart documentation, when a reader follows them, then they show the one-line install without `--wait` or `--atomic`, every value named in AC-6, AC-10 and AC-11 with its default, that the NetworkPolicy needs a CNI that enforces egress policies, that a cluster whose DNS Pods are not `k8s-app=kube-dns` in `kube-system` on port 53 (for example a vCluster, OpenShift or NodeLocal DNSCache) needs a DNS rule in `networkPolicy.extraEgress`, that a slow database start can make `helm` report a hook timeout while the migration Job continues and that `--timeout` is the remedy, and the exact external database rights confirmed by AC-7.

### Validation Design

| VAL ID | Covers | Method | Level | Planned check or procedure | Expected evidence | Owner | Manual reason |
| --- | --- | --- | --- | --- | --- | --- | --- |
| VAL-1 | AC-1, AC-12 | mechanical | e2e | `web/e2e/install.spec.ts::fresh install is ready with bundled storage @VAL-1` | In the `ci:e2e` namespace: `readyz` returns 200; the Postgres and SeaweedFS StatefulSets are ready with Bound PVCs; the migration Job has succeeded; `e2e.xml` carries the result | Dev | - |
| VAL-2 | AC-2 | mechanical | integration | `control-plane/tests/migrate.rs::val_2_migrate_prepares_the_database_once` | `#[sqlx::test]` in `test-db`: after `migrate` as a run-unique owner role, River tables, `_sqlx_migrations` and graph `armoury` exist; the app role can connect and read the schema version; the app role owns nothing and `CREATE SCHEMA`/`CREATE TABLE` fail for it; a second run exits 0 with no new migration | Dev | - |
| VAL-3 | AC-2 | mechanical | integration | `control-plane/tests/migrate.rs::val_3_migrate_retries_then_names_the_host` | With an address where no database answers and a 3-second timeout, `migrate` tries the connection more than once, exits non-zero no earlier than its timeout naming the host, and its captured output does not contain the password | Dev | - |
| VAL-4 | AC-3 | mechanical | integration | `control-plane/tests/readiness.rs::val_4_readyz_follows_the_schema_version` | With a local stub S3 endpoint that answers the bucket check: before `migrate`, `readyz` 503 with code `not_ready` naming the schema and not the bucket; after, 200 with the version; with the pool pointed at a closed port, 503 naming the database and not the bucket; with the stub answering 404 for the bucket, 503 naming the bucket and not the database or the schema; `healthz` 200 in every case | Dev | - |
| VAL-5 | AC-5 | mechanical | integration | `control-plane/tests/queue.rs::val_5_committed_jobs_run_and_rolled_back_jobs_never_run` | Committed job runs once; the rolled-back job never runs while the committed job is observed running and for 5 seconds after | Dev | - |
| VAL-6 | AC-4, AC-3 | mechanical | analysis | `mise-tasks/check/chart.test.mjs::VAL-6 bundled install separates the logins and pins every image` | `helm template` with default values: two login Secrets plus the superuser and S3 Secrets; the three database passwords differ from each other, and they and the S3 secret key differ between two renders; of the database Secrets, the control-plane Pod spec references only the application Secret; the Job references the owner Secret and carries the hook annotations; probes use `readyz` and `healthz`; every `image:` has `@sha256:`; the SeaweedFS container runs with `-master.telemetry=false`; both PVC templates have the default sizes | Dev | - |
| VAL-7 | AC-6 | mechanical | analysis | `mise-tasks/check/chart.test.mjs::VAL-7 external values render no bundled storage` | `helm template` with external values: no object from `postgres-age` or `seaweedfs`; control-plane and Job environment name the external host, endpoint and the given Secret names | Dev | - |
| VAL-8 | AC-11 | mechanical | analysis | `mise-tasks/check/chart.test.mjs::VAL-8 agent port has its own Service in each exposure mode` | Default: a separate `LoadBalancer` Service on 8443 to port `agent`; `NodePort` when selected; Ingress mode: `ClusterIP` Service plus an Ingress with the given class, host and annotations; the main Service is unchanged | Dev | - |
| VAL-9 | AC-7 | mechanical | integration | `control-plane/tests/migrate.rs::val_9_external_owner_needs_exactly_the_documented_rights` | An owner role created with exactly the documented rights migrates successfully; three variants, each missing one precondition, fail with a message naming it | Dev | - |
| VAL-10 | AC-8 | mechanical | e2e | `web/e2e/durability.spec.ts::stored data survives pod deletion @VAL-10` | The spec writes a marker row and a marker object, deletes the three Pods by name, waits for `readyz` 200 and reads both markers back; it refuses to run outside an `armoury-ci-` or `pr-` namespace | Dev | - |
| VAL-11 | AC-9 | mechanical | e2e | `web/e2e/install.spec.ts::serves the web app and the API from one origin @VAL-11` | `/` returns the SPA HTML; `/api/v1/healthz` and `/api/v1/instance` return JSON from the same base URL | Dev | - |
| VAL-12 | AC-10 | mechanical | integration | `control-plane/tests/instance.rs::val_12_instance_reports_the_air_gap_mode_read_only` | `GET /api/v1/instance` returns the configured flag for `true` and `false`; `PUT`, `PATCH`, `POST` and `DELETE` return 405 | Dev | - |
| VAL-13 | AC-10 | mechanical | e2e | `web/e2e/airgap.spec.ts::air-gapped control plane makes no outbound connections @VAL-13` | After the air-gapped redeploy: the NetworkPolicy exists; `readyz` returns 200; `instance` returns `true`; from an ephemeral container in the control-plane Pod, TCP connections to the database and object store succeed, and connections to `1.1.1.1:80`, `1.1.1.1:53` and `kubernetes.default.svc.cluster.local:443` fail within 5 seconds each; in the same test the test container, which the policy does not select, connects to those three targets, so the failures come from the policy | Dev | - |
| VAL-16 | AC-10 | mechanical | analysis | `mise-tasks/check/chart.test.mjs::VAL-16 egress policy follows the air-gap mode` | `helm template`: default values render no NetworkPolicy; `airGapped=true` renders one `Egress` policy for the control-plane and Job Pods with only DNS, database and object store rules (bundled and external values); `extraEgress` rules appear unchanged; `networkPolicy.enabled=false` with `airGapped=true` renders none; `networkPolicy.enabled=true` with defaults renders it; the control-plane env has `ARMOURY_AIR_GAPPED` equal to `airGapped` | Dev | - |
| VAL-17 | AC-1 | mechanical | analysis | `mise-tasks/check/chart.test.mjs::VAL-17 okteto deploys the chart with one helm command and default values` | `okteto.yaml` `deploy` has exactly one `helm` command, an `upgrade --install` of `charts/armoury`; it has no `--wait`, `--atomic`, `--rollback-on-failure`, `--values`, `-f`, `--set-file` or `--set-string`; its `--set` and `--set-json` keys are only `control-plane.image.ref`, `agent.image.ref`, `airGapped` and `networkPolicy.extraEgress` | Dev | - |
| VAL-14 | AC-12 | manual | demonstration | Run `mise run ci:e2e` and save its output; list namespaces with `okteto namespace list`; run `mise run e2e` against the `mise run dev` deployment and list its Pods before and after | All four e2e specs pass against images from the Okteto Registry; the namespace is gone afterwards; `mise run e2e` ran only non-destructive specs and Pod names and restarts are unchanged; observation record saved | Dev | Needs the real Okteto Platform; the CI `e2e` job repeats it on every run |
| VAL-15 | AC-13 | manual | inspection | Read `README.md` and `charts/armoury/README.md`; compare the documented external rights with the roles created in VAL-9 | The one-liner has no `--wait`/`--atomic`; every AC-6, AC-10 and AC-11 value and default is listed; the rights list equals the VAL-9 grants; the TLS-termination limit, the CNI requirement for the NetworkPolicy, the `extraEgress` DNS rule for other DNS setups and the hook-timeout note with `--timeout` are stated | Test Architect | Documentation accuracy needs human judgement |

### Open Questions

- None.

### Change Control

After approval, any change to intent, scope, sources, assumptions, acceptance criteria, validation oracles, risk, or required evidence creates a new revision and requires product and validation reapproval. A validation-mechanism-only refinement with an unchanged oracle requires Test Architect approval and rerunning affected checks. Never weaken the contract to match an implementation.

</frozen-after-approval>

## Code Map

- `control-plane/src/main.rs` -- wiring only today (tracing, listener on 8080, `httpapi::router`). Add the `migrate` subcommand (plain `std::env::args`, no CLI crate), read configuration from `ARMOURY_*` env, build the pool and S3 client, pass them to modules.
- `control-plane/src/httpapi/mod.rs` -- `Api` implements generated traits; the `Health` impl moves to `health/`. Keep the `/api` 404 routes and the SPA fallback; keep its three tests.
- `control-plane/src/httpapi/server/generated/` -- generator output, never edit; `mise run gen:api` regenerates it and `web/src/lib/api/schema.d.ts`.
- `api/openapi.yaml` -- add `GET /api/v1/readyz` (200 `Readiness`, 503 error envelope) and `GET /api/v1/instance` (`Instance {air_gapped}`, no session and no role, like health); add the shared `Error` schema (`{error:{code,message,details}}`).
- New modules: `control-plane/src/postgres/` (config, pool, `migrate`, grants, connection retry), `control-plane/src/blob/` (S3 config, bucket check and create), `control-plane/src/health/` (`healthz`, `readyz`), `control-plane/src/instance/` (air-gap flag). New `control-plane/migrations/` (first migration creates graph `armoury`).
- `Cargo.toml` -- `sqlx =0.9.1` is pinned; add `riverqueue-migrate =0.5.0`, `riverqueue =0.5.0` (dev-dependency for VAL-5), `thiserror`, an S3 client (smallest crate that does path-style S3 with static keys; pin exactly) and `jiff` if needed. `control-plane/Cargo.toml` moves `sqlx` to `[dependencies]` with `macros`.
- r2: TEA ATDD changes the locked `chart.test.mjs` VAL-6 flag and the harness passwords (`control-plane/tests/blackbox/mod.rs`, `database.rs`, `migrate.rs`). Build only removes the VAL-6 skip marker and reruns; it does not edit those files.
- `control-plane/tests/val_3_age.rs` -- locked STORY-1.1 test; do not edit. New tests `migrate.rs`, `readiness.rs`, `queue.rs`, `instance.rs` sit beside it; tests that need no database go in the source module instead.
- `.config/nextest.toml` -- database group is `package(armoury) & kind(test)`; deferred-work asks Story 1.2 to choose the selector. Keep it unless a non-database integration test appears; `instance.rs` needs no database, so make it a unit test in `instance/` or narrow the selector to `binary_id(armoury::migrate) | ...`.
- `mise-tasks/check/test-db` and `test-db.yaml` -- run-unique AGE Pod; tests create run-unique roles because Postgres roles are cluster-wide.
- `charts/armoury/` -- umbrella `Chart.yaml` adds dependencies `postgres-age` and `seaweedfs` (local subcharts with conditions); top-level values `airGapped`, `postgres`, `objectStore`; subcharts see only their own values and `global`, so shared settings render in umbrella templates (Secrets, Job, a ConfigMap of `ARMOURY_*` env) or move under `global`.
- `charts/armoury/charts/control-plane/templates/deployment.yaml` -- no `replicas` (okteto up owns it; `check/chart` enforces); add env from the ConfigMap and the application Secret, port `agent` 8443, probes `readyz`/`healthz`. `_helpers.tpl` holds the digest guard; reuse its pattern for the new images.
- `charts/armoury/templates/NOTES.txt` -- must not print passwords.
- `mise-tasks/check/chart` -- probe digests for lint and render; keep its checks. New `mise-tasks/check/chart.test.mjs` (node:test, `test-tasks` step, `tasks.xml`).
- New `charts/armoury/templates/networkpolicy.yaml` (umbrella, because it needs the database and object store settings). DNS in the vCluster is CoreDNS in `kube-system`; the vCluster rewrites namespace and pod selectors when it syncs the policy to the host, so prove the DNS rule in the e2e run, not only in the render test.
- `okteto.yaml` -- `deploy` passes `--set airGapped="${ARMOURY_AIR_GAPPED:-false}"` and `--set-json networkPolicy.extraEgress=...` (the dev vCluster DNS rule, from a variable); no `--wait` and no other value (VAL-17). `test.e2e` runs Playwright in the pinned image. The `okteto test` container already has `kubectl` on the PATH and a kubeconfig for its namespace (ATDD probe), so the specs need no client library. It sets `ARMOURY_E2E_PROBE_IMAGE` to a busybox image pinned by digest (VAL-13).
- `mise-tasks/ci/e2e` -- second `okteto deploy --var ARMOURY_AIR_GAPPED=true` into the same namespace, then the air-gap test run; keep cleanup and report moves. Both test runs must reach `e2e.xml`: the second run must not overwrite the first, and a spec that a run does not select must not appear as skipped (select by file, never with `test.skip`). Locked STORY-1.1 tests `mise-tasks/cluster-context.test.mjs` (VAL-15) and `mise-tasks/ci/ci.test.mjs` (VAL-16) must still pass.
- `mise-tasks/e2e`, `web/playwright.config.ts` -- exclude the destructive spec files (`durability.spec.ts`, `airgap.spec.ts`) from `mise run e2e` by file. Do not use a tag: a tag changes the reported test name, and the locked titles have none. Run the spec files one after the other (`workers: 1`), because the durability spec deletes Pods. `web/e2e/smoke.spec.ts` is locked; do not edit.
- `README.md`, new `charts/armoury/README.md` -- one-liner, values, external rights, TLS-termination limit.

## Tasks & Acceptance

**Execution:**
- [x] T1 `Cargo.toml`, `control-plane/Cargo.toml`, `control-plane/src/postgres/`, `control-plane/migrations/`, `control-plane/src/main.rs` -- configuration, pool, `armoury migrate` with retry, River and sqlx migrations, graph and grants -- AC-2, AC-7 via VAL-2, VAL-3, VAL-9
- [x] T2 `control-plane/src/blob/` -- S3 client, bucket check and create in `migrate` -- AC-2, AC-3 via VAL-2, VAL-4
- [x] T3 `api/openapi.yaml`, generated output, `control-plane/src/health/`, `control-plane/src/instance/`, `control-plane/src/httpapi/mod.rs` -- `readyz`, `instance`, error envelope -- AC-3, AC-10 via VAL-4, VAL-12
- [x] T4 `control-plane/tests/queue.rs`, `Cargo.toml` -- River transactional enqueue proof (fallback `graphile_worker`) -- AC-5 via VAL-5
- [x] T5 `charts/armoury/charts/postgres-age/`, `charts/armoury/charts/seaweedfs/`, umbrella `Chart.yaml`, `values.yaml`, `templates/` -- bundled storage, Secrets, migration Job, external values, egress NetworkPolicy -- AC-1, AC-4, AC-6, AC-10 via VAL-1, VAL-6, VAL-7, VAL-16
- [x] T6 `charts/armoury/charts/control-plane/` -- env, probes, agent Service and Ingress -- AC-3, AC-11 via VAL-6, VAL-8
- [x] T7 `mise-tasks/check/chart.test.mjs`, `mise-tasks/check/chart`, `charts/armoury/ci/` -- render tests, their value files and the deploy guard -- AC-1, AC-4, AC-6, AC-10, AC-11 via VAL-6, VAL-7, VAL-8, VAL-16, VAL-17
- [x] T8 `web/e2e/install.spec.ts`, `web/e2e/durability.spec.ts`, `web/playwright.config.ts`, `mise-tasks/e2e` -- install, same-origin and durability specs; destructive guard -- AC-1, AC-8, AC-9, AC-12 via VAL-1, VAL-10, VAL-11, VAL-14
- [x] T9 `web/e2e/airgap.spec.ts`, `okteto.yaml`, `mise-tasks/ci/e2e` -- air-gapped redeploy and the ephemeral-container egress proof -- AC-10, AC-12 via VAL-13, VAL-14
- [x] T10 `README.md`, `charts/armoury/README.md`, `.config/nextest.toml`, `AGENTS.md` layout lines -- documentation and database-test selector -- AC-13 via VAL-15

### Review Findings

Code Review 2026-12-03, session `76080879-d429-4ac4-8468-6f79cf3ca953`, range `1fc6f293..225b67a9` (all 11 story-1.2 changes). Layers: Blind Hunter (BH), Edge Case Hunter (EC), Verification Gap (VG), Acceptance Auditor (AA), plus the TEA Test Review report (TR).

- [x] [Review][Patch] S3 client follows `HTTP(S)_PROXY`/`ALL_PROXY`, an outbound target that is not the object store (Never rule, NFR4); add `.no_proxy()` [control-plane/src/blob/mod.rs:101]
- [x] [Review][Patch] `armoury_app` can `CREATE TEMP TABLE` (PUBLIC keeps `TEMPORARY` on the database), against AC-2 "cannot create one"; revoke it in `grant()` and test it [control-plane/src/postgres/migrate.rs:157]
- [x] [Review][Patch] `airGapped: "false"` (a string) renders the NetworkPolicy while `instance` reports `false`; compare as a string [charts/armoury/templates/_helpers.tpl:47]
- [x] [Review][Patch] An application role without `LOGIN` passes the "application login absent" precondition [control-plane/src/postgres/migrate.rs:137]
- [x] [Review][Patch] No test for `readyz` 503 when the object store is unreachable or refuses (AC-3), or that 503 messages hold no host, port or endpoint (R8) [control-plane/tests/readiness_store.rs]
- [x] [Review][Patch] No test for the owner precondition `USAGE WITH GRANT OPTION` on `ag_catalog` (R19) [control-plane/tests/grants.rs]
- [x] [Review][Patch] No test for the bucket retry until the migrate deadline (R1) [control-plane/src/blob/mod.rs:168]
- [x] [Review][Patch] No render test for `helm.sh/resource-policy: keep` on generated Secrets (R2) or readiness `timeoutSeconds` (R6) [mise-tasks/check/chart-external.test.mjs]
- [x] [Review][Patch] `grants.rs` does not use the application login for a real River insert (sequence grant), `ag_catalog` usage or graph-table rights (VG6, BH12) [control-plane/tests/grants.rs]
- [x] [Review][Patch] Air-gapped external host names: no non-locked check that the policy holds only DNS and `extraEgress` rules (TR route b) [mise-tasks/check/chart-external.test.mjs]
- [x] [Review][Patch] README says `migration.timeout` bounds only the database connection; the bucket step uses the same deadline since R1 [charts/armoury/README.md:19,40]
- [x] [Review][Patch] No statement that the S3 client trusts only public CAs (R9 documented it for Postgres only) [charts/armoury/README.md]
- [x] [Review][Patch] `NOTES.txt` does not say that the control plane is ready only after the `<release>-migrate` Job [charts/armoury/templates/NOTES.txt]
- [x] [Review][Patch] The busybox probe image digest is outside Renovate (the locked `airgap.spec.ts` comment says Renovate sees it) [renovate.json:31]
- [x] [Review][Defer] TEA Test Review HIGH findings in locked tests (TR: VAL-16 external loop runs zero times `chart.test.mjs:302`, VAL-9 loops over empty lists `migrate.rs:265`, VAL-8 `if`/`continue` `chart.test.mjs:245`, VAL-5 blind 5 s sleep `queue.rs:92`) — deferred: Daniel chose recorded test debt (2026-12-03); all tests pass, and the non-locked `chart-external.test.mjs` now closes the VAL-16 external gap. Fix at the next revision that touches these files.
- [x] [Review][Defer] `pre-upgrade` hook deadlock on an upgrade that adds a Secret the Job reads (BH, EC) [charts/armoury/templates/migrate-job.yaml:12] — deferred: already recorded (Build B2/R20), Daniel's decision.
- [x] [Review][Defer] Migration Job under the egress policy proven by render only (BH) [web/e2e/airgap.spec.ts] — deferred: already recorded (TEA ATDD, Stories 10.3/10.4).
- [x] [Review][Defer] Bundled storage Pods accept connections from every Pod; SeaweedFS filer has no authentication (BH) [charts/armoury/charts/seaweedfs/templates/statefulset.yaml:37] — deferred: already recorded (TEA ATDD, before Story 2.1).
- [x] [Review][Defer] No `imagePullSecrets` and undocumented bundled image values for a private registry mirror (BH) [charts/armoury/values.yaml] — deferred: new public surface; belongs to the air-gap journey (Epic 10).
- [x] [Review][Defer] The application login cannot create new AGE labels (needs `CREATE` on schema `armoury` and `ag_label` writes) (BH) [control-plane/src/postgres/migrate.rs:164] — deferred: no graph data in this story; decide label creation by migration in the first graph story.
- [x] [Review][Defer] `lookup` returns nothing under `helm template` (Argo CD), so each sync makes new passwords (BH) [charts/armoury/templates/_helpers.tpl] — deferred: needs `existingSecret` values (new public surface).
- [x] [Review][Defer] An S3 5xx while SeaweedFS starts is not retried, so the Job fails (EC) [control-plane/src/blob/mod.rs:173] — deferred: unverified, medium if true; settle by probing `weed mini` S3 answers during its start.

Rejected:

- BH3/AA3 (low): `ci:e2e` leaves a `pr-<n>` preview air-gapped until the next deploy; the PR path is not used today (SD-17) and the fix adds a redeploy. Listed as an automation blind spot.
- BH4 (low): uncached `readyz` queries; adding a cache adds state (Build R8 rejected it).
- BH5: LoadBalancer default for the agent port is a contract decision.
- BH9: 10 m migrate timeout over Helm's 5 m is a contract decision; AC-13 documents `--timeout`.
- BH10/EC6 (low): retry of permanent login errors; each attempt logs the cause (Build R18).
- BH11 (low): application login equal to the owner or a superuser; operator values are trusted, the guard adds branches.
- BH14 (low): 409 on bucket create needs two concurrent Jobs; `before-hook-creation` runs one.
- BH15 (low): `42501` readiness message; a new enum variant for a rare state (Build R7).
- BH17 (low): duplicated storage host names; `ci:e2e` fails at once on a drift.
- BH19 (low): loose IPv4 pattern; an invalid CIDR fails loudly at apply.
- BH20 (false): `ponytail:` is required by `project-context.md`.
- EC2 (low): other `networkPolicy.enabled` strings; a `fail` guard for a typo.
- EC5 (low): an overflow panic needs `ARMOURY_MIGRATE_TIMEOUT` near `u64::MAX`.
- EC8 (low): liveness during Postgres init; measured init 4 s (`danielboothcloud`, 21:35:46 to 21:35:50 UTC) against a window of about 50 s.
- EC9 (low): explicit spec list in `okteto.yaml`; a VAL-tagged spec that CI does not run fails `ci:contracts`.
- AA5 (low): `--force-conflicts` is a recorded dev-cluster decision; VAL-17 allows it.
- AA6 (false): Build sets `done` before review by design (story-contract.md Lifecycle 4).

### Closure (2026-12-04)

Closed under `_bmad/custom/story-lifecycle.md` (lean reset, SD-18).

- Review: Code Review 2026-12-03 (findings above). 14 patches applied in change `ksmvmywx`; 8 findings deferred to `deferred-work.md`; no high or medium finding is open.
- Local gate: `mise run check` and `mise run check:test-db` (10 of 10 database tests) passed on the pushed stack (2026-12-03).
- CI: run 47231319214 on `develop` commit `cebdecc3f5ee`: `fast`, `cluster`, `e2e` (with the air-gapped redeploy), `codeql` and `ci-gate` succeeded (2026-12-04T00:12Z). https://github.com/Infantry-Cloud/Armoury/actions/runs/47231319214
- Not filled: the Delivery Evidence ledger and the Review Record below. The lean reset removed them.

## Contract Approval

- Status: approved
- Approved by: Daniel
- Validation approved by: Murat (TEA ATDD session 2026-12-03)
- Approved at: 2026-12-03T21:22:43Z
- Contract digest: sha256:536e4d66f6c629a43c11bb89d2db1f780f17b8f62cf86ae45c5c4e37e199222f
- Validation artifacts: `_bmad-output/test-artifacts/atdd-checklist-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md`; `control-plane/tests/migrate.rs`; `control-plane/tests/readiness.rs`; `control-plane/tests/queue.rs`; `control-plane/tests/instance.rs`; `control-plane/tests/blackbox/mod.rs`; `control-plane/tests/blackbox/database.rs`; `control-plane/tests/blackbox/s3_stub.rs`; `mise-tasks/check/chart.test.mjs`; `web/e2e/install.spec.ts`; `web/e2e/durability.spec.ts`; `web/e2e/airgap.spec.ts`; `web/e2e/cluster.ts`

### Locked Tests

| Path | Lock digest |
| --- | --- |
| web/e2e/install.spec.ts | sha256:d695939697f17d0d21ba39ad27a2becbb3a58d0fb112bb066564dce8d803f9a2 |
| control-plane/tests/migrate.rs | sha256:b8ab394425d286f7e27b8652df202ba88b243d79f22fc5fcca60ee2d3f8bf194 |
| control-plane/tests/readiness.rs | sha256:d55b9ae932836b6510d5e04608a416879be707dde8abf9903a3c5de773de9159 |
| control-plane/tests/queue.rs | sha256:bae7a06b4b58a407434b0c862b0b4ca3352042760b588ee193205a714c886752 |
| mise-tasks/check/chart.test.mjs | sha256:187367e112a0ac820b27fc8218c0abc5853162fad3f5cfe573d4430cb5d1f0d1 |
| web/e2e/durability.spec.ts | sha256:05d0c438d4706f493182b689c2079b8388d9419271651888915595c8f6cb3a69 |
| control-plane/tests/instance.rs | sha256:4baf2a18442f32782a2c83f987db5692a3aefa6e60269eb7c4ab74ec8d2048e3 |
| web/e2e/airgap.spec.ts | sha256:afca961b118a5ea214ee1fecaae561846f0b7f423051d6035b5cb21d64b81c33 |
| control-plane/tests/blackbox/mod.rs | sha256:1700c915a4c57414b835452077d78e05bdfe027587ed5e830413fcbce9c12f13 |
| control-plane/tests/blackbox/database.rs | sha256:c2cabdadda289df24647d072678584851f4e52176d2f7f20fa76cb827fe3a230 |
| web/e2e/cluster.ts | sha256:b9af5e9bc02d207c168bfb254ba035725ff7debcb8f665694143c06f3bbd8cb8 |

## Delivery Evidence

### Validation Results

| VAL ID | Result | Evidence | Build or run |
| --- | --- | --- | --- |

### Exceptions

| VAL ID | Reason | Owner | Expires |
| --- | --- | --- | --- |

### Review Record

- Reviewed by: pending
- Review session: pending
- Reviewed at: pending

## Implementation Notes

- Implementation session: e1c6b09c-cdff-4f01-b06c-e94c5bbb5ee6
- Implementation stage: jj change `zlurskkq` (`feat(story-1.2): implement the one-command Helm install`), baseline `917cd406c503206b114d2c6f3c69c5eff5048162`.
- Locked tests: only skip markers removed (`#[ignore = "ATDD red phase…"]` lines, `test.skip` → `test`). VAL-6 keeps its `test.skip` (blocker B1 below).
- Red phase: the ATDD run of 2026-12-03 (checklist "Red-phase verification") is the red evidence for VAL-2/3/4/9/12 (no `migrate`, no `ARMOURY_LISTEN_ADDR`) and VAL-7/8/16 (missing values files, no `ARMOURY_AIR_GAPPED`); no new red run was made in this session.

### Evidence candidates (Dev, not independent)

Evidence files: `_bmad-output/implementation-artifacts/evidence/1-2/`. All on the working copy of change `zlurskkq`; no CI run yet.

| VAL | Result | Evidence |
| --- | --- | --- |
| VAL-1 | PASS | `ci-e2e-run3.log`, `e2e.xml` (`mise run ci:e2e`, namespace `armoury-ci-20261203195228-2141-9486`) |
| VAL-2 | PASS | `test-db-run1.log` (`mise run check:test-db`) |
| VAL-3 | PASS | `test-db-run1.log`; `val-3-val-12-local.log` |
| VAL-4 | PASS | `test-db-run1.log` |
| VAL-5 | PASS (River; no `graphile_worker` switch) | `test-db-run1.log` |
| VAL-6 | PASS (r2, skip marker removed in `rvmxpznu`) | `r2-chart-tests.log`; `r2-check-gate.log` (`check:test-tasks`) |
| VAL-7, VAL-8, VAL-16, VAL-17 | PASS | `node --test mise-tasks/check/chart.test.mjs` (also in `check:test-tasks`) |
| VAL-9 | PASS | `test-db-run1.log` |
| VAL-10, VAL-11 | PASS | `ci-e2e-run3.log`, `e2e.xml` |
| VAL-12 | PASS | `test-db-run1.log`; `val-3-val-12-local.log` (now in the fast tier, see nextest) |
| VAL-13 | PASS | `ci-e2e-run3.log`, `e2e.xml` (after the air-gapped redeploy) |
| VAL-14 | PASS (candidate; manual demonstration) | `ci:e2e` part: all specs pass, namespace deleted (`namespaces-after-ci-e2e.txt`); `mise run e2e` part against `mise run dev`: only `install.spec.ts` and `smoke.spec.ts` ran, Pod names, UIDs and restarts unchanged (`val-14-e2e-dev.log`) |

### Blockers and decisions for review

- **B1 (Correct Course, VAL-6):** `chart.test.mjs` requires the element `-telemetry=false`, but `weed mini` 4.56 has no such flag ("flag provided but not defined: -telemetry", probe 2026-12-03); the flag is `-master.telemetry=false`, which the chart uses. VAL-6 stays skipped until TEA fixes the oracle.
- **B2 (user, dev loop):** `mise run dev` in `danielboothcloud` upgrades a Story 1.1 release that has no storage. The `pre-upgrade` migration hook then waits for Secrets and a database that the same upgrade creates only after the hook, so the upgrade times out (`dev-loop-upgrade-from-1-1.log`). A fresh install works (`ci:e2e`). The namespace needs a one-off reset by Daniel (for example `okteto destroy` there); agents may not delete in `ARMOURY_NAMESPACE`. The same deadlock recurs for any later upgrade that adds a Secret the Job reads.
- Agent decisions: S3 client `rusty-s3 =0.12.0` (sans-IO signing) with `reqwest =0.13.5` (rustls, no proxy support); River tables in schema `river`, `_sqlx_migrations` in `public`, graph schema `armoury`. External settings and Secret names live under `global.postgres.external` and `global.objectStore.external`, because subcharts see only `global`. The control-plane Pod restarts on every upgrade (revision annotation), because the umbrella's settings ConfigMap cannot be hashed in the subchart. `okteto.yaml` passes `--force-conflicts`, because the dev vCluster rewrites `.spec.type` of the agent `LoadBalancer` Service; the agent Service is `<release>-agent-port`, because Okteto derives a host name of at most 63 characters from `<service>-<namespace>`. `tests/instance.rs` runs in the fast tier (`.config/nextest.toml`).
- **B3 (user or Vera, gate):** `mise run check` passes every step up to `codeql`, which reports `rust/hard-coded-cryptographic-value` twice in the locked harness `control-plane/tests/blackbox/mod.rs:23-24` (test-only passwords). The only sanctioned dismissal (a rule-wide `query-filters` exclude) would also hide the rule in product code, so no dismissal was made. `check:contracts` passes on its own. Evidence: `check-gate.log`.
- r2 resume (2026-12-03): contract r2 approved (change `oopsrrvn`); B1 and B3 closed by the r2 ATDD change `kykvmtvv` (VAL-6 flag, per-run harness passwords; `check:codeql` no results). Implementation continues in change `rvmxpznu`; `baseline_commit` stays the parent of `zlurskkq`, so the review diff covers the whole implementation.
- B2 resolved: Daniel ran `okteto destroy` in `danielboothcloud` and restarted `mise run dev`. A fresh install has both StatefulSets ready, PVCs Bound, `armoury-migrate` Complete, and `readyz` 200 (`evidence/1-2/dev-loop-after-reset.log`).
- r2 finish (change `rvmxpznu`): VAL-6 `test.skip` removed (validator `approved` still VALID); `mise run check` exit 0, every step including `test-db`, `api`, `codeql` (no results) and `contracts` (`evidence/1-2/r2-check-gate.log`); VAL-14 `mise run e2e` part recorded (`evidence/1-2/val-14-e2e-dev.log`). The `ci:e2e` evidence (VAL-1, VAL-10, VAL-11, VAL-13) is from `zlurskkq`; r2 changed only test harness passwords and the VAL-6 flag, so it was not rerun. No CI run yet.
- pi-lens reports render errors for `postgres-age`, `seaweedfs` and `control-plane` rendered alone; they use umbrella helpers and `global` and render only as part of `charts/armoury` (`helm lint --strict` passes).
- Implementation session: 4a0cea65-cba9-4e1d-a07b-ea11da3edfb8
- Review loop 0 patches (change `rvmxpznu`, R1–R25 "patch" rows): bucket step retried while unreachable until the migrate deadline (`blob::Store::ensure_bucket_until`); generated Secrets `helm.sh/resource-policy: keep` and README uninstall note; PostgreSQL 15 minimum and corrected `REVOKE` NOTE; merged `e2e.xml` root without totals; durability runs as a second Playwright command (`test-results/e2e-durability.xml`, own `--output` because Playwright empties its output directory); readiness probe `timeoutSeconds: 10`; `readyz` messages without host, port or endpoint, bucket error logged at info; `verify-ca`/`verify-full` public-CA limit documented; `checksum/init-script` removed; `post-install,pre-upgrade` in both READMEs; blob unit tests (region body, virtual host, 404/403); owner precondition `USAGE WITH GRANT OPTION`; StatefulSet names at most 52 characters; new non-locked `control-plane/tests/grants.rs` and `mise-tasks/check/chart-external.test.mjs`. The control plane gets no `ARMOURY_DB_APP_USER` (Job only, Design Notes), so the chart test asserts its application login through `ARMOURY_DB_USER`.
- Review loop 0 checks: `evidence/1-2/review-0-test-db.log` (test-db narrowed to `migrate`, `readiness`, `grants`: 5 passed); `evidence/1-2/review-0-fast.log` (chart, chart-external, cluster-context, ci tests and the armoury unit tests). `ci:e2e` and the full gate were not rerun here (R5 and R4 need `ci:e2e`).
- Review loop 0 verification (Build orchestrator, after the patches, change `rvmxpznu`): `validate --phase approved --require-jj` VALID. `mise run check`: every step passes (`test-rust` 11/11, `test-db` 7/7 with `grants.rs`, `codeql` no results) up to `contracts`, which fails as expected: status `in-review` makes the spec delivered-phase, and only Code Review writes Delivery Evidence and the Review Record (`evidence/1-2/review-0-check-gate.log`, CodeQL progress lines removed, R16). `mise run ci:e2e` exit 0: install and smoke before durability, then the air-gap spec; namespace `armoury-ci-20261203222937-19469-24817` deleted (`evidence/1-2/review-0-ci-e2e.log`). The merged `evidence/1-2/review-0-e2e.xml` holds 5 test cases, and `ci/junit-contract` binds VAL-1, VAL-10, VAL-11 and VAL-13 to STORY-1.2 with their full file identity.

## Spec Change Log

- 2026-12-03 — Build planning (change `wrlwunsn`). Daniel answered OQ-1 (A, future OCI one-liner) and OQ-2 (chart egress NetworkPolicy, on by default when air-gapped; proof through cluster enforcement) and kept the full spec. Daniel enabled `sync.toHost.networkPolicies` on the dev vCluster (IaC repository); the probe on 2026-12-03 showed that a deny-all egress policy now blocks `1.1.1.1`. AC-10, AC-13, VAL-13, VAL-15 and T5/T7/T9 updated; VAL-16 added. Revision 1, never approved.
- 2026-12-03 — CHECKPOINT 1: Daniel approved the plan (product review, "Approve and stop"). Build status `ready-for-dev`. Contract Approval stays `draft`; the next step is TEA ATDD (`bmad-testarch-atdd`) with this spec path.
- 2026-12-03 — TEA ATDD (change `uykssnns`). Daniel approved these draft-contract edits in the session: AC-4 and VAL-6 (database Secrets wording, generated passwords, SeaweedFS telemetry off), VAL-13 (same-time control from the test container; three named blocked targets), new VAL-17 (deploy guard for AC-1), AC-13 and VAL-15 (DNS note for `extraEgress`, hook-timeout note). He kept the standard DNS rule, deferred the SeaweedFS port hardening and declined a fourth AC-7 precondition and VAL-2 order evidence. T7 and the `okteto.yaml` Code Map line follow. Probe records are in the ATDD checklist. After the independent review he also approved: `instance` needs no session (Story 1.3 would otherwise break VAL-11, VAL-12 and VAL-13), and the VAL-3 and VAL-4 evidence wording. Design Notes and Code Map now state the normative environment names, the file-based exclusion of destructive specs, `workers: 1` and one `e2e.xml` for two test runs. Revision 1, never approved before this session.
- 2026-12-03 — Correct Course r2 (change `ulmvnors`, `_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-03.md`, approved by Daniel). Class: semantic (VAL-6 expected evidence). VAL-6 and the "Chart oracles" decision now name `-master.telemetry=false`: `weed mini` 4.56 has no `-telemetry` flag (B1). AC-4 is unchanged. B3: the locked harness gets per-run passwords so CodeQL stays clean; no contract text changes. The r1 approval (change `pmvzyyrz`) and its locks are superseded; Contract Approval is draft again. Evidence to rerun: VAL-6, and VAL-2, VAL-3, VAL-4, VAL-5, VAL-9, VAL-12 (`check:test-db`). Next: Build CHECKPOINT 1, then TEA ATDD for the test changes and the r2 approval. B2 (dev namespace reset) needs no contract change; see `deferred-work.md`.
- 2026-12-03 — CHECKPOINT 1 for r2 (change `tstkrwkn`): Daniel approved the plan (product review, "Approve and stop"). Build status `ready-for-dev`. One Code Map line names the r2 test files that only TEA changes. Contract Approval stays `draft`; next is TEA ATDD (`bmad-testarch-atdd`) with this spec path.
- 2026-12-04 — Closed under the lean story lifecycle (SD-18, `sprint-change-proposal-2026-12-03-lean-reset.md`): review complete, CI run 47231319214 green for `cebdecc3`. The Acceptance Contract, Contract Approval and Delivery Evidence sections stay as history; nothing validates them.

## Review Triage Log

Build step 4, review loop 0, 2026-12-03 (diff `917cd406..rvmxpznu`). Layers: Blind Hunter (BH), Edge Case Hunter (EC), Verification Gap (VG), Acceptance Auditor (AA).

| ID | Finding | Verdict | Route | Evidence |
| --- | --- | --- | --- | --- |
| R1 | BH1, AA1: `migrate` calls `ensure_bucket` once; the Job has `backoffLimit: 0` | medium | patch | Nothing orders the Job after the SeaweedFS StatefulSet; a late S3 port fails the Job and `readyz` stays 503 until a second command (AC-1). |
| R2 | BH2, EC5: reinstall over retained PVCs makes new passwords | medium | patch | `helm uninstall` keeps volumeClaimTemplate PVCs and deletes the Secrets; `lookup` then generates new passwords that the roles on disk do not have. |
| R3 | BH4, EC2, EC10: `REVOKE CREATE ON SCHEMA public` is a no-op for a non-owner on PostgreSQL 13/14 | low | patch | On PG < 15 the bootstrap superuser owns `public`, so `armoury_app` keeps CREATE there; the README states no minimum version and the NOTE comment overclaims. |
| R4 | BH5, AA3: merged `e2e.xml` keeps the first run's totals | low | patch | `evidence/1-2/e2e.xml` says `tests="4"` around 5 test cases. |
| R5 | BH6: VAL-1 runs after the durability spec | medium | patch | `ci-e2e-run3.log:125-126`: Playwright orders files by name, so VAL-1 saw the restarted Pods, not the fresh install. |
| R6 | BH7, EC4, AA2: readiness probe uses the 1 s default timeout | low | patch | `readyz` may wait 3 s for a connection and 5 s for S3; a slow healthy dependency flaps the Pod. |
| R7 | BH8: a 403 or 5xx from S3 reads "does not answer"; the cause is logged at debug | low | patch | `health/mod.rs` maps every `bucket_exists` error to one message. The `42501` part is false: `migrate` re-applies the grants, so its advice fixes a lost grant. |
| R8 | BH9: public `readyz` messages contain the internal database host and S3 endpoint | low | patch | `health/mod.rs` formats `host:port` and the endpoint into the unauthenticated 503 body. Caching part rejected: not demonstrated, adds state. |
| R9 | BH10: `verify-ca`/`verify-full` cannot trust a private CA | medium | patch | `sqlx` `tls-rustls` uses `webpki-roots` and the chart mounts no CA; the README offers both modes without the limit. Smallest fix: document it. |
| R10 | BH11: no render-time warning for an air-gapped external host name | low | reject | The chart README and `values.yaml` tell the user to add `extraEgress` for host names; a `fail` adds a branch and blocks DNS-aware CNI setups. |
| R11 | BH12: `checksum/init-script` restarts Postgres for a script that never reruns | low | patch | The init script runs only on an empty data directory, so the restart is only downtime. |
| R12 | BH12: StatefulSet `serviceName` is not headless | false | reject | No consumer uses per-Pod DNS names; Kubernetes accepts a ClusterIP governing Service. |
| R13 | BH13, VG other: READMEs call the Job only a `post-install` hook | low | patch | `migrate-job.yaml` has `post-install,pre-upgrade`; the install warning in both READMEs omits `pre-upgrade`. |
| R14 | BH14: `ponytail:` comment anchor | false | reject | `project-context.md` requires `ponytail:` for intentional shortcuts. |
| R15 | BH15: spec, sprint and Linear status disagree; no CI run | false | reject | Step 5 syncs sprint status; Code Review owns Linear and CI evidence. `ci:e2e` reruns after these patches. |
| R16 | BH16: about 300 KB of CodeQL progress output in evidence logs | low | patch | The new gate log after the patches keeps the result lines only; `atdd-r2-codeql.log` stays as the ATDD record that the checklist cites. |
| R17 | BH17, VG4: no test for the region body, virtual-host URLs or S3 status mapping | low | patch | All Rust tests use `us-east-1` and path style, and the stub ignores the body. |
| R18 | BH3, EC3: `migrate` retries a wrong password or missing database for 10 minutes | low | reject | Each attempt logs the cause at warn and the final error carries the last error; a fail-fast branch adds complexity for a setup mistake. |
| R19 | EC1, EC9: owner `USAGE` on `ag_catalog` without GRANT OPTION passes the precondition | medium | patch | The GRANT to `armoury_app` then only warns, so `migrate` succeeds and the README claim "fails with a message that names a missing one" is false. |
| R20 | EC6: `pre-upgrade` hook deadlock | medium | defer | Recorded B2; Daniel deferred the hook change (`deferred-work.md`). |
| R21 | EC7: release names over 39 (Postgres) or 42 (SeaweedFS) characters | low | patch | The `controller-revision-hash` label is the StatefulSet name plus 11 characters and must fit 63. |
| R22 | EC8: liveness probe can kill Postgres during a long crash recovery | low | reject | Recovery over about 60 s needs a large database; a startup probe is a new guard for a state not shown here. |
| R23 | EC11: no egress rule for an external host name (AC-10) | false | reject | The contract decision limits chart rules to endpoints given by address and names `extraEgress` for others. |
| R24 | VG1: no test that `armoury_app` can use the River and graph schemas | low | patch | Pre-verified gap; ATDD residual risk R5 named it. Add a non-locked test. |
| R25 | VG2, VG3, BH11 test part: VAL-7/VAL-16 do not check most external settings or IPv4 egress rules | low | patch | Pre-verified gaps; add a non-locked chart test file. |
| R26 | AA4: Implementation Notes keep stale B1/B3 lines | low | reject | The fix edits this build's spec. |

## Design Notes

- Environment names (normative since ATDD: the locked tests set and read them; the chart sets them on the container `control-plane`, with an explicit `ARMOURY_DB_PORT`; also `ARMOURY_LISTEN_ADDR`, default `0.0.0.0:8080`, and `ARMOURY_MIGRATE_TIMEOUT`): `ARMOURY_DB_HOST`, `ARMOURY_DB_PORT`, `ARMOURY_DB_NAME`, `ARMOURY_DB_USER`, `ARMOURY_DB_PASSWORD` (from a Secret key), `ARMOURY_DB_SSLMODE`, `ARMOURY_DB_APP_USER` (grants, Job only), `ARMOURY_S3_ENDPOINT`, `ARMOURY_S3_BUCKET`, `ARMOURY_S3_REGION`, `ARMOURY_S3_PATH_STYLE`, `ARMOURY_S3_ACCESS_KEY_ID`, `ARMOURY_S3_SECRET_ACCESS_KEY`, `ARMOURY_AIR_GAPPED`.
- Helm runs post-install hooks right after it creates resources when `--wait` is absent, so the Job must tolerate a Postgres that is still starting; the control plane stays not ready until the Job finishes, and `okteto deploy --wait` then waits for the Deployments.
- `okteto up` copies the Deployment's env and Secret references into the dev container, so `mise run dev` gets the same database settings.

## Verification

**Commands:**
- `mise run check` -- expected: exit 0, all fast and cluster steps, including the new database tests and chart tests
- `mise run ci:e2e` -- expected: exit 0, all e2e specs pass, the namespace is deleted
- `uv run _bmad/custom/scripts/validate_story_contract.py validate --phase draft _bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md` -- expected: no errors
