# Contributing to Armoury

Thank you for helping. Read `README.md` for the commands and `AGENTS.md` for the code rules
(Locality of Behaviour, exact pins, no hand-edited generated code). The rules apply to people and
coding agents alike.

## Before you open a pull request

1. Run `mise install`, then `mise run check:fast`. It needs no cluster access.
2. Keep each change to one purpose. Put tests next to the code they test.
3. Never edit generated code: change `api/openapi.yaml`, then run `mise run gen:api`.
4. Pin every new dependency, image and action exactly. `check:pins` tells you when you missed one.
5. Push with `jj push --bookmark <name>` (alias in README.md "Init"). jj runs no Git hooks, so the
   alias runs the fast checks first and pushes nothing when one fails.

## Fork pull requests

A pull request from a fork runs only the hosted `fast` job. The cluster jobs need the project's
self-hosted runners, so `ci-gate` stays red for a fork. When the change looks good, a maintainer
pushes it to a branch of this repository, where the full CI runs. `main` requires `ci-gate`.

## Stories

Product work follows a story spec under `_bmad-output/implementation-artifacts/`, with the acceptance
criteria from `_bmad-output/planning-artifacts/epics.md`. Tests are ordinary code: write them with
the change. If you think an acceptance criterion is wrong, open an issue instead of changing it.

## Security

Do not report a vulnerability in a public issue. See `SECURITY.md`.

## Licence

By contributing, you agree that your contribution is licensed under Apache-2.0 (`LICENSE`).
