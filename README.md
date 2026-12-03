# Armoury

Self-hosted software supply-chain security for Kubernetes fleets: a control plane (Rust, with a
SvelteKit web app on the same origin) and a read-only cluster agent, installed with Helm.

Agents: read `AGENTS.md` first.

## Install

One command, with default values and no other configuration:

```sh
helm install armoury oci://ghcr.io/infantry-cloud/charts/armoury --namespace armoury --create-namespace
```

This published chart works from the first release (Epic 10); until then, `mise run ci:e2e` installs
the same chart from this repository with only the image references set. The install brings up the
control plane, a bundled Postgres-AGE and a bundled SeaweedFS on persistent volumes, and a migration
Job that prepares the database. Do not add `--wait` or `--atomic`: the control plane becomes ready
(`GET /api/v1/readyz`) only after that Job (a `post-install,pre-upgrade` hook) has finished.
External database and object store, air-gapped mode, the agent port and every other value:
[`charts/armoury/README.md`](charts/armoury/README.md).

## Prerequisites

- [mise](https://mise.jdx.dev). `mise install` provides every other tool at its pinned version
  (Rust, Node, Helm 4, kubectl, Okteto CLI, crane, CodeQL, Renovate, …). No Java, container
  runtime, local cluster or local database is used.
- An Okteto context on the dev cluster, provided outside this repository: you can log in with
  `okteto context use <okteto-url>`, build images, deploy and run tests in your own Okteto
  namespace. `okteto kubeconfig` writes the kube context for that namespace.

## Init

```sh
mise install
cp mise.local.toml.example mise.local.toml   # then fill in the three site values
# jj has no hooks: `jj push` runs the fast checks before it pushes (once per machine).
jj config set --user aliases.push '["util", "exec", "--", "mise", "run", "push", "--"]'
```

Agents get two MCP servers from `.pi/mcp.json` after you approve project trust in Pi: run
`pi mcp login linear` once, and set `GITHUB_TOKEN` or run `gh auth login` for `github-actions`
(read-only CI logs).

`mise.local.toml` is untracked and holds `ARMOURY_OKTETO_CONTEXT` (your Okteto context),
`ARMOURY_KUBE_CONTEXT` (the kube context that `okteto kubeconfig` writes for your namespace) and
`ARMOURY_NAMESPACE` (your Okteto namespace). Every task passes them explicitly; nothing relies on
your current Okteto or kube context.

## Commands

| Command | What it does |
| --- | --- |
| `mise run dev` | Dev loop: `okteto up` builds both images on Okteto, deploys the chart into your namespace and runs the control plane with `cargo watch`; the UI and API are on `http://localhost:8080`. Keep it running while you work. |
| `mise run check` | The handoff gate. Fast tier: `pins`, `workflows`, `lob`, `secrets`, `rust` (with `cargo deny`), `test-rust`, `web` (with `npm audit signatures`), `chart`, `test-tasks`. Cluster tier: `api`, `test-db`, `test-tasks-cluster`, `codeql`. Then `contracts` (every story contract at the phase it has reached). Stops at the first failing step and names it. |
| `mise run check:fast` | Only the fast tier and `contracts`, for iteration. Needs no Okteto or kube context. |
| `mise run check:<step>` | One gate step, for example `mise run check:web`. |
| `mise run e2e` | The Playwright specs that only read (smoke, install, same origin) against `http://localhost:8080` (override with `ARMOURY_E2E_BASE_URL`) and the kube context and namespace of `mise.local.toml`. The destructive durability and air-gap specs never run here. Fails when nothing is reachable. |
| `mise run gen:api` | Regenerates the Rust server types (openapi-generator in an `okteto test` container) and the TS types from `api/openapi.yaml`. Never edit generated code. |
| `mise run ci` | The CI tiers in CI order: `ci:fast`, `ci:cluster`, `ci:e2e`. Stops at the first failing tier. |
| `mise run ci:contracts` | Binds the JUnit reports of a run to their story contracts and validates every contract against them. After `mise run ci` it reads `$TMPDIR/armoury-check` as a local preview; only a CI run is delivery evidence. |
| `mise run ci:e2e` | Deploys the working tree into a fresh `armoury-ci-<suffix>` namespace, prints the namespace and base URL, runs the smoke, install, same-origin and durability specs with `okteto test`, redeploys the namespace with `airGapped: true` and runs the air-gap spec, merges both reports into one `e2e.xml` and deletes the namespace (also on failure or Ctrl-C). |
| `jj push --bookmark <name>` | Pre-push gate (`mise run push`): the fast-tier checks without `contracts`, then `jj git push` of the named bookmarks. Refuses `--all`, `--tracked`, `--deleted`, `main`, bookmark patterns and a move that is not forward from the remote bookmark (SD-13). |
| `mise run ci:readiness` | The pinned readiness scorer (coverage only): prints the level and the failing criteria. Never run the scorer with `--checklist`; `agent-readiness-checklist.md` is kept by hand. |
| `mise run renovate` | Renovate dry run: lists every dependency it would keep up to date; changes nothing. |

## CI

GitHub Actions only installs mise and runs one task per job (`.github/workflows/`):

- `ci.yml`: `fast` (`ci:fast`, hosted, every event); `cluster` (`ci:cluster`) and `e2e`
  (`ci:e2e`; for a pull request, the Okteto preview `pr-<n>`) on ARC runners for pushes and
  same-repository pull requests only. Pushes run `ci.yml` only on `develop`; other
  branches get CI through their pull request. Move `main` only to a `develop` commit whose `ci-gate`
  has passed: the `main` ruleset needs that result, and a push to `main` runs no `ci.yml`. `cluster` and `e2e` upload their JUnit reports, and
  `codeql` (`ci:codeql`) runs the CodeQL step in parallel with `cluster`. `ruleset` (`ci:ruleset`, hosted) fails when the GitHub `main` ruleset differs from `.github/rulesets/main.json`. `contracts` (hosted)
  checks the reports against every story contract (`ci:contracts`); `ci-gate` always
  runs and fails unless every job succeeded.
  A fork pull request therefore never passes `ci-gate`: a maintainer pushes its commits to a
  branch of this repository to run the cluster tiers.
- `build.yml`: `ci:build` on every push (images with `okteto build`, chart with `helm package`);
  `ci:publish` on `main` waits until `ci.yml` passed for the same commit, then copies both images
  by digest to `ghcr.io/<owner>/armoury-control-plane` and `ghcr.io/<owner>/armoury-agent`.
- `preview-cleanup.yml`: destroys the preview of a closed same-repository pull request.

Dependency updates come from the Mend Renovate GitHub App, not from a workflow. It reads
`renovate.json` and opens pull requests that keep every pin exact; they run CI like any
same-repository pull request. `mise run renovate` previews it locally as a dry run.

Repository setup (outside this repository): an ARC scale set named `armoury-arc` for the
Infantry-Cloud organisation (GitOps `devops/arc`) whose runners provide `ARMOURY_OKTETO_CONTEXT`,
`ARMOURY_KUBE_CONTEXT`, `ARMOURY_NAMESPACE` and an Okteto identity; Okteto access to the repository
for previews; the Mend Renovate app (Renovate Only, Interactive mode); workflow approval required for all external
contributors on every public Infantry-Cloud repository, because any of them can use these runners.

## Licence

Apache-2.0, see `LICENSE`.
