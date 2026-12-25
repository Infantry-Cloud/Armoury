---
stepsCompleted: [1, 2, 3, 4, 5, 6, 7, 8]
lastStep: 8
status: 'complete'
completedAt: '2026-06-14'
revisedAt: '2026-11-01'  # backend Go → Rust (control plane + agent)
amendedAt: '2026-11-07'  # Correct Course: sprint-change-proposal-2026-11-07-aliases.md (readiness blocker 9, vulnerability ID aliases; A1–A6), sprint-change-proposal-2026-11-07-readiness.md (readiness blockers B1–B8) and sprint-change-proposal-2026-11-07.md (UX spines ux-Armoury-2026-11-06; FR32/FR33); earlier: sprint-change-proposal-2026-11-05.md (readiness fixes, FR31/NFR12)
inputDocuments:
  - _bmad-output/planning-artifacts/prds/prd-Armoury-2026-06-11/prd.md
  - _bmad-output/planning-artifacts/prds/prd-Armoury-2026-06-11/addendum.md
  - _bmad-output/planning-artifacts/briefs/brief-Armoury-2026-06-11/brief.md
  - _bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/DESIGN.md
  - _bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/EXPERIENCE.md
  - _bmad-output/planning-artifacts/research/market-software-supply-chain-security-research-2026-06-11.md
workflowType: 'architecture'
project_name: 'Armoury'
user_name: 'Daniel'
date: '2026-06-13'
---

# Architecture Decision Document

_This document builds collaboratively through step-by-step discovery. Sections are appended as we work through each architectural decision together._

## Project Context Analysis

_Historical analysis from before the decisions below. Where it names GUAC as a component, the later decision applies: GUAC is deferred and the AGE graph in PostgreSQL is used (Core Architectural Decisions)._

### Requirements Overview

**Functional Requirements (33 across 6 groups):**

- **Fleet Inventory (FR1–FR5, FR29, FR31, FR32):** Two ingestion sources — registry/package-feed enumeration (FR1, FR29) and a live Kubernetes cluster agent (FR3) — joined into one inventory with shipped-vs-running reconciliation (FR4), honest coverage gaps (FR5) and the signature status of registry artifacts, verified against trusted signers (FR32). _Architecturally: pull-based connectors + central Syft SBOM generation (FR2). An optional CI scan (FR31) submits an artifact by digest or upload; the server still does all scanning (NFR12)._
- **Consistent Scanning & Lifecycle Freshness (FR6–FR10):** Single fleet-wide Grype config (FR6); feed-driven re-evaluation of _stored_ SBOMs without rebuilds (FR7); evaluation provenance recorded (FR8); continuous auto-onboarding within 1h (FR9); air-gapped signed feed bundles (FR10). _Architecturally: the core asynchronous job/scheduler + feed-versioning subsystem, decoupled from builds._
- **Enrichment & Prioritization (FR11–FR15, FR33):** Multi-source post-NVD enrichment (KEV, EPSS, CNA, OSV) with per-datum source attribution (FR11–FR12); end-of-life data for packages, attributed the same way (FR33); deterministic, explainable ordering in severity groups (FR13); triage decisions as first-class versioned data (FR14); VEX ingest + emit (FR15).
- **Blast-Radius & Posture (FR16–FR20, FR30):** Fleet posture landing view (FR16); sub-minute blast-radius query over the graph (FR17); artifact detail (FR18); exportable answers, stored as evidence (FR19); Prometheus metrics, pull-only (FR20); a data-quality score distinct from risk (FR30).
- **Compliance Evidence (FR21–FR25):** CRA pack as first instance of an extensible pack architecture over the evidence graph (FR21–FR22); evidence collected continuously, generated on demand (FR23); PDF + machine-readable companions (FR24); Sigstore/operator-key signed (FR25).
- **License Compliance (FR26–FR28):** Grant across its full surface (SBOM/image/filesystem) (FR26); fleet allow/deny policy surfaced as findings (FR27); embedded in evidence packs (FR28).

**Non-Functional Requirements (architecture-driving):**

