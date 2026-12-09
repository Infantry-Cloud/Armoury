---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-09'
storyId: '3.2'
storyKey: 3-2-read-only-agent-reports-running-workloads
storyFile: _bmad-output/implementation-artifacts/spec-3-2-read-only-agent-reports-running-workloads.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-3-2-read-only-agent-reports-running-workloads.md
change: ztrvmrvq (test(story-3.2): add acceptance tests; the tests, this checklist and the spec records)
detectedStack: fullstack (Rust control plane and agent, PostgreSQL, Helm chart, mise task tests, SvelteKit)
generationMode: AI generation from the spec ACs, the I/O matrix and the Decisions (unattended)
executionMode: sequential (one writer; no subagent)
tddPhase: RED (real failing tests, no test.skip or #[ignore]; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - mise-tasks/check/chart-agent-rbac.test.mjs
  - control-plane/tests/agent_report_refusals.rs
  - control-plane/tests/agent_reports.rs
  - control-plane/tests/agent_heartbeats.rs
  - control-plane/tests/roles.rs (listClusterContainers and its role)
  - control-plane/tests/evidence_coverage.rs (two more marked tables)
  - control-plane/tests/instance.rs (one new test)
  - agent-proto/tests/report_fields.rs
  - web/src/lib/clusters/install.test.ts
  - web/src/routes/(app)/home.test.ts (the empty Home test, two actions)
  - web/src/routes/(app)/surfaces.test.ts (the Home admin controls)
  - web/e2e/connections.spec.ts (the one-liner block and Copy)
  - web/e2e/agent.spec.ts
supportFiles:
  - control-plane/tests/blackbox/agent_stream.rs (gRPC over HTTP/2 on the agent port, on its own thread; `Ended` and `Reports`)
  - control-plane/tests/blackbox/running.rs (`Report` messages from their JSON form, `listClusterContainers` with pages, `eventually`)
  - control-plane/tests/blackbox/{agent_messages.rs, agent_port.rs, mod.rs} (`descriptor` and `strict` public; two modules)
  - control-plane/tests/database.rs (three new modules)
  - Cargo.toml, control-plane/Cargo.toml, agent-proto/Cargo.toml, Cargo.lock (test dependencies `bytes`, `http-body`, `hyper` client and `http2`, `prost-reflect` `serde`; `h2 0.4.21` is new in the lock)
  - web/playwright.config.ts (agent.spec.ts is destructive), okteto.yaml (the e2e command runs agent.spec.ts)
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-3-2-read-only-agent-reports-running-workloads.md
  - _bmad-output/implementation-artifacts/deferred-work.md (DW-107, DW-121, DW-123, DW-125)
  - project-context.md, _bmad/custom/story-lifecycle.md, _bmad/custom/jj-vcs.md, _bmad/custom/linear-workflow.md
  - _bmad-output/test-artifacts/atdd-checklist-3-1-agent-enrollment-and-mtls-identity.md (the earlier convention)
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'The agent subchart grants only get/list/watch on pods and their owners; a chart test fails on any other verb or resource; the image and registry are configurable for a mirror' }
  - { id: AC-2, idSource: generated, text: 'Reflectors keep the running containers and stream deltas over mTLS gRPC; the agent port refuses a report without a valid client certificate; an unresolved digest is reported with its image and a flag' }
  - { id: AC-3, idSource: generated, text: 'Deltas update the running inventory and the heartbeat time is recorded; the agent sends a heartbeat every 30 s' }
  - { id: AC-4, idSource: generated, text: 'A revoked cluster keeps its runtime data, marked stale as of the revocation time' }
  - { id: AC-5, idSource: generated, text: 'The agent sends only running digests and workload locations; never SBOMs or findings' }
  - { id: AC-6, idSource: generated, text: 'Settings → Connections shows the helm one-liner with address and token, the trust text and the exact rules; Copy says Copied for 2 s; the empty Home has two setup actions' }
  - { id: AC-7, idSource: generated, text: 'Unit tests against a mocked kube client and an integration test in a temporary Okteto namespace with the agent own read-only rules' }
---

# ATDD checklist: Story 3.2, read-only agent reports running workloads

