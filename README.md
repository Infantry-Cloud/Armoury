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

Agents get two MCP servers from `.pi/mcp.json` after you approve project trust in Pi. `portfolio` (the
tracker) needs no sign-in, but it answers only on the tailnet. For `github-actions` (read-only CI logs),
set `GITHUB_TOKEN` or run `gh auth login`.

`mise.local.toml` is untracked and holds `ARMOURY_OKTETO_CONTEXT` (your Okteto context),
`ARMOURY_KUBE_CONTEXT` (the kube context that `okteto kubeconfig` writes for your namespace) and
`ARMOURY_NAMESPACE` (your Okteto namespace). Every task passes them explicitly; nothing relies on
your current Okteto or kube context.

## Commands

| Command | What it does |
| --- | --- |
| `mise run dev` | Dev loop: `okteto up` builds both images on Okteto, deploys the chart into your namespace and runs the control plane with `cargo watch`; it rebuilds the web app on each change. The UI and API are on `http://localhost:8080`. Keep it running while you work. |
| `mise run dev:migrate` | Runs `okteto deploy` into your namespace again, so the chart migration hook applies a new migration. |
| `mise run check` | The handoff gate: `pins`, `workflows`, `lob`, `secrets`, `rust` (with `cargo deny`), `test-rust`, `web` (with `npm audit signatures`), `chart`, `api`. Stops at the first failing step and names it. CI runs the other steps (`test-tasks`, `test-db`, `test-tasks-cluster`), the e2e specs and CodeQL. |
| `mise run check:fast` | The fast tier (the handoff steps without `api`, plus `test-tasks`), for iteration. Needs no Okteto or kube context. |
| `mise run check:<step>` | One step, for example `mise run check:web`. Run `check:test-db` when you change database code, and `check:test-tasks` when you change `mise-tasks/`. |
| `mise run e2e` | The Playwright specs that are not destructive (smoke, install, same origin, sign-in) against `http://localhost:8080` (override with `ARMOURY_E2E_BASE_URL`) and the kube context and namespace of `mise.local.toml`. The destructive durability and air-gap specs never run here. Fails when nothing is reachable. |
| `mise run gen:api` | Regenerates the Rust server types (openapi-generator in an `okteto test` container) and the TS types from `api/openapi.yaml`. Never edit generated code. |
| `mise run ci` | The CI tiers in CI order: `ci:fast`, `ci:cluster` (`api`, `test-db`, `test-tasks-cluster`), `ci:e2e`. Stops at the first failing tier. It does not run CodeQL: use `mise run ci:codeql` (about 15 minutes). |
| `mise run ci:e2e` | Deploys the working tree into a fresh `armoury-ci-<suffix>` namespace, prints the namespace and base URL, runs the smoke, install, same-origin and durability specs with `okteto test`, redeploys the namespace with `airGapped: true` and runs the air-gap spec, merges both reports into one `e2e.xml` and deletes the namespace (also on failure or Ctrl-C). |
| `jj push --bookmark <name>` | Pre-push gate (`mise run push`): the fast-tier checks, then `jj git push` of the named bookmarks. Refuses `--all`, `--tracked`, `--deleted`, `main`, bookmark patterns and a move that is not forward from the remote bookmark (SD-13). |
| `mise run renovate` | Renovate dry run: lists every dependency it would keep up to date; changes nothing. |

## CI

GitHub Actions only installs mise and runs one task per job (`.github/workflows/`):

- `ci.yml`: `fast` (`ci:fast`, hosted, every event); `cluster` (`ci:cluster`) and `e2e`
  (`ci:e2e`; for a pull request, the Okteto preview `pr-<n>`) on ARC runners for pushes and
  same-repository pull requests only. Pushes run `ci.yml` only on `develop`; other
  branches get CI through their pull request. Move `main` only to a `develop` commit whose `ci-gate`
  has passed: the `main` ruleset needs that result, and a push to `main` runs no `ci.yml`.
  `ci-gate` always runs and fails unless every job succeeded. `.github/rulesets/main.json` is a copy of the GitHub
  `main` ruleset; no job compares them.
  A fork pull request therefore never passes `ci-gate`: a maintainer pushes its commits to a
  branch of this repository to run the cluster tiers.
- `ci.yml` also runs `codeql` (`ci:codeql`, ARC) in parallel with `cluster` and `e2e`, and
  `ci-gate` needs it (SD-21): no story is done on a red CodeQL result.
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