- **NFR1 (30-min time-to-value, visibly populating)** + **NFR5 (1-hour feed re-evaluation)** + **NFR2 (sub-minute blast-radius)** — three hard performance gates that constrain the job pipeline and query layer.
- **NFR3 (scale anchor):** hundreds of repos, thousands of images, ≤10 clusters — sizing target for storage, graph, and scheduler.
- **NFR4 (self-hosted Helm, fully air-gapped, no phone-home)** — constrains every external dependency and the signing/feed-update design.
- **NFR6 (declarative OIDC + bootstrap admin; 3 roles: admin / analyst / read-only auditor).**
- **NFR7 (Armoury's own releases SLSA/Sigstore-attested).**
- **NFR8 (honest degradation — failures always visible in posture + metrics).**
- **NFR9 (read-only, watch/list-only cluster agents; never cluster-admin).**
- **NFR10 (single-instance control plane v1; durable evidence survives loss).**
- **NFR11 (append-only, tamper-evident evidence store).**
- **NFR12 (server-side evaluation — Syft, Grype, Grant and policy run only on the control plane; clients only identify artifacts or supply bytes).**

### Scale & Complexity

- Primary domain: **self-hosted full-stack** (SvelteKit/shadcn-svelte SPA + control-plane backend + per-cluster read-only K8s agents, Helm-delivered).
- Complexity level: **High / enterprise** — distributed, graph-backed, compliance-grade, dual-mode (connected + air-gapped).
- Estimated major architectural components: **~10** — UI; API/query layer; graph store (GUAC); SBOM/scan orchestrator + scheduler; feed-ingestion & re-evaluation engine; enrichment aggregator; evidence store (append-only); pack generator + signer; cluster agent; metrics endpoint.

### Technical Constraints & Dependencies

- **Named OSS substrate (non-negotiable):** Syft, Grype, GUAC, Grant, Sigstore/cosign. Architecture orchestrates these as components, does not reinvent them. Multi-scanner neutrality is **rejected, not deferred** — go hard on Syft+Grype only.
- **Kubernetes-native delivery:** Helm chart; control plane runs in the customer's existing cluster.
- **Air-gapped parity:** every feed/update/signing path must have an offline equivalent; no capability may silently require internet.
- **GUAC's role is an open architectural decision:** system-of-record vs. rebuildable projection over our own evidence store. Treating GUAC as a derived, rebuildable index (our store as source-of-truth) contains its incubating-maturity risk and keeps NFR1/NFR2 off GUAC's pre-1.0 guarantees. GUAC's multi-service footprint (NATS, collectors, GraphQL) pressures NFR1 (install) as much as NFR2 (query) — it may even belong off the install path (crack A7).
- **Re-evaluation re-matches every stored SBOM (amended 2026-12-22):** NFR5 (1-hour fleet-wide) is a batch-throughput problem, bounded by the CPU of the control plane. The first design was a feed-delta join; the measurements of Stories 4.8 and 4.15 showed that the delta costs more than it saves at the scale anchor. No image is pulled and no SBOM is made again.
- **K8s API as running-truth has resolution gaps (crack A3):** running digests may come from registries Armoury isn't connected to, mutable tags, mirror/proxy digests, or third-party sidecars — so "what's running" can be under-counted, not just incomplete (see R7).
- **Single primary registry assumed in first session** (extensible after).

### Cross-Cutting Concerns Identified

- **Air-gapped operation is an architectural axis (likely an instance-mode), not a feature** — it reshapes signing, feed ingress, _and_ enrichment ingress (KEV/EPSS/OSV/CNA must ride the offline bundle too, beyond FR10/FR25).
- **Evidence integrity & provenance** — append-only storage, tamper-evidence, pack signing, source attribution on every datum.
- **Agent state-recovery model (open):** buffer-and-replay vs. stateless re-derive from the K8s API on reconnect — with reconnect-storm implications (see R3 coupling note).
- **Honest degradation** — coverage gaps, stale feeds, disconnected agents, unmatched running digests must surface as first-class data through API → UI → metrics.
- **RBAC** — admin/analyst/read-only-auditor enforced across every surface and the pack generator.
- **Observability** — Prometheus pull-only; _no_ in-product notifications anywhere. (The Findings nav badge shows the Needs-attention count — what needs a decision — and is not a new-findings notification; badges for new findings stay banned.)
- **Determinism & explainability** — issue ordering (FR13: severity groups, actively exploited first within each) and data-quality (FR30) must be reproducible and inspectable.

### Architectural Risk Register (pre-decision)

Non-obvious risks surfaced during context analysis, carried forward into the decision steps. (R6 — a single-instance batch/query workload-isolation mandate — was considered and cut: NFR10 is a deliberate v1 simplification, not a constraint to architect around.)

| #   | Risk                                                                                                                      | Detection / mitigation hook                                                                                           |
| --- | ----------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| R1  | GUAC query latency degrades non-linearly at upper scale anchor → blast-radius slips past "seconds" (NFR2)                | Query-latency SLO from day one, surfaced via NFR8 path. Favors GUAC-as-rebuildable-projection — _but the rebuild-from-ledger path is itself a load-bearing, must-be-tested component, not an assumed fallback._ _(Superseded: GUAC is deferred; the AGE graph is rebuilt from the relational tables, Story 6.1.)_ |
| R2  | Re-eval throughput is bounded by the CPU of the control plane; runs overlap next update → backpressure/staleness | Measure the re-match at the scale anchor (`perf:reeval`); size the CPU to the fleet; surface backpressure honestly, never hide |
| R3  | Agent drops events during control-plane restart (expected under single-instance NFR10) → running-inventory silently desyncs (violates NFR8) | Decide buffer-replay vs. stateless re-derive. If stateless: **jittered reconnect + bounded reconciliation rate** so ≤10 clusters don't storm the just-recovered control plane |
| R4  | Agent transport works connected but breaks under air-gapped mTLS/egress/proxy reality — on exactly the regulated buyers who matter | Design transport against locked-down networks from the start                                                         |
| R5  | Evidence-ledger durability is a _stronger_ requirement than the rest of the DB (NFR10/NFR11), with no cloud backup fallback air-gapped | Separate immutable hash-chained ledger from mutable operational state; air-gap-safe backup story                     |
| R7  | Running digests unmatched to any connected source → invisible _under_-count of "what's running" (worse than over-counting) | Surface as a first-class coverage row ("N running digests not matched to any connected source")                      |
| R8  | Corrupt/partial feed bundle (air-gap, FR10) drives a false-green re-eval → a signed CRA pack seals the false-green       | Atomically validate + sign bundles before they can drive re-eval; partial/failed import **fails closed as stale**, never applies silently |
| R9  | Shared storage contention: a ledger-append failure under disk pressure also freezes operational scan jobs (SPOF, distinct from R5 loss) | Report ledger/history size and database volume headroom on the health endpoint and in metrics, with a warning threshold (Postgres has no tablespace quotas; amended 2026-11-05) |
| R10 | Evidence immutability (NFR11) + signing (FR25) **amplify** upstream data errors (enrichment drift, bad feed) into sealed, uncorrectable records | Versioned, superseding corrections; record enrichment/feed **source versions** on findings and pack covers so a later correction is explainable, not locked |
| R11 | Rust backend runs Grype as a subprocess per SBOM (spawn + DB open each time) → re-eval throughput may miss NFR5's 1-hour bound at the scale anchor | Bounded parallel worker pool; measure per-SBOM cost in the R1/R2 load test. Fallback only if the CLI fails the bar: a long-lived Go matcher sidecar (the one Go component allowed back in). _(Evaluated 2026-12-22, Story 4.15: the load was the hash of the whole DB, not the open; a Grype build without it needs no sidecar.)_ |

## Starter Template Evaluation

### Primary Technology Domain

**Multi-component self-hosted system** — there is no single monolithic starter. Four deliverables in **one monorepo** (Daniel's call), all versioned/released together to support SLSA-attested unified releases (NFR7):

1. Web SPA (Svelte) · 2. Rust control plane · 3. Rust cluster agent · 4. Helm chart

Guiding principle (from project memory): **API-first** — the UI, future MCP server, and Prometheus metrics are all consumers of one API spine. The SPA is just the first client.

### Starter Options Considered

- **Frontend — SvelteKit (static/SPA) vs. plain Svelte + Vite.** Chose **SvelteKit with `adapter-static` + SSR disabled**: it's shadcn-svelte's first-class path, uses Vite under the hood, and produces a pure client-rendered SPA (static assets, no Node runtime to operate self-hosted/air-gapped) while giving us file-based routing for the seven sidebar surfaces (Home, Software, Findings, Exposure, Reports, Settings, Help). Plain Svelte+Vite is the fallback if we want to avoid SvelteKit entirely.
- **Graph library — Svelte Flow (`@xyflow/svelte`, stable v1.6.0)** for the Exposure map (hairline four-tier graph with circular nodes; Blast radius and Graph explorer merged into Exposure, which keeps moving the map to any node). Stable 1.x release on the same shared core (`@xyflow/system`) as React Flow; further de-risked by the mandatory Graph/Table equivalent (accessibility requirement) so it is never a single point of failure.
- **Backend — Rust, no framework starter.** _Changed from Go on 2026-11-01 (Daniel: more confident with Rust for AI-driven development; the compiler catches more agent mistakes)._ `axum` on `tokio` — a thin router, not a heavyweight framework — producing a lean static (musl) binary for air-gapped Helm delivery. API-first via an OpenAPI contract with generated server types + typed TS client for the SPA. Consequence: the Go OSS substrate is no longer callable in-process — see **Substrate Integration**.
- **Cluster agent — `kube-rs` (`kube` + `kube-runtime` watchers/reflectors), no CRDs.** NFR9 makes the agent a read-only watch/list reporter, not a CRD-owning operator, so no operator framework is needed.
- **Monorepo tooling — Cargo workspace + a task runner.** Root `Cargo.toml` workspace spanning `control-plane`, `agent`, and a shared `agent-proto` crate (agent↔CP protocol types), the SPA under `web/`, charts under `charts/`, driven by **mise** — `mise.toml` pins every tool, and tasks are mise file tasks in `mise-tasks/` (`mise run check`, `mise run e2e`, `mise run gen:api`). Rejected Nx/Turborepo — JS-centric, poor Rust fit. _Taskfile replaced by mise on 2026-11-05 (Daniel)._
- **Images, chart build and the dev loop (2026-11-05, Daniel).** Multi-stage Dockerfiles for `control-plane` and `agent` (base images pinned by digest). `mise run ci:build` builds the official images with `okteto build` and packages the chart on each push; on `main`, `mise run ci:publish` copies the images by digest to GHCR with a pinned `crane`. The **Okteto Platform** in the dev cluster is the development loop (amended 2026-11-12): `okteto.yaml` defines `build` (both images, Okteto BuildKit, Okteto Registry), `deploy` (Helm, images by digest from `OKTETO_BUILD_<NAME>_IMAGE`) and `dev` (the control-plane dev container). `mise run dev` runs `okteto up` with an explicit Okteto context; the dev container syncs the source, rebuilds with `cargo watch` on a persistent cargo cache and forwards the UI and API to `localhost:8080` (PROC3). Okteto is installed and operated outside this repository. No local container runtime or cluster is used. DevSpace is to be reconsidered after Epic 1 (`docs/agent-readiness.md`, Tooling exploration log). Customers still install the published chart with one `helm install`. `ponytail:` Rust rebuilds are slow; images use a debug build and a cached dependency layer (`cargo-chef`), and the dev container keeps a persistent cargo cache. Upgrade path: a remote build cache.

### Selected Stack & Scaffold

**Versions (current as of 2026-06 — pin at init, not hardcoded forever):** Rust stable (2024 edition) · Svelte 5 / SvelteKit 2 / Vite / Tailwind v4 · shadcn-svelte (latest, runes-native) · `@xyflow/svelte` v1.6.x · `kube-rs` · `tonic` · `sqlx` · Helm 4 · pinned Syft/Grype/Grant/cosign CLIs.

**Initialization commands (these become the first implementation story):**

```bash
# --- repo root: Cargo workspace ---
# root Cargo.toml: [workspace] members = ["control-plane", "agent", "agent-proto"], resolver = "3"

# --- web SPA: SvelteKit (static SPA) + Tailwind + shadcn-svelte ---
npx sv create web --template minimal --types ts --add tailwindcss
cd web
npx shadcn-svelte@latest init          # new-york style, wires Tailwind v4 + components.json
npm i @xyflow/svelte                    # Svelte Flow (stable) for the Exposure map (Graph view; the Table view is the equivalent)
# set adapter-static + `export const ssr = false` in the root +layout for SPA mode
cd ..

# --- Rust control plane ---
cargo new control-plane --bin --name armoury
(cd control-plane && cargo add axum tokio -F tokio/full && cargo add sqlx@0.9 -F postgres,runtime-tokio,tls-rustls,uuid,migrate)
# riverqueue =0.5.0 (requires sqlx 0.9 + jiff) is added in Story 1.2 with its enqueue/run test

# --- Rust cluster agent (kube-rs, read-only watcher) ---
cargo new agent --bin --name armoury-agent
(cd agent && cargo add kube -F runtime,rustls-tls && cargo add k8s-openapi -F latest && cargo add tokio -F full)

# --- shared agent protocol (tonic/prost codegen from proto/agent/v1 in build.rs) ---
cargo new agent-proto --lib

# --- Helm chart ---
helm create charts/armoury           # then strip to control-plane + agent subcharts

# --- toolchain, tasks, images and dev loop (amended 2026-11-05) ---
# mise.toml pins rust, node, helm, kubectl, okteto, crane, codeql, gitleaks, renovate and the other tools; tasks live in mise-tasks/
# control-plane/Dockerfile (armoury + SPA build), agent/Dockerfile (armoury-agent only)
# okteto.yaml: build (control-plane, agent), deploy (Helm), dev (control-plane dev container, forward UI + API)
# .github/workflows/ci.yml (mise run ci:<tier>), build.yml (mise run ci:build; ci:publish → ghcr.io by digest on main)
# web: npm i openapi-fetch @tanstack/svelte-query && npm i -D openapi-typescript @playwright/test
# mise run gen:api: openapi-generator (pinned container image in the dev cluster, no local Java, no local container) + openapi-typescript
```

**Architectural decisions provided by this scaffold:**

- **Language & Runtime:** Rust stable (static binaries); Syft/Grype/Grant/cosign run as pinned CLI subprocesses shipped in the control-plane image; Svelte 5 + TypeScript SPA.
- **Styling:** Tailwind v4 + shadcn-svelte (owned components, copied in); design tokens map onto shadcn CSS variables per DESIGN.md "shadcn mapping" (ux-Armoury-2026-11-06): two themes over the same semantic roles — Light (default, unsuffixed tokens) and Dark (`-dark` tokens) — plus `--paper`, `--dq`, `--dq-muted` and `--dq-wash`; `print-*` tokens feed the Typst templates only. Fonts: IBM Plex Sans and IBM Plex Mono, self-hosted (SIL OFL 1.1).
- **Build tooling:** Vite (via SvelteKit) for the SPA; Cargo for binaries; mise tasks (`mise-tasks/`) orchestrate the monorepo; Okteto builds and deploys for development; mise tasks build the official images and chart, and GitHub Actions only calls them.
- **Code organization:** `web/` · `control-plane/` · `agent/` · `charts/` · shared crates via the Cargo workspace; OpenAPI spec as the API source of truth.
- **Testing/Dev:** Vitest + Playwright (SPA); `cargo nextest` + `#[sqlx::test]` (per-test Postgres DB) for the control plane; `#[sqlx::test]` runs against `apache/age:release_PG18_1.8.0` (pinned by digest) as a Pod in the Okteto namespace, reached by `mise run check` through port-forward from the workstation and from ARC runners; agent unit-tested against a mocked `kube` client and integration-tested in a temporary Okteto namespace in CI; Playwright e2e (`mise run e2e`) runs against the Okteto deployment. Development loop: `mise run dev` runs and redeploys continuously while code is written (PROC3).

**Note:** Repo + scaffold initialization (above) should be the first implementation story.

**Downstream doc fix (done 2026-11-01):** DESIGN.md / EXPERIENCE.md now name Svelte (SvelteKit + shadcn-svelte); visual identity and tokens unaffected. **Superseded 2026-11-06:** the UX spines are now `ux-Armoury-2026-11-06` (Greenhouse: light default + one dark theme, IBM Plex, labelled sidebar, three-column master-detail); still SvelteKit + shadcn-svelte + Tailwind.

## Core Architectural Decisions

### Decision Priority Analysis

**Critical (block implementation):**

- **Governing principle — all scanning on the server (NFR12, 2026-11-05, Daniel).** Syft, Grype, Grant, license policy, the CI policy and every other check run only in the control plane with the single fleet tool versions and configuration. A CI runner, a cluster agent or any other client only identifies an artifact or supplies its bytes. The server never uses an SBOM, finding, license result or verdict that a client computed. This principle overrides any conflicting statement in this document.
- **Datastore:** **PostgreSQL 18** + **Apache AGE 1.8** (image `apache/age:release_PG18_1.8.0`, pinned by digest — the bundled chart database and the test database) — relational + openCypher graph in one engine. Blast-radius (CVE→package→artifact→workload+time) runs as AGE Cypher traversals.
- **Blob/ledger storage:** **SeaweedFS** (bundled, S3-compatible; external S3 optional) for SBOM blobs and temporal-ledger compaction.
- **Job/queue + re-eval engine:** **River** via its Rust client **`riverqueue`** ([docs](https://riverqueue.com/docs?lang=rust); Postgres-backed, transactional enqueue — a job is inserted in the same transaction as the data it concerns; built on `sqlx` + `tokio`, matching our stack; optional self-hosted River UI). The Rust client is young (first release 2026-10) but shares River's mature database schema and job protocol with the Go original. Pinned `=0.5.0` (2026-11-02): it requires `sqlx` 0.9 and `jiff`, and ships its own migrator (`riverqueue-migrate`); River migrations run before the `sqlx` migrations. Story 1.2 proves that a job enqueued in a transaction is run by a worker; if that fails, switch to the fallback there, before any story depends on the queue. Fallback if it bites: `graphile_worker`; re-evaluation enqueues one scan job for each stored SBOM, behind first scans (NFR5; amended 2026-12-22).
- **Evidence ledger and history:** append-only, **hash-chained** rows in Postgres (NFR11); corrections are superseding entries (FR14). Evidence-bearing tables keep every past version in **history tables** (see Data Architecture → Evidence history), so any past state is one indexed query (FR23).
- **Agent transport:** **agent-initiated outbound, HTTPS/gRPC + mTLS** (gRPC streaming, HTTPS long-poll fallback where proxies block it) — no inbound to prod clusters (R4). _(Amended 2026-11-05.)_ The agent uses its own control-plane port, separate from the UI/API port; that one port serves gRPC and the long-poll fallback. The control plane ends mTLS itself (`rustls`), so it sees the client certificate; nothing in between ends TLS. The chart exposes the port as a `LoadBalancer` or `NodePort` Service, or through an ingress with TLS passthrough. An ingress that ends TLS is not supported for the agent port, and the chart documentation says so.
- **Agent recovery:** **stateless re-derive** — relist from K8s API on reconnect, control plane reconciles; jitter + bounded rate on reconnect (R3).
- **Auth:** OIDC code flow + declarative config + bootstrap admin (NFR6); **httpOnly secure cookie session** for the SPA (avoids tokens-in-JS / XSS). _(Amended 2026-11-05.)_ Sessions live in a PostgreSQL `sessions` table: the cookie holds a random session ID and the table stores only its hash. Sessions survive a restart; sign-out deletes the row. Idle timeout and maximum lifetime are Helm values (PROC2; defaults 8 h idle, 24 h maximum). User preferences (theme `light` | `dark`, default `light` when none is stored; single-key keyboard shortcuts on or off, default on — WCAG 2.1.4) live in `user_preferences`, keyed by a stable user ID (OIDC issuer + `sub`; a fixed ID for the bootstrap admin), via `GET`/`PUT /api/v1/me/preferences`; every role can change its own preferences. Sessions and preferences are operational data, marked "not evidence" for the history coverage test.
- **API spine:** OpenAPI-first; server types generated from `api/openapi.yaml` (`openapi-generator` `rust-axum` target) + **`openapi-typescript` + `openapi-fetch`** (typed TS client, used with svelte-query). `openapi-generator` runs from its pinned container image, so no local Java is needed; `mise run gen:api` regenerates, and `mise run check` fails if generated code differs from committed code. Fallback if the Rust generator fights us: code-first `utoipa`, with CI failing on any diff between the emitted and committed spec — the committed spec stays the contract either way.

**Important (shape architecture):**

- **RBAC:** admin / analyst / read-only auditor enforced in API middleware; read-only auditor mutations _absent_, not disabled (per EXPERIENCE spec).
- **Secrets at rest:** registry/feed credentials envelope-encrypted; key material from a k8s Secret / Helm value. _(Amended 2026-11-05.)_ AES-256-GCM with `aws-lc-rs` (already used by `rustls`). Each credential has its own random data key; the master key encrypts the data keys. Each record stores a key ID for rotation: add a new master key, re-encrypt the data keys with a job, then remove the old key. The record ID is AAD (associated data), so an encrypted value cannot move to another record. With no master key in the chart, the chart generates one at the first install and keeps it in a Secret (same pattern as the signing key; corrected 2026-12-21, sprint-change-proposal-2026-12-21-epic-4-trace.md).
- **Signing (FR25/NFR7) — amended 2026-11-05.** Runtime signing (packs, ledger checkpoints) uses `cosign` with setting `signing.mode` (PROC2); operator-built feed bundles (Story 4.5) are always signed with the operator key:
  - `key` (**default**): the operator key from a Secret. If none is supplied, the chart generates a P-256 key at the first install and keeps it in a named Secret in its own namespace (`lookup`, `helm.sh/resource-policy: keep`: the master-key pattern; amended 2026-12-13, Story 4.11: the control plane gets no Kubernetes right on Secrets and needs no egress to the API server, which the air-gapped NetworkPolicy blocks). The control plane reads the mounted Secret at start; Settings shows the public key. Each public key in use is appended to the ledger, so old signatures stay verifiable after rotation.
  - `keyless` (opt-in): a projected service-account token (audience `sigstore`) to public Fulcio — which accepts only EKS, GKE and AKS issuers — or to a configured private Fulcio, with Rekor. If the issuer is not accepted, startup fails with a clear message.
  - Air-gapped mode always uses `key`. The mode and signer identity are recorded on each signature. Verification never requires internet.
  - Reason: public Fulcio does not trust self-managed clusters, and keyless signatures publish the cluster issuer URL to the public Rekor log.
  - `ponytail:` a key in a Kubernetes Secret is only as safe as the cluster. Upgrade path: a cosign KMS key reference (cloud KMS or Vault).
  - Build-time keyless signing of Armoury's own releases in CI (NFR7) is unchanged.
  - Armoury-published feed bundles (Story 10.2; used only by air-gapped instances; each published bundle is complete — it carries the full CVE List v5 snapshot, not a delta — so it imports into any instance; its SLSA provenance is signed with the same KMS bundle key via `cosign attest --key`, so the import verifies signature and provenance offline with one shipped public key and no Sigstore trust root) are the exception: they are signed with a long-lived **bundle signing key** held in a cloud KMS that cosign supports (the private key never leaves the KMS; the workflow authenticates with GitHub OIDC, so no long-lived secret is stored). The chart ships the public key in the Story 4.6 trusted-key list, so users configure nothing. Rotation: the chart ships the old and new public keys together for 12 months. Reason: offline import verifies against public keys, and keyless verification would need a Sigstore trust root in every air-gapped instance.
- **Frontend server-state:** **`@tanstack/svelte-query`** for server-state caching (the Home summary and Needs-attention count from the posture API, Exposure answers from the blast-radius API, the Findings, Software and Reports lists); Svelte 5 runes for local state.
- **Delivery:** Helm **umbrella chart + subcharts** (control-plane, agent), bundling Postgres-AGE + SeaweedFS by default, **external DB/S3 opt-in**; `adapter-static` SPA served by the control plane.
- **Air-gap:** instance-mode flag reshaping feed ingress, enrichment ingress, and signing paths (architectural axis, not a feature).
- **CI client (FR31, decided 2026-11-05):** the `armoury` binary is also published as a standalone CLI for Linux and macOS (x86-64, arm64) as GitHub Release files, each with a checksum, a cosign signature and SLSA provenance. It contains no scanners (NFR12). The GitHub Action lives in `action/` in this repository and uses the same version tags; it downloads the CLI and verifies the checksum and signature before it runs `armoury scan`. A separate Marketplace repository can come later.
- **CI/CD:** GitHub Actions only installs mise (`jdx/mise-action`, pinned by commit) and runs `mise run ci:<tier>` (amended 2026-11-12). Every check, scan (CodeQL, gitleaks), build and dependency update (Renovate) is a mise task, so `mise run ci` runs the same pipeline on the workstation. Fork pull requests run only `ci:fast` on GitHub-hosted runners; the full gate, e2e and image builds run on ARC self-hosted runners in a separate runner cluster that reaches the dev cluster through Okteto. `build.yml` runs `ci:build`, and `ci:publish` on `main`; `release.yml` reuses those digests and adds release tags, **SLSA provenance + keyless cosign signatures** and SBOM attestations for images, charts and the CLI (NFR7). A scheduled `bundles.yml` builds, signs and attests the Armoury-published feed bundles (Story 10.2).
- **Observability:** Prometheus `/metrics`, pull-only (FR20); no in-product notifications. _(Amended 2026-11-05.)_ Armoury does not define "new": the counter `armoury_findings_created_total{severity, kev}` increases when a finding appears or becomes KEV-listed, and the gauge `armoury_findings_open{severity, kev, triage_status}` gives open counts. Alerts compute "new" in Prometheus (for example `increase(...[1h]) > 0`). Labels stay bounded; never per artifact or per CVE. These metrics count findings (one per place); the UI counts finding groups (its label is "findings"), so a metric total can be higher than the number on screen.
- **Vendor VEX matching (FR15, amended 2026-11-05):** exact identifiers only, in this order: image digest; purl with version; purl without version. No fuzzy name or CPE matching. A statement with no fleet match is stored and shown as "no fleet match". Each applied match records the rule that matched. **Vendor claims are display-only (decided 2026-11-07):** a matched claim is shown in the review panel with its source (vendor, document, date); it never sets a place's status, the counts, a status-filter match, Needs attention or a CI policy result (FR31) — only a person's decision does — and emitted VEX states only people's decisions.
- **Stored exports (FR19, decided 2026-11-07, Correct Course D3).** Export (a CSV of the current view; JSON as an option, PROC2) from Exposure, Findings and Software, and "Audit report for this answer" (the Story 6.5 PDF answer report), are stored as evidence. The file goes to the object store through `blob`, content-addressed. An `exports` row records who, when, the view (`exposure` | `issues` | `software`), the query or filters, the format, the row count, the caveats and the file digest; the same transaction appends a ledger entry with that digest. Stored exports are insert-only (no update or delete endpoint, no UPDATE or DELETE grant) and follow the evidence-pack retention (ARCH30: default and minimum 24 months, archive path, never deleted by hand). `GET /api/v1/exports` lists them newest first for Reports → Exports. Auditors can export (a read action); their exports are stored and attributed like anyone else's. Owner: a new `exports` capability (recommended — O1). Not decided: whether stored export files are also cosign-signed (O2).
- **Artifact signature verification (FR32, added 2026-11-07, Correct Course D10).** Runs only in the control plane (NFR12). After discovery, and again when the trust policy changes, `inventory` runs the pinned cosign CLI through `tools` (`cosign verify` with a configured public key, or with a keyless identity — certificate OIDC issuer and subject) against signatures read from the same connected registry with that connection's read-only credentials (a per-call Docker config, never argv; see Credentials). Trust is admin-configured (Settings → Policy and Helm values; PROC2 default: none, so nothing is verified and the UI says so) and each trust-policy version is appended to the ledger. Each result (state, signer, trust-policy version, cosign version, check time) is appended to the ledger and returned by `GET /api/v1/artifacts/{id}`. Air-gapped: key-based verification makes no network call; keyless verification uses an offline Sigstore trusted root and the signature's own bundle, with no call to public Fulcio, Rekor or the Sigstore TUF repository. Registry reads are admin-configured endpoints owned by `inventory`. Open before Story 4.10 (an amendment approved by the user): the result states and their names, per-registry or fleet-wide trust, the signature formats read (cosign signatures, OCI referrers and attestations), how the trusted root is delivered and refreshed (offline bundle, admin-supplied file, or an online refresh in connected mode as a built-in public endpoint owned by `signing`), and whether artifacts from package feeds are in scope (O6–O10). **Decided 2026-12-20 (Story 4.10 amendment, approved under Daniel's standing approval for the unattended loop; O6–O10):**
  - **Trust (O6):** one fleet-wide signature policy; per-connection trust is not in v1. A signer is an ECDSA P-256 public key (the keys cosign makes; shown by its `sha256:` fingerprint) or a keyless identity: an OIDC issuer and a certificate subject, both exact strings (no regular expressions). The policy comes from Helm (`control-plane.signatures.trustedSigners`) or from Settings → Policy: when the Helm list is not empty it is the policy, and the panel is read-only for everyone and names the value; otherwise admins edit it in the panel (`PUT /api/v1/signature-policy`, admin; `GET` for every role). Default: none. Each change, from the panel or a changed Helm list at start, is a new version in `inventory.signature_policies` (append-only, the full signer list per version) with a `signature.policy.changed` ledger entry, and queues a check of every artifact in scope in the same transaction; SBOMs and scans are not touched.
  - **Result states (O7):** `verified` (a trusted signer's signature verifies; "Yes"), `not_signed` (no signature; "No signature found"), `untrusted` (signed, but by no trusted signer, or the signature does not match the digest; "Signed, but not by a trusted signer"), `failed` (the check could not run, with the reason; "Could not check the signature"), `not_checked` (a type out of scope; "Not checked for this type of software"), `no_policy` (no trusted signer; "Not checked: no trusted signers are set") and `pending` (no result for the current policy version yet; "Not checked yet"). Only `verified` reads "Yes"; no state is a finding, a severity colour or a Needs-attention count. Each check writes one current row per artifact (`inventory.signature_checks`, with history) and an `artifact.signature_checked` ledger entry: state, signer, policy version, cosign version, check time and reason.
  - **Formats (O9):** what the pinned `cosign verify` reads for the artifact's digest (never a tag): the cosign signature in the `sha256-<hex>.sig` tag and a Sigstore bundle attached as an OCI referrer. Attestations (`cosign verify-attestation`) are not read in v1. Key signers are checked without the transparency log (`--insecure-ignore-tlog`); keyless signers need the certificate chain, its SCT and the Rekor entry in the signature itself, all checked against the trusted root.
  - **Artifact types (O10):** `image` and `oci_artifact` rows of registry connections, except the signature, attestation and Sigstore-bundle manifests themselves. Package-feed versions (`package`) and uploads (`filesystem`) are `not_checked`.
  - **Trusted root (O8):** the public-good Sigstore `trusted_root.json`, pinned in the repository by commit and SHA-256 and built into the binary; Helm `control-plane.signatures.trustedRoot` replaces it (a private Sigstore or a newer root). The same file is used connected and air-gapped; it does not ride the offline bundle and is not refreshed online in v1 (a later `signing` refresh is tracked in deferred work). Every cosign call gets `--trusted-root`, so cosign never reads the Sigstore TUF repository, and its proxy settings point every host except the registry to a CONNECT proxy of the control plane for that call, which refuses `*.sigstore.dev`, the trusted root's own service hosts and every request that is not CONNECT, and tunnels the other hosts (the blob hosts that registries redirect to), so no call can reach public Fulcio, Rekor or TUF (amended 2026-12-21, DW-185: a closed port broke blob reads on GHCR, Docker Hub and ECR).
  - **Credentials:** cosign 3 reads registry credentials only from argv or a Docker config, so each call writes a Docker `config.json` (basic auth or registry token) into its own 0700 run folder, names it with the per-invocation `DOCKER_CONFIG`, and removes it after the call; never argv.
  - **When:** an artifact's first discovery, Check again, and each policy change; a failed check is retried by the job queue (bounded attempts). A digest signed after its check stays `not_signed` until one of those events (deferred work).
- **End-of-life data (FR33, added 2026-11-07, Correct Course D10).** One more enrichment source, owned by `enrichment`: an attributed end-of-life dataset, fetched on the enrichment schedule in connected mode (a built-in public endpoint with an offline-bundle equivalent, off in air-gapped mode), validated, stored as a versioned snapshot (source, version or date, retrieved_at) and appended to the ledger (ARCH21). A new snapshot is re-joined to the packages of stored SBOMs through the package index without re-matching SBOMs, like the KEV/EPSS re-join. Each package gets an end-of-life date and a status (past end of life, supported or unknown; never "supported" by default), with source and retrieval time, served per package by `GET /api/v1/artifacts/{id}`; the source's age is in `provenance.sources`. Air-gapped: the dataset is one more component of the signed offline bundle (Story 4.5 format, Story 4.6 import). **Decided 2026-12-19 (Story 4.9 amendment, approved under Daniel's standing approval for the unattended loop; O11–O15):**
  - **Source and licence:** endoflife.date, API v1, one bulk document `https://endoflife.date/api/v1/products/full` (about 3 MB: 490 products, about 9,600 release cycles on 2026-12-19; `schema_version` 1.x). Data and API are MIT (copyright endoflife.date contributors). No image ships the data: each instance or bundle fetches it, and the chart README names the source and its licence. The snapshot version is the document's `generated_at`.
  - **Coverage:** the products with at least one `purl` identifier (211 of 490 on 2026-12-19), so packages of the purl types the dataset names: npm, pypi, maven, golang, cargo, nuget, gem, composer, deb, rpm, apk and generic. A runtime is covered only as a package with such a purl (for example `pkg:deb/debian/python3.11`, or `pkg:generic/node` from Syft's binary classifier). OS releases are not covered: the dataset names them without a package purl, and the SBOM's distro is not stored; an OS package is judged by its own purl only.
  - **Matching (exact identifiers only):** a package matches a product when its purl's type, namespace and name equal one of the product's purl identifiers (type in lower case, namespace and name percent-decoded; version, qualifiers and subpath ignored on both sides). Its release cycle is the longest cycle name that equals the package version, or that the version continues with `.`, `-`, `+`, `~` or `_`, after an epoch (`N:`) and a leading `v` are removed. Status: `past` when that cycle's `eolFrom` is on or before the read date, or when `isEol` is true without a date; `supported` for any other matched cycle; `unknown` without a purl, product, cycle or snapshot. No name, CPE or fuzzy match.
  - **Join:** at read time, as KEV and EPSS: an artifact's distinct packages from the package index against the current snapshot; nothing is stored per package, so a new snapshot re-joins every stored SBOM at once.
  - **Staleness:** as the other daily feeds: 48 h after its last successful check (chart `control-plane.freshness.staleAfter.endOfLife`); air-gapped, the bundle threshold.
  - **Names and bundle:** feed `end_of_life`, ledger entry `enrichment.end_of_life.activated`, bundle component `end_of_life` (the document's own bytes, compared by `generated_at`), last in the manifest order; `format_version` stays 1 and the component is required.
  - **Where it shows:** Software detail (Packages cell and tab), `GET /api/v1/artifacts/{id}` and its packages, Settings → Sources. Not on the Home freshness strip or in the posture (O15): it changes no Home number.

  End-of-life status creates no finding and does not count toward Needs attention (O13, answered 2026-11-07: in v1, signature and end-of-life results are shown only).
- **OSV findings (FR11, FR12, NFR4, NFR5; added 2026-12-13, sprint-change-proposal-2026-12-13-osv-privacy.md).** An OSV record can make a finding for a vulnerability that Grype does not match. **Decided 2026-12-20 (Story 4.13 amendment, approved under Daniel's standing approval for the unattended loop):**
  - **Source:** a finding records its source in `scan.findings.source`: `grype_db` (the default, every existing row) or `osv`. OSV findings live in the same table, so every reader (issues, Software, posture counts, the trend, the KEV, EPSS, CVE List and OSV joins, the re-evaluation selection) sees them without a second query. A Grype scan replaces only its own `grype_db` rows; `scan.completed.finding_count` and `scan.resolved_findings` stay Grype-only. `GET /api/v1/findings` gives each issue its `sources` (the distinct sources of its places).
  - **When an OSV finding exists:** the instance's own OSV mode (`ARMOURY_OSV_MODE`, never the mode of an imported bundle) is `fleet` or `full`; the artifact is in scope and its Grype scan is `done`; a record in `enrichment.osv_records` that is not withdrawn has an `affected[]` entry whose package is an SBOM package of the artifact (`inventory.sbom_packages`) and a range that holds its version; and no `grype_db` finding of the same artifact and package (same purl, else same name, version and type) has an alias among the record's keys. In `ids` mode an evaluation makes no OSV finding and removes any that exist; `GET /api/v1/feeds` gives the mode (`osv_mode`), and Settings → Sources says in plain words that OSV then adds no findings of its own.
  - **Identity:** one finding per artifact, key ID and package. The key ID is the first CVE ID among the record's keys (sorted), else its first key, so two records that alias each other give one finding; its aliases are the union of the keys of the records that give it; its `package_id` is the package purl (an SBOM package ID is not in the package index).
  - **Ecosystems and ranges:** npm (`pkg:npm`, name with its decoded scope), PyPI (`pkg:pypi`, PEP 503 names), Go (`pkg:golang`, the module path) and crates.io (`pkg:cargo`), and since Story 4.14 Maven, NuGet, RubyGems and Packagist (below). Ranges of type `SEMVER` and `ECOSYSTEM` are evaluated with the OSV event rules (`introduced`, `fixed`, `last_affected`, `limit`; `introduced: "0"` holds every earlier version): SemVer 2.0 precedence for npm, Go (a leading `v` removed) and crates.io, PEP 440 for PyPI `ECOSYSTEM` ranges. A version or a bound that does not parse is not evaluated, never guessed. `GIT` ranges and records with only a `versions` list (not stored since Story 4.4) make no OSV finding and are counted as `not_evaluated` in the ledger. Distribution packages (deb, rpm, apk) are not evaluated and not counted (corrected 2026-12-22, as built and as the chart README says; confirmed by the Story 4.14 decision below).
  - **Maven, NuGet, RubyGems and Packagist (decided 2026-12-22, Story 4.14 amendment, approved under Daniel's standing approval for the unattended loop).** Each has its own purl mapping and version order, used for its `SEMVER` and `ECOSYSTEM` ranges:

    | Ecosystem | purl → OSV name | Version order | Not evaluated (counted) |
    |---|---|---|---|
    | Maven | `pkg:maven/<group>/<artifact>` → `<group>:<artifact>`, exact | Maven 3.9 `ComparableVersion` | a version that does not start with a digit (`latest`, `${revision}`, `Finchley.SR1`): Maven orders every text, so such a version would be a guess |
    | NuGet | `pkg:nuget/<id>`, compared without case | `NuGetVersion`: one to four numbers, then SemVer prerelease labels without case; build metadata ignored | any other text |
    | RubyGems | `pkg:gem/<name>`, exact | `Gem::Version` | a version with a `-`: it is a platform (`1.13.10-java`), which `Gem::Version` reads as a prerelease |
    | Packagist | `pkg:composer/<vendor>/<name>`, compared without case; for the vendor `drupal` also the OSV ecosystem `Packagist:https://packages.drupal.org/8` | Composer's normalised version, then PHP `version_compare` | a branch (`dev-main`, `1.x-dev`), a date version, or `stable` in capitals (`1.0-Stable`, which Composer orders before `1.0-dev`) |

    Another repository suffix (`Maven:<url>`) names a repository that the purl does not give, so those records do not match. When a release changes these rules, the follower runs one new pass on the same snapshot (`scan.osv_runs.rules`), so an upgrade does not wait for the next OSV snapshot.
  - **Distribution packages (decided 2026-12-22, Story 4.14, same approval): out of scope.** Grype matches deb, rpm and apk packages against each distribution's own security data, with its backported fixes. An OSV evaluation would need the release from the purl's `distro` qualifier, source package names and three more version orders, and it would mostly repeat the same advisories. A gap that a user reports there reopens the question.
  - **Severity and rank:** the record's `severity[]`: the base score of its CVSS v4, else v3.x, else v2 vector (critical from 9.0, high from 7.0, medium from 4.0, low from 0.1, negligible at 0.0), else an `Ubuntu` severity word, else the word in the record's `database_specific.severity` (`critical`, `high`, `moderate` or `medium`, `low`, `negligible`, without case; the GitHub advisories without a vector carry it), else `critical` for a malicious-package record (its ID starts with `MAL-`: the installed package itself is the attack), else `unrated` (Not rated yet) (the last two rules decided 2026-12-22, Story 4.14, approved under the standing approval). The word is stored as a `severity[]` entry of the type `database_specific`; a `GHSA-` record stored without any severity entry (before Story 4.14) is taken again at the same `modified`, online or from a bundle, only when the record read has one, so each gets its word once and the not-newer rule of a bundle holds. With several records, the highest, and `severity_source` names that record. The vectors go into `cvss` with the source `osv`. The `fixed` events of the holding ranges give `fix_state` `fixed` and its versions, else `unknown`; the description stays empty, so the issue sentence follows the Q2 precedence (CNA, then OSV). An OSV finding ranks like any finding: the group of its severity, KEV and EPSS on any alias; Epic 5 sets the order within a group.
  - **Evaluation:** (1) a Grype scan evaluates the OSV findings of its artifact in the same transaction, so a later Grype match removes the OSV finding and the issue stays one finding; (2) a follower loop in the control plane (a tokio task with a 30 s tick, like `reeval`) evaluates every in-scope artifact after each OSV snapshot activation (online or by bundle), after a mode change and after a release with other rules (Story 4.14), and records each pass in `scan.osv_runs`. A withdrawn record removes its findings. A GIN expression index on the package keys of `affected[]` (`enrichment.osv_package_keys`) finds the candidate records of an artifact, including a `full` mirror. `ponytail:` each pass reads every in-scope artifact; the upgrade path selects artifacts by the snapshot's changed records.
  - **Evidence:** `scan.osv_evaluated` for each artifact whose OSV findings change (`artifact_id`, the OSV snapshot, mode, `added[]`, `removed[]`; actor `system:scan`) and `scan.osv_fleet_evaluated` for each pass (snapshot, version, mode, `rules`, artifacts, added, removed, `not_evaluated`, `started_at`, `finished_at`); the history of `scan.findings` keeps every old row. The one-hour bound (NFR5) is the time from activation to `finished_at`.

**Deferred (post-v1, with rationale):**

- HA / multi-instance control plane — NFR10 defers it; durable evidence survives CP loss.
- **GUAC-as-a-service** — revisit only if graph needs outgrow AGE; avoided now for install/footprint/flux reasons.
- MCP query server; build provenance and attestation captured at build — explicit roadmap. (CI scan submission moved into v1 as FR31 on 2026-11-05; scanning stays on the server.)

### Data Architecture

PostgreSQL 18 (with AGE 1.8; bundled image `apache/age:release_PG18_1.8.0`, pinned by digest) is the single source of truth — relational tables for inventory/findings/triage, an AGE graph for traversal queries, and an append-only hash-chained ledger for evidence. SeaweedFS holds SBOM blobs and compacted historical snapshots (enabling the Retroactive Exposure Replay north-star). Logical separation by schema; R9 (storage contention) and R1 (Cypher latency at scale anchor) carry forward as validated SLOs.

#### Evidence history (amended 2026-11-05)

- Each evidence-bearing table has a **current table** (live rows only) and a **history table** (every closed version, with `valid_from` and `valid_to`); only the trigger writes history, and each version closes at the exact moment the next version starts, so versions cannot overlap by design (PostgreSQL `WITHOUT OVERLAPS` is not used: on month-partitioned tables it checks only inside one partition). A test changes rows many times across a month boundary and checks with a query that no versions overlap.
- A **database trigger** copies the old version to the history table on each update or delete, so application code cannot skip it.
- History tables are **insert-only**: the application role has no UPDATE or DELETE grant. They are partitioned by month on `valid_to` (the close time), so a closed version always goes into the current month and the retention mechanism below applies to them. The ledger is partitioned by entry time.
- **Version only on content change.** A row that is checked but not changed writes no history version. A re-evaluation writes one run entry ("fleet evaluated against Grype DB vX") instead of re-versioning unaffected findings.
- Each change appends a ledger entry with the digest of the new version; the hash chain and signed checkpoints therefore cover the history. Events that are themselves the fact (for example a triage decision) keep their full content in the ledger entry. Large content (SBOMs, scan output) lives in the object store, content-addressed, never overwritten inside retention.
- A **coverage test** lists every table in every application schema; each must have a history table or an explicit "not evidence" marker.
- Ledger entries and history rows never contain credentials or secrets; a test checks this for every connection type.
- Disk: the health endpoint and metrics report ledger and history size and database volume headroom (bundled database: the size of its PersistentVolumeClaim, read with get access to that one PVC only, minus `pg_database_size`; `ponytail:` this ignores WAL and file-system overhead — upgrade path: a small sidecar in the database pod that reports real free space), with a warning threshold (default 80 % used). For external Postgres there is no default budget: with none set, only size is reported, with "headroom unknown" and no warning.
- Past-time questions (FR23, Story 9.1) read the history tables, and verified archive segments for archived windows. The AGE graph shows current state only; a time-travel graph stays on the roadmap.

#### Retention — signed checkpoints, then archive (ARCH30, decided 2026-11-04)

1. Ledger and history tables are partitioned by month from their first migration: the ledger by entry time, history tables by `valid_to`. "Wholly older than retention" means that every row in the partition is older than the retention limit by that column.
2. At a configurable interval (default daily), a checkpoint entry records the chain head hash, entry count and covered time range, signed in the configured signing mode (Story 4.11, amended 2026-12-08). Signed checkpoints detect a full-chain recompute by a database superuser. Each signed checkpoint is also written outside the database and never overwritten there, so verification also detects a removed tail: the ledger must hold the entry that the newest outside checkpoint names. Verification trusts only public keys that it reads from outside the database. Limits: a change to entries newer than the latest checkpoint is not detected until the next checkpoint, and a person who controls the database, the object store and the signing key is covered only by Rekor anchoring (item 8).
   **Decisions (Story 4.11, 2026-12-13):**
   - *Statement.* The signed bytes are one compact JSON object, `format` `armoury-ledger-checkpoint`, `version` 1: the head entry (`seq`, `id`, `hash`), the entry count, the covered range (`from`, `to`: the first and the head `recorded_at`), `made_at` and the key fingerprint (`sha256:` of the public key's DER). The ledger entry `ledger.checkpoint_signed` holds the statement and its Sigstore bundle as exact strings; verification checks the stored bytes and never serialises them again.
   - *Outside copy.* The object store, beside the content objects: `ledger/checkpoints/<made_at>.json` and `<made_at>.json.sigstore.json` (`made_at` as fixed-width UTC, so the greatest key is the newest). Each is written with `If-None-Match: *`; an existing object is compared, never replaced. The checkpoint is appended to the ledger first, then written outside; a failed outside write is retried from the ledger copy.
   - *Trusted keys.* The public key of the mounted signing Secret, plus the PEM keys of the chart value `control-plane.signing.previousPublicKeys`. The `signing.public_key_added` entries record each key in use for auditors and offline checks; verification never trusts a key because the ledger holds it. Rotation: add the old public key to `previousPublicKeys`, then replace the Secret.
   - *Continuity.* The checkpoint job signs only when the ledger holds the head that the newest outside checkpoint names and the chain from that head to the new head verifies; otherwise it reports the failure and signs nothing, so a removed tail is never sealed over.
   - *Restore.* A database restore looks like a removed tail. The operator records it with `armoury ledger record-restore --reason <text>`, run in the control-plane Pod (`kubectl exec`): it appends `ledger.restore_recorded`, which names the lost outside checkpoint and the restored head, and then signs a new checkpoint. Only a person with access to the Pod (and so to the key) can do this; an application admin or a database superuser cannot.
   - *Build changes (Story 4.11, 2026-12-14).* A sixth reason, `the newest checkpoint kept outside the database does not verify`, is reported at the ledger copy of the same `made_at`; without that copy the endpoint answers an error. A run takes the chain lock before its append and appends nothing when a checkpoint already follows its head. A signature object without its statement object is an unfinished write and is ignored. The head of each checkpoint must be above the head of the checkpoint before it, so an older checkpoint appended again is refused. The job verifies its own signature against the trusted keys before the append.
   - *Review changes (Story 4.11, 2026-12-14).* `uncovered_entries` counts the entries above the head of the latest verified checkpoint, without that checkpoint entry itself. The job is idle when the head entry is a checkpoint that directly follows the head that it names; when a trusted head checkpoint has entries between itself and that head, the job seals again (a head checkpoint that does not verify never starts a new one). So a newest checkpoint that a superuser appends again after other entries does not report them as covered. A cosign run that a signal ends is an error of the verification, never a refused signature.
3. When a whole monthly partition is older than the retention period (default and minimum 24 months) and covered by a signed checkpoint, the maintenance CronJob (login `armoury_owner`; see Data boundary) exports it to the object store as a compressed archive segment (digest referenced by a ledger entry), verifies the segment against the checkpoint, and only then drops the partition. The application role keeps no DELETE grant.
4. Chain verification starts from the oldest hot checkpoint; archive segments verify independently against their checkpoint.
5. Point-in-time queries and packs for archived windows read verified archive segments.
6. Archive segments are kept forever by default; an admin can enable a purge after a further configurable period, recorded as a ledger entry, never silent (PROC2, NFR11).
7. All ledger appends (control plane and maintenance CronJob) go through one append function that serializes them with a PostgreSQL advisory lock, so the hash chain stays in order.
   **Reading the ledger (Story 5.5, 2026-12-25).** `GET /api/v1/evidence/entries` (auditor and above) lists entries by `seq`, newest first, 25 a page by default, with a cursor that holds the last `seq` and a total for the filters: `entry_type`, `subject_kind`, `subject` (exact) and `from`/`to` (inclusive, exclusive). `GET /api/v1/evidence/entries/{id}` adds the recorded content as text. Both name the entry that an entry supersedes and the one that supersedes it. The subject `finding:<id>` also covers the subjects of earlier decisions that apply to that finding through an alias. The software trail (`/artifacts/{id}/audit-trail`) is the same read. Verification has no schedule: each `GET /api/v1/evidence/verification` recomputes, and the web app reuses its answer for 5 minutes.
8. **Optional Rekor anchoring (ARCH37, decided 2026-11-05).** `rekor.anchoring.mode`: `disabled` (default), `external` or `bundled` (`rekor-tiles`, POSIX backend, own volume, log key in a Secret created once; no witness required, an optional witness policy is a value). Chart comments recommend `external`, because only a log outside the administrator's control can show a full rebuild. After each signed checkpoint, `signing` submits only the checkpoint digest, its signature and the public key as a `hashedrekord` entry (through `tools`, cosign CLI) and appends the inclusion proof to the ledger; a failure leaves the anchor pending and never blocks the ledger. The public key links the entries of one installation. Air-gapped mode refuses the public Rekor. **Known limit:** Rekor v2 returns no signed timestamp, so a full rebuild that is anchored again is found only by comparing with an earlier receipt (evidence packs carry the latest one) or by monitoring the log for two checkpoints of one key that cover the same time range. Upgrade path: an RFC 3161 timestamp authority.

### Authentication & Security

OIDC (`openidconnect` crate) declaratively configured; bootstrap admin for first sign-in / IdP outage. Cookie-session SPA auth. RBAC middleware for the three roles. Connection credentials encrypted at rest. All release artifacts cosign-signed and SLSA-attested.

#### Agent enrollment and identity (ARCH10, decided 2026-12-08, Story 3.1)

Daniel chose the options on 2026-12-08 (Story 3.1 plan): a built-in certificate authority (CA), one Secret for the agent's identity, a 30-day certificate by default, and enrollment again for the same cluster.

1. **Trust anchor.** The control plane makes its own CA (ECDSA P-256) one time at first start, under an advisory lock. The CA private key is sealed under the master key (Secrets at rest) and kept in the database, in a table marked "not evidence"; a master-key rotation re-wraps it. A database restore keeps the agents' trust, and the control plane needs no right to write Secrets. `ponytail:` no CA rotation; upgrade path a second CA row with an overlap period.
2. **Server certificate.** The CA issues the certificate of the agent port for one fixed name, in memory, at start and again before it expires. The agent verifies that name and the CA, not the address it connects to, so the control plane does not need to know its outside address.
3. **Token.** `armoury-enroll-v1.<32 random bytes, base64url>.<SHA-256 of the CA public key, base64url>`. It belongs to one cluster, is valid for 1 hour by default (Helm value, at most 24 hours) and works one time: one atomic update consumes it. The database stores only the SHA-256 hash of the random part. A new token for a cluster replaces an unused one. The token is shown one time, in the response that creates it.
4. **First contact.** The agent connects to the configured address and checks the server's chain against the fingerprint in the token before it sends the token. So no trust-on-first-use step exists and the operator runs no PKI.
5. **Identity.** The agent makes its own key (ECDSA P-256) and sends a certificate signing request (CSR) with the token. The control plane takes only the public key from the CSR and issues a client certificate that names the cluster as `urn:armoury:cluster:<uuid>:<generation>` (URI subject alternative name, client authentication only). The default lifetime is 30 days (Helm value, 1 hour to 90 days).
6. **Agent storage.** The agent keeps its key, its certificate and the CA certificate in one Secret in its own namespace, so a Pod restart keeps the identity. _(Amended 2026-12-09, Story 3.2, DW-121.)_ The chart makes that Secret empty (`<release>-agent-credentials`, kept at uninstall); the agent's only write is `get` and `patch` on it. The trust text says "Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own." The read-only rule of NFR9 for workloads is unchanged.
7. **Rotation.** At half the lifetime the agent makes a new key and renews over mTLS, with the Story 2.2 backoff on failure. The old certificate works until it expires. When the certificate expired first, the admin issues a new token for the same cluster.
8. **Revocation and enrollment again.** A revocation sets the revocation time and raises the cluster's generation. A new enrollment of the same cluster also raises the generation and clears the revocation; the cluster keeps its ID and history. After the TLS handshake and on each request, the listener reads the cluster row: not revoked, and the generation of the certificate. So every earlier certificate stops at once, without a revocation list.
9. **Protocol.** Enrol (token, no client certificate) and renew (client certificate) are HTTPS `POST` calls on the agent port with `proto/agent/v1` messages as bodies. They are not gRPC, so they also work behind a proxy that blocks gRPC. The gRPC stream arrives with Story 3.2 on the same port.
10. **Locked-down networks (R4).** The agent opens every connection. A proxy that tunnels (`CONNECT`) carries mTLS; Story 3.4 adds the proxy settings. A proxy that opens TLS (TLS inspection) cannot carry mTLS and must exempt the agent port; the chart documentation says so. A server certificate from the operator's own CA, with a CA bundle in the agent values, follows with Story 3.4 (DW-115); client certificates always come from the built-in CA, because they are Armoury's own identities. _(Amended 2026-12-10, Story 3.4.)_ **Proxy:** `agent.proxy.url` (`http://[user:password@]host:port`, in the agent's Secret): enrol, renew and both report transports tunnel with `CONNECT` and Basic proxy authentication; without it the agent dials directly and ignores the environment's proxy variables. No `https://` proxy and no `NO_PROXY` list. **Operator CA (DW-115):** `control-plane.agentPort.tls.secretName` (a `kubernetes.io/tls` Secret, mounted in the serving Pod only) makes the port present that chain instead of the built-in one; an unreadable or invalid pair refuses the start (`ponytail:` read at start; a renewed Secret needs a restart). `agent.controlPlane.caBundle` (a ConfigMap): the agent verifies the chain against the bundle and the dialled host name instead of point 2's fixed name, and at enrolment still takes the identity only when the returned CA has the token's fingerprint. An agent without the bundle refuses an operator chain at enrolment (`WrongServer`).
11. **Evidence.** `cluster.enrollment_created`, `cluster.enrolled`, `cluster.certificate_renewed` and `cluster.revoked`, each with the cluster, the certificate fingerprint, its end time and the generation. No token, token hash or key is in an entry.
12. **Limits.** A stolen agent key works until the certificate expires (30 days by default) or until an admin revokes the cluster. A person with the master key and the database can issue agent certificates. The token is in the `helm install` command line; its 1-hour life and single use bound that risk.
13. **Report stream (Story 3.2, 2026-12-09).** The agent port offers `h2` and `http/1.1` on one connection. `AgentReports.Report` is a client-streaming gRPC call: a snapshot first on each stream, then deltas, and a heartbeat every 30 s; one receipt answers the stream. The cluster comes from the client certificate, never from a message; each write locks the cluster row and checks the state and generation, so nothing is stored after a revocation and the stream ends then. A message is at most 16 MiB (`ponytail:` one snapshot per message, about 50 000 containers). `agentgw.containers` keeps one open row per cluster, pod UID and container; a row that stops gets `ended_at` and is never deleted; `agentgw.heartbeats` keeps the last heartbeat. A revoked cluster's rows read stale as of its revocation. _(Amended 2026-12-09, Story 3.3.)_ **Reconnect:** each new stream opens with a snapshot of a new pod list (the agent asks its pod watcher to list again; no agent-side buffer), and the snapshot ends, updates and adds rows. Reconnect waits use equal jitter (half the plain backoff, 5 s doubled to at most 5 min, plus a random part of up to the other half); a renewed identity reconnects at once. **Bounds:** at most 2 snapshot reconciliations at a time (`ponytail:` a fixed constant; deltas and heartbeats are not bounded), at most 256 agent-port connections and 8 HTTP/2 streams per connection, a first request within 30 s on every connection, and the newest report stream of a cluster serves (an older one ends with `ABORTED` at its next message). At SIGTERM the port stops accepting, ends each report stream with `UNAVAILABLE`, lets enrol and renew requests finish, and closes within 10 s. **States:** an enrolled cluster is `reporting`, `stale` (last heartbeat older than `control-plane.agentPort.staleAfter`, 5 min) or `disconnected` (older than `disconnectedAfter`, 60 min, or no heartbeat yet), derived at query time from `agentgw.heartbeats` and the database clock, never stored; `last_seen_at` is the last heartbeat, and the rows of a stale or disconnected cluster read stale as of it. _(Amended 2026-12-10, Story 3.4.)_ **Long-poll fallback:** `POST /agent/v1/reports` on the same port and the same client certificate carries one `ReportRequest { session, report }` and answers 200 `ReportResponse { session }` once the report is stored; a snapshot with an empty session opens a session (a random UUID). A session belongs to its cluster; a delta or heartbeat without a live session of its own cluster (unknown, ended, silent above 90 s, or from before a restart) gets 412, and the agent relists. Both transports store through one path, so admission, the row lock, the snapshot bound and the newest-stream rule are shared: a new gRPC stream or session ends the older one (`ABORTED` / 409). Other answers: 400, 401 and 403 (both before the body is read), 408 (the 90 s request deadline), 413 (a body above the limit), 503 at shutdown (also before the body), 500. No resend: a failed request ends the session. **Selection:** `agent.transport` `auto` (default: gRPC first at each reconnect, long-poll at once when gRPC cannot connect or its stream fails within 60 s), `grpc` or `long-poll`; the long-poll client offers ALPN `http/1.1` only. `ponytail:` a working long-poll session stays until it fails; upgrade path: end it after a period so that the next reconnect tries gRPC again. **Recording:** each heartbeat stores its transport in `agentgw.heartbeats.transport` (`grpc`, `long_poll`); the API's `Cluster.transport` shows it with `last_seen_at`, and Settings → Connections shows it under an enrolled cluster's state.
14. **Watch scope (Story 3.2, 2026-12-09).** The agent lists and watches `pods`, `apps/replicasets` and `batch/jobs` only (owner chains: Deployment above a ReplicaSet, CronJob above a Job). Helm value `agent.watch.scope`: `cluster` (default, a ClusterRole) or `namespace` (a Role with the same rules and `ARMOURY_WATCH_NAMESPACE`), for a namespace that cannot create cluster objects such as an Okteto namespace.
15. **Reconciliation storage (Story 3.5, 2026-12-10).** Running rows link to artifacts at query time, never through a stored link table or a job: a running row matches when its `digest` equals the digest of an `image` artifact in scope (`removed_at IS NULL AND connection_id IS NOT NULL`, posture's scope), never by tag or image reference; else it is `unmatched` (a digest) or `unresolved` (none). The rule has one home (`inventory/software/deployment.rs`), which the Software reads and `listClusterContainers` (`RunningContainer.match`) share; migration `0022` adds only digest indexes on both sides. A copy is an open row in a cluster that is not revoked (the open rows of a revoked cluster end at `revoked_at`, and a new enrolment writes that end); stale and disconnected clusters still count. A location is (cluster, namespace, workload kind, workload name) with its first sighting and, while it has copies, the cluster's last heartbeat (before the first one, its newest copy's first sighting), else its latest end; `agentgw.containers` keeps the ended rows, so past locations stay queryable. Runtime data shows only after any agent has reported (a row in `agentgw.heartbeats`). `ponytail:` each list and detail read groups every running row by digest; a stored per-digest summary is the upgrade once a load test with running rows misses the p95 (DW-134). Story 6.1 projects the links into the AGE graph. **Runtime coverage (Story 3.6):** after any agent has reported, `provenance.coverage.runtime` counts the enrolled clusters by connection (`agentgw::Config::connection`, the one state rule; pending and revoked clusters are not counted), the distinct running digests by `running_match` (`running` = `matched` + `unmatched`) and the copies without a digest (`unresolved`). Honest degradation: each `stale` or `disconnected` cluster is a `not_reporting` gap (its copies, since its last heartbeat) and unmatched digests an `unmatched` gap, after `unreachable`, both linked to Settings → Connections, each with a caveat; `unresolved` gives a caveat only. A quiet cluster's copies still count and read "as of" its last heartbeat (`ArtifactDeployment.as_of`, `RunningLocation.as_of`); Home's freshness strip says "N clusters reporting".

### API & Communication Patterns

One OpenAPI-described REST spine; UI, future MCP, and metrics are consumers. Agent↔CP over a separate mTLS gRPC/HTTPS channel (agent-initiated, outbound, streaming deltas with stateless re-derive). Standardized typed error envelope; provenance/coverage metadata accompanies every answer-bearing response (honest-degradation contract, NFR8).

**Long operations — polling, no SSE in v1 (amended 2026-11-05).** Work that can take longer than one request (blast-radius queries, pack generation, CI scans) uses one pattern:

- `POST /api/v1/<operations>` creates the operation and returns it at once with `id`, `status` (`running` / `completed` / `failed`), `progress` (done and total counts), partial results so far, `provenance`, and a cursor for result pages.
- `GET /api/v1/<operations>/{id}` returns the same shape. If the first response is already `completed`, the client sends no second request.
- The SPA polls with svelte-query `refetchInterval`: about 1 s for long operations, about 10 s for the Home summary (posture API, including the Needs-attention count behind the Findings badge) while backlog exists, and only while work is queued or running.
- `ponytail:` partial blast-radius results are held in control-plane memory for about 10 minutes (single instance, NFR10); a restart loses them and the user runs the query again. Upgrade path: store them in PostgreSQL if more than one control plane runs. SSE stays a later option if polling delay is measured as too slow.
- An Exposure query still running after 2 s renders its partial results with a scope line (EXPERIENCE → Long-running operations); the ~1 s poll above serves it.

**Issues and review (amended 2026-11-07, Correct Course D1, D6–D8).** A finding stays one match on one artifact (a "place"). The Findings surface lists **finding groups** (UI label "finding"; "issue" until 2026-12-24, and still in code names and in this document): a read model over findings, keyed by vulnerability ID (the key ID: the CVE ID when the vulnerability has one, else the original ID — GHSA, OSV or distro ID; see Vulnerability IDs and aliases below) and package purl@version, or by licence, finding kind (`license_violation` | `license_warning`) and package purl@version. Per group the list response gives `group` (`licence` | `critical` | `high` | `medium` | `low` | `negligible` | `unrated`; `negligible` is Grype's Negligible and `unrated` is Grype's Unknown or no severity, UI "Not rated yet"; both sort after `low` and, like `licence`, the UI hides them at 0), `kev`, the place count, the issue-wide `triage_status` (the status of the latest `all_places` decision on the group; `untriaged` when there is none), `mixed` with the number of places whose own `artifact` decision differs from the issue-wide status (the UI shows "Mixed · N of M" when it is above 0; M is the place count; when N equals M it shows "Mixed" with no count and the accessible name "All M places have their own status"), and `needs_attention`; the page carries counts per group and per triage status (a group matches a status filter when any place has that status; counts are groups, not places), the Needs-attention count (always fleet-wide: the type filter and search never change it), and the total for the pager. The list also takes `needs_attention=true`, which returns only groups with `needs_attention`, in the same order; the Findings "Needs attention" filter and Home's "Review all N" use it. Ordering is server-side and deterministic (`ranking`, FR13). **Needs attention:** a vulnerability group with any place `untriaged` AND (`kev` OR severity critical); a `license_violation` group with any place `untriaged`; `license_warning` groups never (D8). It is computed only on the server, so the Findings badge, Home and the Findings summary show the same number. **Decisions** carry scope `all_places` (default: this vulnerability or licence in this package version on every artifact, including artifacts found later) or `artifact`; a per-artifact decision overrides `all_places`, and a later `all_places` decision leaves per-artifact decisions in place (Story 5.8). A place's effective status is its own `artifact` decision if present, else the issue-wide status; status filters, Needs attention and VEX (one statement per product) use effective statuses. Only people's decisions set a status: a vendor VEX claim (Story 5.7) is display-only and never sets a status, a count, a filter match or Needs attention (Vendor VEX matching). `justification` is required for `not_affected`, `mitigated` and `accepted` and optional for `fix_planned` (D7). `mixed` is derived, never stored. **Issue sentence (decided 2026-11-07):** the issue detail shows the first sentence of the advisory description in the vulnerability record (the record's description field), unchanged, with its source and retrieval time (FR12). Armoury never rewrites or generates it; when the record has no description, no sentence is shown. Q2, decided 2026-12-07 (Story 2.10 planning; Daniel's standing approval for the unattended loop): in Epic 2 the only source is the Grype DB record (precedence among Grype DB, CNA and OSV is set in Story 4.4 planning). The server cuts the sentence: the description up to and including the first `.`, `!` or `?` that whitespace or the end follows, else the whole description; only the outer whitespace is trimmed. Known ceiling: an abbreviation such as "e.g. " ends the sentence early. The label beside it reads "Vulnerability data · Grype DB · retrieved <date>" (technical term in `text-3`), and the retrieval time is the `activated_at` of the Grype DB that the representative scan used. **Q2 precedence (decided 2026-12-12, Story 4.4 planning; Daniel's standing approval for the unattended loop):** from Story 4.4 the sentence comes from the first source that has a description, in this order: (1) the CNA container of the CVE List v5 record of the issue (the English `descriptions[]` entry; the record of the key ID, else of another CVE alias; `PUBLISHED` records only), because the CNA assigned the CVE and wrote the description; (2) the Grype DB record, as before; (3) the OSV record that joins the issue (its `summary`, else its `details`). The same cut applies. The label names the source that gave the sentence ("CVE record · CVE List", "Vulnerability data · Grype DB", "Open source advisory · OSV") and its retrieval time: the `retrieved_at` of the enrichment snapshot that wrote the record, or the Grype DB `activated_at`. The technical-details block lists every source: the Grype DB CVSS, the CNA CVSS and the OSV severity each keep their own source label, and no value replaces another. An OSV record joins on its ID, its `aliases` and its `upstream` IDs; it never changes a key ID. **Vulnerability IDs and aliases (decided 2026-11-07, readiness blocker 9):** Grype runs with `--by-cve` (Substrate Integration). A finding's vulnerability ID — the key of its finding group — is the CVE ID when the vulnerability has one, else the original ID (GHSA, OSV or distro ID). Each finding stores every alias of its vulnerability. KEV matching, the enrichment joins (EPSS, CNA, OSV), Exposure queries, the unknown-vulnerability check (Format Patterns → Honest-degradation metadata) and ⌘K search match on any alias, so a CVE query and a GHSA query find the same issue. The UI shows the key ID; the other aliases appear in the technical-details block.

**Aliases, key ID and severity (decided 2026-12-06, Story 2.4 planning, N1, N2, N3, N10; Daniel's standing approval for the unattended loop).** Checked against Grype 0.122.1 (`grype/vulnerability_matcher.go` `normalizeByCVE`, and a run on a stored SBOM).

- **N1 — alias source.** A finding's aliases are its key ID and every `relatedVulnerabilities[].id` of its match in Grype's `--by-cve` JSON output; Epic 2 adds no other source. Each scan replaces the findings of its artifact, so a new Grype DB refreshes the aliases at the next scan of that artifact (Story 4.2 re-matches). OSV `aliases` and CVE List data join in Story 4.4 as a separate enrichment source that never changes a key ID. Known limit: under `--by-cve`, Grype keeps only the original ID as related, so the second CVE of an advisory with two CVEs is not an alias before Story 4.4.
- **N2 — storage and lookup.** `scan.findings.aliases text[]` holds every alias, the key ID included, sorted and without duplicates, with a GIN index; an alias lookup is `aliases @> ARRAY[<id>]`. There is no separate alias table: the aliases change with the finding row, and its history keeps the old ones. How the AGE `Cve` vertex holds aliases stays with Story 6.1.
- **N3 — key ID and its changes.** The key ID is the `vulnerability.id` that Grype gives under `--by-cve`: Grype takes the first CVE among the matched record's related IDs, else keeps the original ID. Armoury never chooses a key itself. When a new DB changes the key (for example GHSA to CVE), the next scan closes the old finding row in history and writes a new row whose aliases hold the old key. Decisions (Story 5.3) store the vulnerability ID they were made on with the package purl@version, and attach to every finding group whose findings have that ID among their aliases, so a key change never detaches a decision or its history.
- **N10 — severity and description.** An issue shows the severity and description of the record that Grype reports for the match. Under `--by-cve`, Grype keeps the matched advisory's own record under the CVE key (a GHSA match keyed `CVE-2025-64756` shows the GHSA severity, description and data source). When that severity is Unknown or empty, the first related record in Grype's output with a known severity gives it, and `severity_source` names that record; the same rule applies to the description. A new CVE without a score therefore keeps the advisory's severity; only a match with no rated record is `unrated` (Not rated yet).

**Issue order (ARCH29, decided 2026-12-23, Story 5.1 amendment; approved under Daniel's standing approval for the unattended loop).** The `ranking` module owns this order; every issue list, page and position uses it. It is a total order: the same inputs always give the same order.

- **Groups, in this order:** Licences (`license_violation` and `license_warning`; no severity; hidden at 0), Critical, High, Medium, Low, Negligible, Not rated yet. An issue has the highest severity of its places. An issue whose places all have no severity is in Not rated yet, never in Low.
- **Severity-source precedence, for each place:** (1) the severity of the vulnerability record that Grype reports for the match; (2) when that is Unknown or empty, the first related record in Grype's output with a known severity (N10); (3) for a place that only OSV reports, the OSV severity rule (OSV findings, "Severity and rank"); (4) else none. Between places the highest severity wins, whatever its source. The CNA CVSS, the OSV severity of an issue that Grype reports, KEV and EPSS never change the group.
- **Within a group, in this order:** (1) Actively exploited issues (the current KEV snapshot lists any alias of any place); in the Licences group, which has no exploited issues, violations come before warnings; (2) the raw EPSS value, highest first: the highest value of the current EPSS snapshot over every alias of every place, compared as the exact decimal; (3) issues without an EPSS value come after every issue that has one, a value of 0 included (no score, no EPSS snapshot yet, and every licence issue); (4) the most places first; (5) the stable key: vulnerability ID, package name, package version, package type, each compared byte by byte (collation `C`), so the locale of the database never changes the order. The stable key identifies the issue, so no two issues are equal.
- **When it changes:** the order is computed at read time from the stored findings and the current KEV and EPSS snapshots; no rank is stored. A new snapshot or a re-evaluation therefore changes the order at the next read, without a new match of an SBOM.
- **Explanation:** `GET /api/v1/findings/{id}` returns the issue and its `order`: the group, the position in the group over all the issues of the software in scope (no filter), the size of the group, each input (severity with its record, KEV status, raw EPSS value) with its source and retrieval time, and the rule in words. An input without a value says so, with the snapshot that was read. The UI shows it only in the technical-details block, never as a rating.

**Issues filters and counts (ARCH38, N4 and N9, decided 2026-12-24, Story 5.2; approved under Daniel's standing approval for the unattended loop).** `GET /api/v1/findings` takes these filters; all are optional and all combine with AND, and the order (ARCH29) never changes:

- `kind` (`vulnerability` | `licence`), `status` (one `triage_status`; an issue matches when any place has it), `needs_attention=true`, `group` (one severity group), `artifact_id`, and `q`.
- **`q` (N4):** a literal part of the text, without regard to case, of the package name with its version (`name version` or `name@version`) or of any alias of any place, the key ID included. `%` and `_` are plain characters. At most 200 characters; blank is no filter.
- **Counts (N9):** `page.counts` stays fleet-wide, whatever the filters: Home, the summary line, the Needs attention option and the badge read it. `page.matching` holds the counts beside the filters: `statuses` (over `kind`, `q` and `artifact_id`), `kinds` (over `q` and `artifact_id`) and `groups` (over every filter except `group`). `page.total` counts the list with every filter. Counts are issues, not places.
- The filters run in the same snapshot and over the same ranked relation as the list, so the counts and the rows agree.

**Triage decisions (FR14, N3, D7, ARCH15; build rules decided 2026-12-24, Story 5.3; approved under Daniel's standing approval for the unattended loop).** The `triage` module owns them.

- **Store.** `triage.decisions` is insert-only: one row for each decision, never changed. Its `id` is the UUIDv7 of its ledger entry, and its time and order are those of that entry, so the row and the ledger cannot disagree. The entry `triage.decision_recorded` (subject `finding:<issue ID>`, actor `user:<id>`) holds the full content: the vulnerability ID the decision was made on, the package, scope, status, justification and user name. The row and the entry commit together, or neither does.
- **Attachment.** A decision applies to every issue of the same package type, name and version that has the decision's vulnerability ID among the aliases of any place in scope. The latest one by ledger order gives the issue-wide `triage_status`; without one the status is `untriaged`. The status is computed at read time and never stored on a finding, so a new key ID, a rescan, a resolved finding that comes back and software found later all keep the decision.
- **Superseding.** A new decision names the one that applied to the issue until then (`supersedes`, in the row and in the ledger entry). It replaces it for that issue only: when the earlier decision also covers another issue (one GHSA key that became two CVE keys), it still applies there, because attachment and not `supersedes` decides what applies. Decisions are written one at a time under the ledger's chain lock. When two people decide at once without `supersedes` in the body, both are kept and the later one applies.
- **Someone decided first (amended 2026-12-24, Story 5.4, DW-208).** The body can name the decision that its author saw: `supersedes` is the ID of the issue's current `decision`, or `null` when it had none. When another decision applies by then, the answer is 409 (code `decision_changed`) and nothing is stored; the check runs under the chain lock, so it cannot race. A client that leaves the field out records without the check. The review panel always sends it.
- **API.** `POST /api/v1/findings/{id}/decisions` (role `analyst`) takes `status`, `justification` and an optional `scope`; Story 5.3 accepts only `all_places`. A missing or blank justification that the status needs, a status or scope outside its enum, a justification above 4,000 characters, a `supersedes` that is not a UUID or `null`, or any other field gives 422 (code `invalid_decision`) and stores nothing. No operation changes or deletes a decision. Each issue of `GET /api/v1/findings` carries its current `decision`; `GET /api/v1/findings/{id}` also gives every attached decision, newest first (`decisions`), and `checked_at`: the oldest evaluation time among the issue's places (Story 5.4).
- **Counts.** A reviewed issue stays an open issue: the 30-day trend and the issue count of a piece of software do not change with a decision. `page.counts` and `page.matching` count by the current status.

**VEX export (FR15, ARCH29, N6; decided 2026-12-25, Story 5.6; approved under Daniel's standing approval for the unattended loop).** `triage` owns it (`triage/vex/`).

- **API.** `GET /api/v1/vex` (role `auditor`) takes `format` (`openvex`, the default, or `cyclonedx`) and an optional `artifact_id`; without one the scope is the fleet. It answers with one document: OpenVEX 0.2.0 or CycloneDX 1.6 JSON. A piece of software that is not in scope gives 404. A scope with no reviewed finding gives 409 (code `no_decisions`), because OpenVEX has no document without a statement.
- **What it states.** One statement for each reviewed vulnerability finding in each piece of software (a "place") in scope, with the effective status of that place. Until Story 5.8 that is the latest decision that applies to the finding; then it is the place's own decision, else the All places one. It reads the decisions at the time of the request. It never states a finding that is not reviewed yet, a resolved finding, a licence finding or a vendor's claim.
- **Status mapping.** The locked status, the author and the ID of the decision's audit trail entry are in each statement, so no status is lost where a format has no equal one:

| Status | OpenVEX | CycloneDX `analysis` |
|---|---|---|
| `not_affected` | `not_affected`; `impact_statement` = the reason | `not_affected`; `detail` = the reason |
| `mitigated` | `affected`; `action_statement` = the reason | `exploitable`, response `workaround_available`; `detail` = the reason |
| `accepted` | `affected`; `action_statement` = "The risk is accepted and no fix is planned. Reason: <reason>" | `exploitable`, response `will_not_fix`; `detail` = the reason |
| `fix_planned` | `affected`; `action_statement` = the reason, else the planned fix | `exploitable`, response `update` when a fixed version is known; `detail` = the reason, else the planned fix; `recommendation` = the planned fix |

- **Planned fix.** "Update log4j-core to 2.17.2" ("2.17.2 or 2.18.0" for several), from the finding of that place; without a known fixed version: "A fix is planned. No fixed version of log4j-core is known yet."
- **`mitigated` is not `not_affected`.** The reviewer answered that the vulnerability does impact us, and a scanner hides a `not_affected` match. OpenVEX `inline_mitigations_already_exist` means a protection that nobody can disable, which Armoury does not ask about.
- **No machine justification.** Armoury records the reason as text. The coded justifications of both formats (`vulnerable_code_not_in_execute_path`, `code_not_reachable` and so on) are left out and never guessed; both formats allow this.
- **IDs and aliases (N6).** A statement names the key ID of the finding (the ID that the screen shows) and every other alias: OpenVEX `vulnerability.name` and `vulnerability.aliases`, CycloneDX `id` and `references`. The aliases are those of the finding over all its places, also when the scope is one piece of software. A decision that was made on an earlier key ID is therefore still found by that ID.
- **Products.** The product is the piece of software and the package is its part (OpenVEX `subcomponents`, CycloneDX nested `components` with `affects` on the package). An image or another OCI artifact is `pkg:oci/<name>@sha256:<digest>?repository_url=<host>/<repository>` (percent-encoded; Docker Hub is `docker.io`), a feed version is the purl of its ecosystem; both carry the digest as a hash. One registry behind two connections gives one product, so OpenVEX has its statement one time. A package has its purl without qualifiers and subpath, because the product's digest already fixes the rest. A package without a purl is `pkg:generic/<name>@<version>` in OpenVEX, which needs an identifier, and has only its name and version in CycloneDX.
- **Author and time.** Each statement has the time of the decision (`timestamp`; `analysis.lastUpdated`) and its author (OpenVEX `status_notes`; CycloneDX `properties` `armoury:triage_status`, `armoury:decided_by`, `armoury:decision_id`). The document author is "Armoury", with the version as its tool, because the statements have many authors. Each request makes a new document with a new ID.
- **Not stored, not signed.** The export is a read: the ledger already holds each decision, so the document can be made again. Stored exports (FR19) start with Story 6.5, and the signed `vex.json` of an audit report with Epic 9, which reuses this module.

### Frontend Architecture

SvelteKit static SPA · shadcn-svelte · Tailwind v4 · Svelte Flow (Exposure map) · TanStack Svelte Query (server state) · command palette (shadcn `Command` + `Dialog`). Every graph view has a table equivalent (accessibility + graph-lib de-risk). UI source of truth: `ux-designs/ux-Armoury-2026-11-06/` DESIGN.md (tokens, components) and EXPERIENCE.md (behaviour).

- **Shell:** black labelled sidebar (shadcn `Sidebar`: Home · Software · Findings · Exposure · Reports, then Settings · Help; the ⌘K search field; the user menu) and three-column master-detail on every surface (sidebar · grouped list column · tabbed detail column); Exposure has a full-width header over the list and the map. Below 1280px the sidebar becomes an icon rail; below 1024px list and detail stack with a Back link, at the same URL. One density only.
- **Themes:** Light (default) and Dark, two value maps over the same semantic roles, applied as shadcn CSS variables (plus `--paper` and the `--dq*` roles) by a root class; switching is instant and persisted in `user_preferences`. No other themes. The printed report never follows the theme.
- **Fonts:** IBM Plex Sans (variable, plus Bold Italic for the wordmark) and IBM Plex Mono, self-hosted in the SPA bundle (no network at view time, NFR4); the same files feed Typst.
- **Review:** the review panel lives in the Findings detail column (Review tab); no slide-over drawer. The ⌘K dialog is the only modal. Status changes happen only in the panel.
- **Exposure traversal (D4):** click or `Enter` on any node moves the map to it (ego view) using the `graph` neighbours API; the trail, question, answer, Export, "Audit report for this answer" and the URL (`&from=` the previous step) follow the centre; Back, `Backspace` or the browser Back returns a step; ⌘K starts a new trail.
- **Keyboard:** single-key shortcuts (`J`, `K`, `/`, `x`, `?`, `g` + letter, `Backspace` on the map) work only outside text fields and can be turned off per user; `⌘K` and `⌘↵` always work.
- **Counts are server-derived:** Needs attention, group and status counts, and "Mixed · N of M" come from the API, never from summing a page in the SPA.
- **Accessibility:** WCAG 2.2 AA in both themes; reflow at 400% zoom through the responsive rule above; all strings externalised (British English); UI labels mapped from API enums in one place.

### Infrastructure & Deployment

Single Helm umbrella chart; bundled Postgres-AGE + SeaweedFS by default, external opt-in. Air-gap instance mode. SLSA-attested, cosign-signed releases. Single-instance control plane (NFR10); read-only Rust agents via kube-rs.

#### Offline feed bundles (ARCH20, decided 2026-12-12, Story 4.5)

An offline feed bundle carries the Grype DB and every enrichment source across the air gap. `feeds` owns the format, creation and verification (`feeds/bundle/`); `signing` signs and verifies with cosign; Story 4.6 imports.

1. **Commands.** `armoury bundle scope [--out <file>]` runs in the air-gapped control plane (`kubectl exec`; it reads the database) and writes the scope manifest. `armoury bundle create --key <key> [--scope <file>] [--out <file>]` runs on a connected machine (the `armoury` binary with cosign on the path, or the control-plane image) and needs no database; it refuses to run with `ARMOURY_AIR_GAPPED=true`. `armoury bundle verify --key <public key> <bundle>` checks a bundle offline; the Story 4.6 import runs the same check.
2. **Archive.** One uncompressed POSIX tar file (the components are already compressed), by default `armoury-feed-bundle-<created_at as YYYYMMDDTHHMMSSZ>.tar`. Its entries are regular files only, in this order: `manifest.json`, `manifest.json.sigstore.json`, then each component file under `components/<component>/`. A reader refuses the whole bundle on any entry that the manifest does not list, a missing or repeated entry, a link, an absolute path or `..`. The tar bytes are fixed too, so that no byte of the file is free: each entry's 512-byte header is byte for byte the ustar header that `bundle create` writes for its path and size (mode 0644, the time of `created_at` in every header), the component entries are in the manifest's order, the padding after each entry is zero, and exactly two zero blocks end the file. A reader builds each header again and compares it, and refuses an entry whose path is empty or holds a byte outside visible ASCII (0x21 to 0x7E); it names that entry by its index from 0 only, so no control or bidi character reaches the terminal. Limits: at most 256 entries, a manifest of at most 1 MiB and a signature file of at most 64 KiB.
3. **Manifest** (`manifest.json`). JSON: `format` (`armoury-feed-bundle`), `format_version` (1), `created_at`, `created_by` (the armoury version), `scope` (null, or the `checksum`, `osv_mode` and `cve_list_base` of the scope manifest used) and `components[]`. Each component has `name` (`grype_db`, `kev`, `epss`, `cve_list`, `osv` or `end_of_life`; `end_of_life` added 2026-12-19, Story 4.9), `source` (the URL it was fetched from), `version` (the same version text that the online update records), `published`, `retrieved_at` and `files[]` (`path`, `size`, `checksum` as `sha256:<hex>`). `cve_list` adds `kind` (`baseline` or `delta`) and `base` (the version that the deltas apply to); `osv` adds `mode` (`ids`, `fleet` or `full`; `ids` added 2026-12-13, Story 4.12, with `format_version` 1, because no reader existed before it). **Versioning:** a reader refuses an unknown `format`, `format_version`, component name or field (fail closed, R8). A change that an older reader cannot apply raises `format_version`; a new component (end-of-life data, Story 4.9) ships together with its reader.
4. **Contents.** Each file holds the source's own bytes. `bundle create` validates each one with the parser that the online update uses, so a bundle never carries a document that the import would refuse.
   - `grype_db`: the archive that the Grype DB listing names, checked against the listing's SHA-256; version `<schema>_<built>`.
   - `kev`: the KEV JSON document. `epss`: the EPSS `.csv.gz` document.
   - `cve_list`: with a scope whose `cve_list_base` is current or at most 30 days old, the daily delta files from that base to the newest published one (`kind: delta`; no file when the base is current). Otherwise the midnight baseline (`kind: baseline`). The rule is the online catch-up rule (`cve::next`).
   - `osv`: in `ids` mode, a zip of `<id>.json` records of each scope vulnerability ID that OSV has. In `fleet` mode, a zip of `<id>.json` records (the `all.zip` layout): the records that OSV querybatch returns for the scope's packages, and each scope vulnerability ID that OSV has. In `full` mode, `all.zip` itself. The import records no OSV misses (DW-157): a scope ID without a record in the bundle is asked again online, as a new alias is, and an air-gapped instance never asks.
   - `end_of_life`: the endoflife.date `products/full` JSON document (about 3 MB).
   - Size (measured 2026-12-12): a routine fleet bundle is the Grype DB (about 190 MB) and a few tens of MB more (225.6 MB). A bundle without a scope (CVE baseline and full OSV) is about 4.3 GB (4.27 GB).
5. **Scope manifest** (`armoury-bundle-scope`, `format_version` 1, JSON): `created_at`, `osv_mode` (from `ARMOURY_OSV_MODE`: `ids`, `fleet` or `full`), `cve_list_base` (the instance's current CVE List version, or null), `packages[]` (the OSV query of each in-scope package: a purl without qualifiers and subpath, or ecosystem, name and version — the queries that the online fleet mode sends; in `fleet` mode without the packages that the exclusion list names) and `vulnerability_ids[]` (the distinct aliases of in-scope findings). It holds nothing else: no credentials, connection names, registry hosts or purl qualifiers. In `ids` mode `packages[]` is empty; in `full` mode both lists are empty. The scope manifest never names the exclusion list. `bundle create` refuses a scope with an unknown field, a bad ID or purl, or more entries than its caps. Without a scope, `bundle create` writes a complete bundle (CVE baseline and full OSV).
6. **Signature.** The pinned cosign signs the exact bytes of `manifest.json` with the operator key: `cosign sign-blob --key <key> --use-signing-config=false --tlog-upload=false --bundle manifest.json.sigstore.json` (Sigstore bundle v0.3 with a public-key hint, no transparency log, no network). The key password comes from `COSIGN_PASSWORD` in the environment, never from argv. `--key` takes what cosign takes: a key file from `cosign generate-key-pair`, or a KMS URI (Story 10.2). The manifest binds every component by its SHA-256, so one signature covers the whole bundle. The signature file in the bundle is that Sigstore bundle as compact JSON (no space between tokens, the fields in cosign's order): cosign's own spacing differs from one build of cosign to the next, so `bundle create` writes the compact form. In format version 1 its message digest is the SHA-256 of the manifest (`SHA2_256`), which is what cosign writes for the ECDSA P-256 key of `cosign generate-key-pair`; `bundle create` refuses a key that gives another form.
7. **Verification (offline).** `cosign verify-blob --key <public key> --bundle manifest.json.sigstore.json --insecure-ignore-tlog=true manifest.json` (no TUF, Rekor or Fulcio request), then a strict check of the signature file (cosign accepts some changed bytes in it): exactly the compact form of item 6, with the media type of the Sigstore bundle v0.3, a hint equal to base64(SHA-256(DER of the public key)), a digest equal to the manifest's SHA-256 and canonical base64. Then the manifest rules, the header time against `created_at`, the size and SHA-256 of each file and the exact entry set, with the tar rules of item 2. A changed byte in any entry fails verification. The exception is the second valid form of the ECDSA signature value (`r`, `n - s`), which cosign accepts and which changes no signed byte. The import trusts the public keys of chart value `control-plane.feeds.bundle.trustedPublicKeys` (env `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`, apart from the checkpoint keys) and picks the one whose base64 SHA-256 of the DER equals the signature's hint, so another key reads "not trusted" and a corrupt bundle keeps its own reason. The import verifies in one pass that writes each component file into its run folder while it hashes it (DW-162), so the bytes it activates are the bytes it verified; its errors tell a rejected bundle from a check that could not run (cosign missing, timeout, I/O).
8. **Raw documents (DW-150).** The instance keeps no raw KEV or EPSS document: each activation records the document's checksum, and a bundle carries the source's own bytes, so an auditor matches a bundle component to its source by checksum. The import (Story 4.6) records the manifest digest in the ledger.
9. **Import (Story 4.6).** `POST /api/v1/feed-bundles` (admin, the tar as an `application/octet-stream` body streamed to a run folder, at most 8 GiB, one import at a time) and Settings → Sources. After verification (item 7) each component is compared with the active one: the Grype DB by `built` against the folder on disk, KEV, EPSS and end-of-life data by `published`, the CVE List by its final version (a delta on another base is rejected, naming both versions; the way out is a bundle without `--scope`, DW-160), OSV per record by `modified`. An older component, or none newer, refuses the bundle with "This bundle is not newer than the active feeds"; an equal one is `unchanged`. The Grype DB is staged with `grype db import`, then one transaction activates every newer component with the online activation code (each writes its online ledger entry), a `feeds.bundle_imports` row and `feed.bundle.imported` (subject `feed_bundle:sha256:<manifest digest>`); the Grype folder is renamed into place after the commit. A rejected or failed import writes nothing and marks each feed stale with the reason. Re-evaluation follows the new DB (`Reeval::follow`); enrichment joins at read time. Air-gapped, the posture names the bundle age, stale after 7 days. The Grype folders are an emptyDir: after a Pod restart the same bundle imports again (DW-86).

### Substrate Integration (Rust ↔ Go OSS tools)

Syft, Grype, Grant and cosign are Go with no Rust bindings, so the control plane runs them as **pinned CLI subprocesses** bundled in its image (each tool enters the image, checksum-verified, in the story that first uses it: Syft 2.3, Grype 2.4, cosign 4.5, Grant 7.1), through one `tools` module (timeouts, JSON decoding, stderr capture, version capture). Tool versions are recorded on every finding and evidence entry, which strengthens FR8 provenance.

- **Syft:** `syft <image-ref> -o syft-json` (CycloneDX/SPDX derived for packs). Registry credentials go in via per-invocation env, never argv. **Package archives** (npm tarball, wheel/sdist, `.crate`, Go module zip): the connector downloads the archive, checks its checksum against the feed, unpacks it into a temporary folder (rejecting path traversal and links outside the folder) and runs `syft dir:<path>`; JAR files use `syft file:<path>`. Known limit: an archive without a lock file gives the package itself, not exact dependency versions — shown as a caveat on package artifacts.
- **Registry access:** the `oci-client` crate (0.18.0). Repository discovery modes (PROC2): **catalog** (default for generic registries), **provider API** for ECR, Artifact Registry and Docker Hub (same read-only credentials), and **repository list** (names or a prefix). "Test connection" states when the catalog endpoint is missing.
- **Grype:** `grype sbom:<file> -o json --by-cve` with `GRYPE_DB_AUTO_UPDATE=false` (`--by-cve` keys results on the CVE ID when the vulnerability has one; Issues and review → Vulnerability IDs and aliases); `feeds` owns the DB directory and keeps each activated DB in its own directory (`<feeds-dir>/grype/<db-version>/`, at least current and previous); a downloaded DB is validated against the checksum in the Grype DB listing and its schema version; offline bundles apply via `grype db import` (R8: validate first, fail closed). Armoury never reads the Grype SQLite schema itself. **Full re-check (Story 4.15, ARCH6, decided by Daniel 2026-12-22; replaces the feed delta of 2026-11-05):** each new DB re-matches every stored SBOM. At the scale anchor (3,030 images) `grype db diff` took 24 to 28 min whatever the size of the change, and by package key a 1-day update touched 29 of the 30 base images. Each Grype run hashed the whole 3.8 GB DB two times (anchore/grype issue 3946); without that, 4 cores do 3,030 scans in 52 to 61 min, Grype only. The documented size for about 3,000 images is 8 CPU cores. The 45-minute check of this choice (Story 4.8) needs a node with 8 cores, which the lab does not have (2026-12-23). Projection from smoke runs, not measured: 77 to 97 min for 3,030 images on 4 cores, 39 to 49 min on 8. So NFR5 is not proven at the scale anchor (DW-181), and the delta code stays in the tree without a caller (DW-205). **Grype build:** the image builds Grype from the pinned source of its release with the change of pull request 3947, so `GRYPE_DB_VALIDATE_BY_HASH_ON_START=false` stops the hash in a scan; its version is `0.122.1+pr3947`. `grype db import` and `grype db status` keep the hash, so an activation still fails closed. The patch goes away with the first pinned release that has the fix. **Workers:** scan workers are the CPU limit, at least 2, each Grype run with `GOMAXPROCS=1` and `GOGC=400` (about 10 % less CPU for each run, measured 2026-12-23).
- **Grant:** `grant check` against stored SBOMs, JSON output; the wider Grant surface (images, filesystems) stays reachable (FR26).
- **cosign:** `cosign sign-blob --bundle` in the configured signing mode (`key` by default; see Signing). Verification may use the `sigstore` crate (verification-focused, pre-1.0) or the cosign CLI. `cosign verify` also checks customer artifact signatures against admin-configured trust (FR32, Story 4.10), with registry credentials in a Docker config of that call, never in argv.
- **Typst** (PDF renderer, 0.15.1): a pinned static binary run through `tools`, with no network access, for the Exposure answer report (Story 6.5; shown in the UI as "Audit report for this answer" and stored with the exports) and evidence packs (audit reports, Story 9.3). Templates live in the module that owns the report; the bundled IBM Plex Sans and IBM Plex Mono fonts (the files the SPA self-hosts) are passed to Typst, and templates use DESIGN.md's `print-*` palette, never the app theme.

**Upside:** results are byte-for-byte what users get running the same tools themselves (the "embrace the OSS stack" position), a tool crash can't take down the control plane, and tool upgrades don't need a recompile. **Cost:** per-SBOM process spawn plus Grype DB open — see R11.

### Decision Impact Analysis

**Implementation sequence** (indicative; the epic order in `epics.md` is authoritative): (1) repo + scaffold (step-3 commands) → (2) Postgres-AGE schema + evidence ledger → (3) registry connector + Syft SBOM generation + SeaweedFS → (4) Grype scan + River pipeline → (5) feed ingestion + delta re-eval engine → (6) enrichment + ranking → (7) blast-radius/posture API + SPA → (8) agent (transport + re-derive) → (9) triage/VEX → (10) evidence packs + signing → (11) license (Grant) → (12) Prometheus + air-gap bundle path → (13) optional CI scan submission (FR31; after the scan, enrichment, triage, blast-radius, license and release slices — Epics 2, 4, 5, 6, 7 and 10).

**Cross-component dependencies:** AGE graph schema underpins blast-radius queries and moving the Exposure map (which absorbed the former Graph explorer); the OpenAPI spine gates UI + future MCP; the hash-chained ledger underlies both triage history and signed packs; the air-gap axis touches feeds, enrichment, and signing simultaneously.

## Implementation Patterns & Consistency Rules

**Primary organizing principle: Locality of Behaviour** — everything that changes together lives together. Organize by capability/domain, never by technical layer. Shallow abstractions (max 3 layers), explicit dependencies, rule-of-three before extraction. (Mirrors the project `AGENTS.md`; there is no `CLAUDE.md`.)

### Critical Conflict Points Identified

Nine areas where agents could diverge: DB naming, API naming, JSON casing, error/answer envelopes, Rust layout, Svelte file naming, IDs/timestamps, the locked domain vocabulary (code, API, exports) versus the plain UI labels, and honest-degradation metadata.

### Naming Patterns

**Database (Postgres + AGE):**

- Tables: `snake_case`, **plural** (`artifacts`, `findings`, `triage_decisions`). AGE graph labels: `PascalCase` singular vertices (`Artifact`, `Package`, `Cve`, `Workload`), `UPPER_SNAKE` edges (`DEPENDS_ON`, `AFFECTS`, `RUNS_IN`).
- Columns: `snake_case`; PKs `id`; FKs `<entity>_id`; timestamps `created_at`/`updated_at`; indexes `idx_<table>_<cols>`.

**API:**

- REST, versioned: `/api/v1/<plural-noun>`; path params `{id}`; query params `snake_case`. Resource nesting max one level.
- Headers: `X-Armoury-*` for custom.
- Roles: every operation in `openapi.yaml` declares `x-armoury-role: admin | analyst | auditor` (the minimum role). The RBAC middleware reads it; a spec test fails on an operation without it, and a route test calls each route with each role (403 below the role, no 403 at or above it). A route that a setting can open to a lower role also declares `x-armoury-role-setting` (for example `rbac.auditorCanGeneratePacks` on pack generation). A CI token is not a role: routes that CI may call also declare `x-armoury-ci-token: true`. CI tokens use `Authorization: Bearer <token>` (a session cookie never counts as a CI token); the middleware accepts a CI token only on marked routes and returns 403 on every other route.

**Rust code:** standard Rust naming (`snake_case` items, `PascalCase` types); `rustfmt` + `clippy -D warnings`. **Module-by-capability** under `src/` — each capability module holds its HTTP handlers, domain logic, SQL, and tests _together_ (LoB), never split into `models/`/`services/`/`repositories/`. One crate per binary plus the shared `agent-proto`; **no crate-per-capability split**. **Traits only at the third occurrence or when a real second implementation exists** — never speculative, never single-impl, no `dyn` for a single implementor. No `Manager`/`Factory`/`Provider`/`Handler`/`Adapter` layers. Errors: one `thiserror` enum per capability, propagated with `?`; `anyhow` only in `main`. No `unwrap`/`expect` outside tests and startup wiring; no `unsafe`.

**Svelte/TS:** component files `kebab-case.svelte`, components used `PascalCase`; routes lowercase (SvelteKit `+page.svelte`); stores/composables `use-x.ts` / `camelCase`; types `PascalCase` (generated client is source of truth — never hand-edit).

### Format Patterns

**Long operations:** blast-radius queries, pack generation and CI scans return the long-operation shape (`id`, `status`, `progress`, partial results, `provenance`, cursor) — see API & Communication Patterns.

**JSON wire casing:** `snake_case` on the wire (aligns with Postgres columns, friendly to the future MCP server and `curl`/scripting auditors). The TS client maps via codegen, so the SPA still reads idiomatic types.

**Success responses:** return the resource directly (no `{data:...}` wrapper). **Lists** use `{ "items": [...], "page": {...} }` with cursor pagination (no offset at NFR3 scale). `page` carries `total` (and group counts for grouped lists), so the SPA shows "1–25 of 312 · page 1 of 13" with previous and next only; 25 per page; no jump-to-page, no infinite scroll.

**Error envelope (uniform):**

```json
{ "error": { "code": "snake_case_code", "message": "human readable", "details": {} } }
```

HTTP status carries semantics (400/401/403/404/409/422/500); `code` is the stable machine key.

**Honest-degradation metadata (Armoury-specific, mandatory).** Every answer-bearing response (posture, blast-radius, artifact, packs) carries a `provenance` block — `sources[]` (name, version, retrieved_at), `coverage` (in_scope / scanned / unmatched counts), `freshness` (per-feed age) — and, when partial, a `caveats[]` array. This is the API-side contract behind NFR8 / the honest-provenance UX. No answer ships without it. A blast-radius query for a vulnerability ID that the vulnerability data used for matching (the active Grype DB) has no record for — even when the CVE List or another enrichment feed already lists it — returns the Story 6.2 error (a `code` distinct from "not a valid identifier") with the active feed versions and their age in `details`; the SPA shows it as the unknown-vulnerability state ("Armoury has no data for <ID> yet"), never as a zero. Only a known vulnerability — one with affected-package data in the active Grype DB — gets the coverage-scoped zero. A vulnerability query matches every finding whose key ID or any alias equals the queried ID, and the vulnerability is known only when `grype db search --vuln <ID>` returns affected packages for the queried ID or any alias of it; a record with no affected-package data counts as unknown and gets the unknown-vulnerability state (decided 2026-11-07). **Lookup (decided 2026-11-07):** Armoury asks the loaded DB with `grype db search --vuln <ID>` through `tools`, against the active DB directory; it never reads the Grype SQLite schema. "Check again" on that state re-runs the query against the latest data; it is not a rescan.

**IDs & time:** external IDs **UUIDv7** (time-sortable — suits the append-only ledger and agent-side generation); timestamps **RFC 3339 UTC** strings, always. Durations in seconds (integer).

**Domain vocabulary is locked in code, API and exports, not free text.** The domain terms (`Artifact`, `Fleet`, `Finding`, `Posture`, `Evidence`, `Evidence pack`, `Control plane`, `Cluster agent`) and the triage status set (`not_affected` / `mitigated` / `accepted` / `fix_planned`, plus derived `untriaged`) are **typed enums** in Rust (`serde` `snake_case`), the OpenAPI schema, and TS — never stringly-typed, never synonymized. VEX and machine-readable exports keep these technical terms. **UI copy uses the plain labels** of EXPERIENCE.md's glossary (ux-Armoury-2026-11-06) — Home, Software, Findings, Exposure, Reports, Audit report; Not reviewed yet / Not impacted / Fix planned / Mitigated / Risk accepted; Actively exploited (KEV); Deployed / Not deployed; Packages (SBOM) — with the technical term small beside the label. Labels map from the enums in one place in the externalised strings; enums are never renamed to match a label. `mixed` is a derived display state, never stored.

### Structure Patterns (Locality of Behaviour)

**Primary rule:** everything that changes together lives together. Organize by **capability/domain, not technical layer.**

**Rust (control-plane & agent):**

```
control-plane/
  src/main.rs             # entrypoint — wiring only
  src/
    inventory/            # registry connect, SBOM gen, reconciliation + its storage + tests
    scan/                 # grype orchestration + pipeline + tests
    reeval/               # re-evaluation runs + tests
    enrichment/           # KEV/EPSS/OSV/CNA aggregation + tests
    evidence/             # append-only ledger + hash-chain + tests
    packs/                # CRA pack generation + signing + tests
    blastradius/          # AGE queries + provenance assembly + tests
    ...
```

- **Max 3 layers:** Entrypoint (HTTP handler / `cmd`) → Coordinator (capability orchestrator) → Implementation. A 4th layer is the signal to stop.
- **Explicit dependencies** — DB handle, object-store client, config passed in via constructors; **no globals, no singletons, no magic** (no `static`/`OnceLock`/`lazy_static` state). `main.rs` is the only place wiring happens.
- **No `utils/`/`helpers/`/`common/`.** A shared thing earns a _named_ home by capability (rule of three before extraction).
- Files **100–400 lines**, split at 500+; each file opens with a one-line docstring stating its purpose.

**Svelte SPA:** locality via SvelteKit routes — surface-specific components, loaders, and stores live _with their route_ (`routes/findings/`, `routes/exposure/`); only genuinely shared primitives sit in `lib/components/ui` (shadcn-svelte), and the Armoury brand-layer components every surface uses (shell, list row, severity and exploited markers, status chip, coverage-gap row, freshness strip, inline error, code block, data-quality value and meter) earn the named home `lib/design/`. No global `components/` dumping ground; co-locate `*.test.ts`.

**Tests:** co-located everywhere (Rust in-file `#[cfg(test)] mod tests`, cross-module in `tests/`; Svelte `*.test.ts`); Playwright e2e in `web/e2e/`. Run frequently; never deleted to pass.

### Process Patterns

- **Config:** env / Helm values only (NFR6); twelve-factor; secrets via k8s Secret refs.
- **Composition over inheritance** — register implementations in collections (e.g. connector / pack-definition registries), don't extend base types.
- **SPA state/errors:** TanStack Query owns server-state; skeletons mirror layout; render the typed error envelope's `message`; never a bare spinner. A failed save or start (review, export, generate audit report, Check again, settings) shows an inline error in the panel where it happened, with Try again; nothing advances and entered values stay; no toasts.
- **Logging:** structured `tracing` JSON (`tracing-subscriber`), levels `debug/info/warn/error`; never log credentials or full SBOM payloads.
- **Migrations:** versioned forward-only SQL (`sqlx migrate`); AGE graph schema versioned alongside.

### Enforcement — All agents MUST

- Treat the **OpenAPI spec as the contract**; regenerate clients, never hand-edit generated code.
- Attach **provenance metadata** to every answer-bearing endpoint.
- Use the **locked enums** in code, API and exports, and EXPERIENCE.md's plain labels in UI copy; no invented status or entity synonyms in either.
- Keep evidence writes **append-only** (superseding entries, never mutate/delete).
- Honor the **outbound boundary**: a new outbound call is either an admin-configured endpoint owned by one module, or a built-in public endpoint in `feeds`, `enrichment` or `signing` that has an offline-bundle equivalent and is off in air-gapped mode.
- Follow **Locality of Behaviour**: by-capability layout, max 3 layers, no speculative abstraction, no `utils/`/`helpers/`.

### Anti-patterns

Wrapping every response in `{data}`; offset pagination on fleet tables; free-string triage statuses; answers without coverage/provenance; mutable evidence rows; hand-edited generated client code; secrets in logs; by-layer folders (`models/`/`services/`/`repositories/`); `utils/`/`helpers/`/`common/`; single-implementation interfaces; `Manager`/`Factory`/`Provider` layers; enum values shown as UI labels or UI labels used as enum values; counts summed in the SPA from a page of rows.

## Project Structure & Boundaries

### Complete Project Directory Structure

```
armoury/
├── Cargo.toml                    # workspace: control-plane, agent, agent-proto
├── mise.toml                     # pinned tool versions (Rust, Node, Helm, Okteto, crane, CodeQL, gitleaks, Renovate, …)
├── mise-tasks/                   # mise file tasks: check, ci, dev, dev:migrate, e2e, gen/api, renovate, … (`mise run <task>`)
├── okteto.yaml                   # dev loop: build, Helm deploy and dev container in the dev cluster (PROC3)
├── AGENTS.md                     # LoB rules, layout, PROC3 (no CLAUDE.md)
├── README.md
├── .pi/                          # readiness rules and extensions (readiness-enforce.ts, bmad-flow/)
├── .github/workflows/
│   ├── ci.yml                    # mise run ci:<tier> only (fast on hosted; cluster, codeql, e2e on ARC; ci-gate)
│   ├── build.yml                 # mise run ci:build; ci:publish to ghcr.io by digest on main
│   ├── preview-cleanup.yml       # destroys the pr-<n> Okteto preview of a closed pull request
│   ├── release.yml               # reuse built digests; SLSA provenance, cosign-sign images/charts and the CLI (NFR7)
│   └── bundles.yml               # scheduled (daily): build, KMS-sign and attest Armoury-published feed bundles (Story 10.2)
├── action/                       # GitHub Action for `armoury scan` (FR31), released with the CLI version tags
│
├── api/
│   └── openapi.yaml              # THE REST contract — source of truth (UI + future MCP)
├── proto/
│   └── agent/v1/agent.proto      # agent↔control-plane gRPC contract (FR3/FR4)
├── agent-proto/                  # tonic/prost codegen from proto/ (build.rs), shared by CP + agent
│
├── control-plane/
│   ├── Cargo.toml
│   ├── Dockerfile                # armoury + SPA build; pinned syft/grype/grant/cosign/typst added per story
│   ├── src/main.rs               # wiring ONLY — the one place deps are constructed
│   ├── migrations/               # versioned forward-only SQL + AGE graph schema
│   └── src/                      # module-by-capability; each owns handler+logic+queries+tests
│   │   ├── httpapi/              # generated server stubs (server/generated/) + router mount (entrypoint glue only)
│   │   ├── health/               #                healthz and readyz of the control plane
│   │   ├── instance/             # NFR4           read-only deployment configuration (air-gap mode, OIDC)
│   │   ├── preferences/          #                each user's theme and single-key-shortcut switch
│   │   ├── inventory/            # FR1–FR5, FR29, FR32  registry/feed connect, Syft SBOM, reconcile, coverage, signature checks
│   │   ├── ciscan/               # FR31           CI scan submission, CI tokens, CI policy verdict
│   │   ├── feeds/                # FR7, FR10      feed ingestion + signed offline bundles (R8)
│   │   ├── scan/                 # FR6, FR9       uniform Grype matching of stored SBOMs
│   │   ├── reeval/               # FR7, FR8       feed-change re-evaluation (NFR5)
│   │   ├── enrichment/           # FR11, FR12, FR33  KEV/EPSS/OSV/CNA + end-of-life aggregation + attribution
│   │   ├── ranking/              # FR13           deterministic grouping + order: Licences, Critical…Low, Negligible, unrated; KEV first in a group, then raw EPSS, then a stable tie-break
│   │   ├── triage/               # FR14, FR15     decisions + VEX ingest/emit
│   │   ├── license/              # FR26–FR28      Grant evaluation + policy (parallel to scan)
│   │   ├── posture/              # FR16, FR30     fleet posture (Home summary, Needs attention, finding groups) + data-quality score
│   │   ├── blastradius/          # FR17, FR19     AGE Cypher traversal + provenance assembly
│   │   ├── exports/              # FR19           stored exports: file → blob, record + ledger entry, Reports → Exports list (recommended, O1)
│   │   ├── graph/                # FR17, FR18     neighbour queries for moving the Exposure map (ego view, roll-ups)
│   │   ├── evidence/             # FR23, NFR11    append-only hash-chained ledger
│   │   ├── packs/                # FR21–FR24      CRA pack generation (extensible)
│   │   ├── signing/              # FR25, NFR7     cosign operator key (default) / keyless (opt-in); created in Story 4.5
│   │   ├── metrics/              # FR20           Prometheus exposition
│   │   ├── auth/                 # NFR6           OIDC, bootstrap admin, sessions, RBAC; generated/operations.json (gen:api role table)
│   │   ├── agentgw/              # FR3, FR4       agent gRPC gateway (mTLS, reconcile re-derive)
│   │   ├── tools/                # pinned Syft/Grype/Grant/cosign/Typst CLI runner (callers → earned)
│   │   ├── postgres/             # sqlx pool + migration runner + AGE bootstrap (constructed in main)
│   │   └── blob/                 # S3 client — SeaweedFS default, any S3 (constructed in main)
│
├── agent/
│   ├── Cargo.toml
│   ├── Dockerfile                # armoury-agent only (no scanner tools), distroless, non-root
│   ├── src/main.rs
│   └── src/
│       ├── watch/                # FR3   kube-runtime watchers/reflectors (watch/list only, NFR9)
│       └── report/               # FR4   outbound mTLS tonic gRPC client + stateless re-derive (R3)
│
├── web/
│   ├── README.md                 # frontend guide: banned patterns, guards, tokens
│   ├── package.json
│   ├── svelte.config.js          # adapter-static, SSR off
│   ├── components.json           # shadcn-svelte
│   ├── e2e/                      # Playwright
│   └── src/
│       ├── lib/
│       │   ├── api/              # generated TS client (never hand-edited)
│       │   ├── auth/             # session (GET /me) and sign-in calls
│       │   ├── messages/         # the message catalogue and its copy guard
│       │   ├── envelope.ts       # the API error envelope
│       │   ├── components/ui/    # shadcn-svelte primitives (genuinely shared only)
│       │   ├── command/          # ⌘K palette
│       │   ├── design/           # Armoury brand-layer components shared by every surface (DESIGN.md Components)
│       │   └── theme/            # Light (default) / Dark token maps → shadcn CSS variables (+ --paper, --dq*); self-hosted IBM Plex Sans + Mono
│       └── routes/               # locality: each surface owns its components/loaders/tests
│           ├── +page.svelte      # Home (/) + software/ findings/ exposure/ reports/ settings/[panel]/ help/ (Help content open, EXPERIENCE Open item 24)
│
└── charts/
    └── armoury/                  # umbrella chart
        ├── Chart.yaml            # deps: postgres-age, seaweedfs (bundled; external opt-in)
        ├── values.yaml           # air-gap flag, OIDC, retention, connections
        ├── charts/               # subcharts: control-plane, agent, postgres-age, seaweedfs
        ├── ci/                   # render-test values
        └── templates/            # settings, migration Job, egress policy (agent is install-per-cluster)
```

### Architectural Boundaries

- **API boundary:** `api/openapi.yaml` is the only contract between SPA/MCP and the control plane. Handlers live _in their capability module_; `httpapi` module holds only generated stubs + router assembly. Generated code is never hand-edited.
- **Agent boundary:** `proto/agent/v1` is the only contract between agent and control plane. Agent reaches the control plane _outbound_ (mTLS); never the reverse. The agent crate depends on nothing in the `control-plane` crate.
- **Capability boundary:** modules communicate through plain `pub` functions and types; traits only at rule-of-three; wired in `main.rs`. No cross-capability reach into another's storage — each owns its own queries.
- **Data boundary:** one Postgres (separate schemas by capability, for example inventory, evidence and graph); the ledger and history tables are append-only at the DB layer (no UPDATE/DELETE grants for the application role, NFR11). Two database logins: `armoury_owner` owns every schema and table and is used only by the migration Job (`armoury migrate`, a Helm post-install and pre-upgrade hook that also creates monthly partitions 3 months ahead; the control plane reports not ready until the schema version is at least its expected version; the documented install does not use `--wait` or `--atomic`) and the maintenance CronJob (daily: keeps partitions 3 months ahead, warns on the health endpoint and in metrics when less than 1 month remains; later archive and drop, ARCH30); `armoury_app` owns nothing and is the only login of the control-plane pod, with INSERT but no UPDATE or DELETE on ledger and history tables. The passwords are in two Secrets, and the control-plane pod cannot read the owner Secret. The bundled database gets both logins from the chart; an external database must supply both, the owner login must be able to create schemas, and a database administrator installs the AGE extension once. Only the maintenance CronJob (as `armoury_owner`) exports and drops archived partitions (Retention). Reason: a table owner always has full rights in PostgreSQL, so the application must not own the tables. SBOM blobs only via the `blob` module.
- **Scanning boundary (NFR12):** Syft, Grype, Grant, policy evaluation and signature verification (cosign, FR32) run only in the control plane through `tools`. The agent reports running digests only; the CI scan path submits a digest or the artifact bytes only.
- **Outbound and air-gap boundary (amended 2026-11-05):** two endpoint classes.
  - **Admin-configured endpoints** — registries, package feeds, the OIDC issuer, a private Fulcio, a configured Rekor (ARCH37) and proxies. The module that owns the connection (`inventory`, `auth`, `signing`) calls only its configured URL. A default public URL that the admin accepts when saving a connection (for example the public npm registry) is stored in the connection record and counts as admin-configured.
  - **Built-in public endpoints** — Grype DB, KEV, EPSS, OSV, CVE List, the end-of-life data source (FR33), public Fulcio and Rekor. Only the `feeds`, `enrichment` and `signing` modules call them. Air-gapped mode turns this class off completely.
  - **What leaves the instance (amended 2026-12-13, Story 4.12):** by default a built-in public
    endpoint gets no package name, version or purl. OSV `ids` mode (the default) sends the
    vulnerability IDs of findings only; `fleet` (opt-in) also sends the package queries, except a
    package whose purl starts with a prefix of `control-plane.enrichment.osv.exclude`; `full` sends
    nothing about the fleet. The scope manifest of an offline bundle follows the same rule.
  - The Story 10.3 check enforces both classes.

### Requirements → Structure Mapping

| FR group                            | Primary modules                             |
| ----------------------------------- | ------------------------------------------- |
| Fleet Inventory (FR1–5,29,32)       | `inventory`, `agentgw`, `agent/watch`       |
| Scanning & Freshness (FR6–10)       | `scan`, `reeval`, `feeds`                   |
| Enrichment & Prioritization (FR11–15,33) | `enrichment`, `ranking`, `triage`      |
| Blast-Radius & Posture (FR16–20,30) | `posture`, `blastradius`, `graph`, `exports`, `metrics` |
| Compliance Evidence (FR21–25)       | `evidence`, `packs`, `signing`              |
| License (FR26–28)                   | `license`                                   |
| CI scan (FR31)                      | `ciscan` (with `inventory`, `scan`, `license`) |

**Cross-cutting:** `auth` (NFR6, all surfaces), `evidence` (NFR11, written by triage/scan/feeds), provenance metadata (assembled by `posture`/`blastradius`/`packs`, NFR8).

### Data Flow

**Two evaluators per SBOM.** A `Finding` is either a vulnerability match or a license violation:

```
inventory (SBOM via blob)
   ├─► scan / Grype     ─► vulnerability findings ─► enrichment ─► ranking ─┐
   └─► license / Grant  ─► license findings (vs policy FR27) ───────────────┤
                                                                            ▼
                                                  findings ─► posture / blastradius / artifact
```

- **Grype** matches the package@versions in the stored SBOM against its vuln DB (version-range matching, no image pull). **Grant** evaluates licenses on the same SBOM. License findings skip enrichment (no KEV/EPSS) and have no severity; `ranking` places them in the Licences group, listed first and hidden at 0 (violations and warnings; only untriaged violations need attention). They are triagable with the same decision model (FR14) and embedded in the same surfaces (FR28).
- **Feed update → re-evaluation:** `feeds` ingests the new DB; `reeval` **re-matches every stored SBOM by reusing `scan`'s Grype matcher** (faithful and uniform, FR6; amended 2026-12-22). No rebuilds and no rescans of images (NFR5). Updated findings are re-ranked. On a license-policy change, license findings are recomputed from stored license data without re-running Grant (Story 7.3); Grant runs again only for a new SBOM.
- **Evidence:** every scan, feed version, triage decision, stored export and signature check appends to the `evidence` hash-chained ledger (NFR11).
- **CI scan (FR31):** a pipeline runs `armoury scan` (a subcommand of the `armoury` binary, with no scanner inside). Digest mode (default): the CLI sends the image digest and declared build details; the server pulls the image by digest from the connected registry. Upload mode: the CLI uploads the built image or package archive (never source); the server computes the digest itself. Either way the artifact enters the same inventory → Syft → Grype/Grant pipeline at a higher queue priority, the server applies the versioned fleet CI policy (vendor VEX claims never change its result; only a person's review decision does), and the CLI polls (long-operation pattern) and prints the verdict and artifact URL (the piece of software in Software; how CI-only software is grouped there is open, EXPERIENCE Open item 28). Exit codes `0` pass, `1` policy failure, `2` no verdict. An artifact is identified by image digest, or package coordinates plus archive checksum; a known artifact gets a new source record, not a duplicate. A scoped CI token (not a user) authenticates the step.
- **Signing — two distinct roles.** Runtime: `packs` reads the ledger → `signing`/cosign seals the generated pack (FR25; configured signing mode, `key` by default) → SeaweedFS. `signing` is created by Story 4.5 (bundles), used by Story 4.11 (ledger checkpoints, with the control-plane key in `key` mode) and extended by Story 9.4 (packs, `keyless`). Build-time (CI, not runtime): cosign-sign + SLSA-attest Armoury's own images/charts/bundles (NFR7). Verifying customer-artifact signatures is a separate, read-only role (FR32, in v1 since 2026-11-07): `inventory` runs `cosign verify` through `tools` against admin-configured trust; it never signs anything.
- **Exit:** all read surfaces leave via `httpapi` carrying provenance metadata (NFR8); signals leave via `metrics` (Prometheus pull, FR20). The ledger's own integrity is the hash-chain, independent of Sigstore.

## Architecture Validation Results

### Coherence Validation ✅

**Decision compatibility:** Internally consistent — Rust control plane orchestrating the Go OSS tools (Syft/Grype/Grant/cosign) as pinned CLI subprocesses; one Postgres (AGE for graph, relational for state, hash-chained ledger for evidence); SeaweedFS (default) or any S3 for blobs; River (`riverqueue`) for jobs; Svelte SPA over an OpenAPI spine. No version conflicts (AGE supports PG 11–18; all else current). Single-datastore choice directly serves NFR1/NFR4.

**Pattern consistency:** LoB by-capability layout aligns with the FR-group decomposition; OpenAPI-as-contract and the provenance-metadata mandate are enforceable and consistent with NFR8. Locked enums carry the technical terms that the UX glossary (ux-Armoury-2026-11-06) keeps for exports, VEX and docs; UI labels map from them in one place.

**Structure alignment:** Capability modules map 1:1 to FR groups; boundaries (API, agent-proto, the two-class outbound boundary, append-only ledger grants) are concrete and respected by the tree.

### Requirements Coverage Validation

**Functional (33/33 mapped):** Every FR group has owning modules (see Requirements→Structure table). ✅

**Non-functional:** NFR4/6/7/8/9/10/11 fully addressed architecturally. ✅ **NFR2 (sub-minute blast-radius) and NFR5 (1-hour re-eval) are _designed_ but _unvalidated_** — they rest on AGE Cypher latency (R1) and re-evaluation throughput (R2), which need a load test at the scale anchor. ⚠️

### Gap Analysis

**Critical gaps (block implementation):** None. Scaffold + inventory + scan + evidence can begin immediately.

**Important gaps (nail before the dependent slice):**

1. **FR30 data-quality scoring model is undefined.** _(Still open — closed by the Story 8.1 amendment.)_ The PRD/UX deliberately left the scoring algorithm (SBOM depth, scan coverage, feed freshness, enrichment coverage, CVE record quality → score+grade) as an architecture/UX decision. Placed in `posture` but the inputs→score function and grade banding need definition before the DQ API fields and the surfaces in ux-Armoury-2026-11-06 (Software detail value and quality meter, audit report detail, printed cover page; not on Home, not in list rows). The UX grade bands are a placeholder until then (EXPERIENCE Open item 11).
2. **Agent enrollment & identity bootstrap.** _(Closed 2026-12-08: Authentication & Security → Agent enrollment and identity.)_ Transport (mTLS, outbound) is decided, but how the one-line `helm install` agent obtains its mTLS identity + control-plane address/enrollment token isn't specified — and it's on the UJ-1 30-minute critical path.
3. **Performance validation plan** for R1/R2/R11 (NFR2/NFR5) — including measured per-SBOM Grype subprocess cost — an explicit load test at the scale anchor.

**Minor gaps (specify during the relevant slice):**

- ~~FR13 exact ordering~~ (severity groups Critical/High/Medium/Low/Negligible/unrated with a Licences group first; KEV first within each group, then raw EPSS — never shown as a rating — then a stable tie-breaker). **closed 2026-12-23:** see API & Communication Patterns → Issue order (Story 5.1).
- ~~FR15 VEX format coverage~~ — **closed 2026-11-04:** OpenVEX and CycloneDX VEX, user picks per export; CSAF deferred until a customer needs it (ARCH29). ~~The VEX status mapping~~ (locked statuses → each format's states and justifications, including `accepted` and `fix_planned`; decisions per place give one statement per product, so a "Mixed" issue states each product's own effective status (its per-artifact decision if present, else the All places decision); a `fix_planned` decision without a justification uses the planned fix, for example "Update log4j-core to 2.17.2", as its action statement) — **closed 2026-12-25:** see API & Communication Patterns → VEX export (Story 5.6).
- ~~FR23 retention enforcement + SBOM compaction~~ — **closed 2026-11-04/05:** see Data Architecture → Evidence history and Retention.
- ~~Air-gapped _enrichment_ bundle format~~ — **closed 2026-12-12:** see Infrastructure & Deployment → Offline feed bundles (Story 4.5). The end-of-life dataset (FR33) rides the same bundle (Story 4.9 extends the manifest); the Sigstore trusted root for keyless signature verification (FR32) does not: it is built into the binary, with a Helm replacement (Story 4.10, O8).
- ~~FR32 signature verification details (trust configuration, result states, formats, trusted-root delivery, artifact types)~~ — **closed 2026-12-20:** see Core Architectural Decisions → Artifact signature verification (Story 4.10).
- ~~FR33 end-of-life source, licence, coverage, matching rule and staleness threshold~~ — **closed 2026-12-19:** see Core Architectural Decisions → End-of-life data (Story 4.9).
- Stored exports: owning module and whether files are signed. _Open — Story 6.5 planning (O1, O2)._

**Process rules** (project workflow, recorded in `epics.md`, not architecture): PROC1 (Agent Readiness after the scaffold), PROC2 (offer options with smart defaults), PROC3 (`mise run dev` runs continuously during every development step).

### Architecture Completeness Checklist

**Requirements Analysis** — [x] context · [x] scale/complexity · [x] constraints · [x] cross-cutting concerns
**Architectural Decisions** — [x] critical decisions w/ versions · [x] stack specified · [x] integration patterns · [x] performance addressed (validation pending)
**Implementation Patterns** — [x] naming · [x] structure · [x] communication · [x] process
**Project Structure** — [x] directory tree · [x] boundaries · [x] integration points mapped (agent enrollment decided 2026-12-08) · [x] requirements→structure

### Architecture Readiness Assessment

**Overall Status:** **READY WITH MINOR GAPS** — no critical blockers; implementation can start, with FR30 scoring, agent enrollment, and R1/R2 perf validation to be closed before their dependent slices.

**Confidence:** Medium-high.

**Key strengths:** Single-datastore simplicity serving the air-gap/install gates; honest-degradation baked into the API contract; clean FR→capability mapping under LoB; risk register carried from analysis into concrete mitigations.

**Areas for future enhancement:** HA control plane (NFR10 deferral); GUAC-as-service if graph needs outgrow AGE; build provenance capture; MCP query server; **non-Kubernetes runtime agents** (Docker Swarm, HashiCorp Nomad, AWS ECS, Vercel, etc.) — same report-only contract (`proto/agent/v1`), different runtime watcher, so the control plane stays runtime-agnostic.

### Implementation Handoff

**AI agent guidelines:** Follow the documented decisions exactly; use the implementation patterns (LoB, locked enums, provenance metadata) consistently; respect capability + air-gap boundaries; treat OpenAPI/proto as contracts. Refer here for all architectural questions.

**First implementation priority:** the step-3 scaffold commands (repo init), then Postgres-AGE schema + append-only evidence ledger, then the inventory→scan→findings slice.