The tests use the cheapest level that can fail. The report stream tests are served tests (`test-db`
step): they run `armoury migrate` and `armoury serve`, enrol agents through the Story 3.1 calls, and
send `Report` messages over gRPC on HTTP/2 with a `rustls` client. Chart renders, a descriptor test,
Vitest server renders and two Playwright specs complete the set. No test uses `#[ignore]`,
`test.skip` or a fixed sleep; each wait polls with a deadline.

## Acceptance criteria and tests

| AC | Tests | Level |
| --- | --- | --- |
| AC-1 rules, mirror | `chart-agent-rbac.test.mjs`: `the agent reads only pods and their owners with list and watch` (cluster scope: exact ClusterRole rules, identity in a Role; namespace scope: the same rules in a Role, no ClusterRole, `ARMOURY_WATCH_NAMESPACE`; `agent.watch.scope=everything` refuses the render), `the agent writes only its own identity Secret, which the chart makes empty and keeps` (`armoury-agent-credentials`, `keep`, no data, only `get` and `patch`), `a mirror image ref renders for an air-gapped install`, `the rules on screen are the rendered rules of the one-liner install` (`agent-rbac.json` equals the standalone render as release `armoury-agent`) | chart |
| AC-2 stream, refusal, unresolved | `agent_report_refusals.rs` `a_report_without_a_valid_client_certificate_is_refused` (a control stream first; then none, another CA with the control cluster's name, an earlier generation, a revoked cluster; the table holds the control row only; the current certificate still reports), `a_malformed_or_oversized_report_writes_nothing` (undecodable bytes, a 17 MiB message; a control stream after); `agent_reports.rs` `a_snapshot_and_deltas_update_the_running_inventory` (Deployment, CronJob and bare Pod workloads, two rows a page, the cluster from the certificate, the namespace filter), `an_unresolved_container_is_kept` | served, gRPC client |
| AC-3 inventory, heartbeat | `agent_reports.rs` `a_snapshot_and_deltas_update_the_running_inventory` (a delta replaces and ends rows; a new snapshot ends missing rows and keeps `first_seen_at`; one open row; a reappearing pod opens a new row); `agent_heartbeats.rs` `a_heartbeat_records_its_time` (none before, the time between send and read, a later heartbeat moves it, the other cluster has none, the stream stays open) | served |
| AC-4 stale, not deleted | `agent_report_refusals.rs` `a_revoked_cluster_keeps_its_rows_stale_as_of_the_revocation` (the open stream ends at the next heartbeat; rows and heartbeat stay; `stale_as_of` = `revoked_at`; a new stream is refused; unknown ID 404); `roles.rs` (`listClusterContainers` for auditor and above) | served |
| AC-5 locations and digests only | `agent-proto/tests/report_fields.rs` `the_report_carries_only_locations_and_digests` (client-streaming `AgentReports.Report`; the exact field set of every message it reaches; no field names an SBOM, package, finding, scan, CVE or cluster) | unit (descriptor) |
| AC-6 install surface | `install.test.ts` (the exact one-liner; trust text, every rule of `agent-rbac.json`, the command in a code block, Copy labelled "Copy the install command", trust text before the command); `home.test.ts`, `surfaces.test.ts` (`a:Connect a registry`, `button:Install a cluster agent`); `instance.rs` `the_instance_names_the_agent_address_of_the_one_liner`; `connections.spec.ts` (the one-liner with the instance address and the token, the trust text, Copy writes the clipboard, "Copied" in the polite live region, back to "Copy" after 1.5 to 3 s) | component, standalone, e2e |
| AC-7 cluster test | `web/e2e/agent.spec.ts` `an agent in its own namespace enrols and reports its workloads` (disposable namespace only; the deployed agent in Role form gets a new token from a Secret; it enrols; its inventory holds the control-plane container with `Deployment/<name>` and the running digest, the agent itself, a heartbeat, and its own namespace only; settles DW-123) | e2e (cluster), `ci:e2e` |

Not covered here, and why (Build writes them with the code):

- `agent/src/watch/tests.rs` (owner chains, a container without a digest, a mocked kube API through
  `tower::service_fn`) and `agent/src/report/tests.rs` (`heartbeats_are_due_every_30_seconds`, a
  snapshot first on each stream). A unit test against a module that does not exist stops the agent
  crate from compiling, and then every workspace check fails. `web/e2e/agent.spec.ts` covers the same
  behaviour against a real cluster.
- The agent's Secret patch (DW-121, T8): the chart test proves the rules and the chart-made Secret;
  the agent code is unit-tested by Build.
- The interactive empty-Home flow (name a cluster in place, then the one-liner). The Vitest setup
  renders on the server without a DOM; the component test and the Connections e2e cover the block.
- A digest that is not `sha256:<64 hex>`: the spec does not say whether the server refuses it or
  stores it as unresolved. Build decides and adds the test.

## Red-phase evidence (2026-12-09, before any implementation)

- Served tests (the steps of `check:test-db`, a run-unique AGE Pod, filter on the new and changed
  tests): 8 run, 8 fail. The six stream tests fail on `proto/agent/v1/agent.proto has no message Report`;
  the route test on `the policy table has listClusterContainers`; the coverage test on
  `agentgw.containers is marked`.
- `cargo test -p armoury --test standalone instance`: the new test fails (no `agent_address`); VAL-12 passes.
- `cargo test -p agent-proto --test report_fields`: fails on `agent.proto has the service AgentReports`.
- `node --test mise-tasks/check/chart-agent-rbac.test.mjs`: 3 of 4 fail (the ClusterRole rules, no
  Secret `armoury-agent-credentials`, no `agent-rbac.json`); the mirror test passes today. The Story 3.1
  `chart-agent.test.mjs` and `rust-tests.test.mjs` pass (8 of 8).
- `vitest run`: `install.test.ts` fails (`AgentInstall.svelte` does not exist); the Home tests of
  `home.test.ts` and `surfaces.test.ts` fail (one action, not two); 532 other tests pass.
- `web/e2e/connections.spec.ts` against `mise run dev`: fails at `GET /api/v1/instance names the agent address`.
- `web/e2e/agent.spec.ts` did not run: it is destructive and refuses the dev namespace. It is listed
  with `ARMOURY_E2E_DESTRUCTIVE=true` and runs in `ci:e2e`.
- `cargo clippy --workspace --all-targets -- -D warnings`, `rustfmt --check` of the changed files,
  `cargo deny check`, ESLint, `check:lob` and `check:pins`: clean. `svelte-check` reports the three
  modules that Build adds (`AgentInstall.svelte`, `agent-rbac.json`, `install.ts`).
- Dev deployment (`/readyz` 200): no `agent_address`; the containers route answers 404; the agent port
  ends an `h2`-only TLS client with alert 120 (no application protocol).

## Checks that the tests can pass and can fail

- A throwaway probe (never committed) served gRPC over `h2` with `tokio-rustls` and a hyper HTTP/2
  server, with the planned messages in a temporary copy of `agent.proto`. The harness passed: a valid
  stream gave status 0 after a data frame and trailers, a stream without a certificate gave status 16
  (trailers only), and a certificate of another CA ended the connection (`Closed`).
- With the planned messages in `agent.proto` (temporary), the two main served tests ran past the
  messages and the stream, and failed on the missing route (`GET .../containers: 404`). So the message
  names and the JSON form encode.
- Every refusal follows a control stream that must succeed on the same server, so a closed port
  cannot pass as a refusal. The malformed and oversized cases end with a control stream that stores a row.
- No prototype of the control plane ran. The tonic service, the SQL and the REST parts are unproven until Build.

## Notes for Build

- The tests fix the interfaces in the spec Change Log (messages, the containers answer, columns,
  environment names, the Secret name, web exports and labels). Correct a test with a Change Log reason.
- `agent_stream.rs` offers only `h2` in ALPN, so the agent port must offer `h2` and `http/1.1`
  (T4). Its connection runs on its own thread: the served tests call the blocking REST helpers between sends.
- `agent-proto/tests/val_2_roundtrip.rs` builds `Heartbeat { agent_id }`. T1 replaces that message, so
  Build updates that test.
- `connections.spec.ts` no longer checks the button "Copy the enrolment token": the token is now in
  the one-liner. `clusters.test.ts` (`the token block shows the token one time`) expects the bare token
  in a code block; Build updates it when `EnrollmentToken.svelte` shows the one-liner.
- The existing `chart-agent.test.mjs` test "agent may write one Secret of its own" finds one RoleBinding
  of the agent in the default (cluster-scope) render. Keep the identity rules in their own Role, or
  update that test.
- File sizes: `agent_reports.rs` 293 lines, `blackbox/mod.rs` 460, `agent_stream.rs` 223.
- Linear: INF-45 is In Progress and the manifest has no ATDD item for Story 3.2, so this stage made
  no Linear write.
