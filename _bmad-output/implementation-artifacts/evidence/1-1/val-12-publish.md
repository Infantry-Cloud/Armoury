# VAL-12: build and publish (recorded 2026-11-30)

| Check | Run | Result |
| --- | --- | --- |
| Non-`main` push | https://github.com/Infantry-Cloud/Armoury/actions/runs/45882720052 (`develop`, `10e7f07e`) | `build` success; `publish` skipped |
| `main` push | https://github.com/Infantry-Cloud/Armoury/actions/runs/46441971871 (`main`, `3b676d5567b46a1b04c2e65db922ee50aa395c05`) | `build` success on the `armoury-arc` runner through `okteto build`; `helm package` wrote `armoury-0.1.0.tgz`; `publish` success |

| Image | Built digest (`ci:build`) | GHCR digest (`crane digest ghcr.io/infantry-cloud/armoury-<name>:sha-3b676d55…`, checked 2026-11-30) |
| --- | --- | --- |
| control-plane | `sha256:32cea801d99a5b41777e33894b947bf923f8aa7adee2c9a3f8c34ea68d606afb` | `sha256:32cea801d99a5b41777e33894b947bf923f8aa7adee2c9a3f8c34ea68d606afb` |
| agent | `sha256:132718a669461c370ae6850397524a24e7c4e2d8087d35f5f885f93b6d055868` | `sha256:132718a669461c370ae6850397524a24e7c4e2d8087d35f5f885f93b6d055868` |

Each GHCR digest equals its built digest. `build.yml`: top-level `permissions: contents: read`; only `publish` has `packages: write`.
