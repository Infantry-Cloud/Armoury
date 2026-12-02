# VAL-12: main publish after the ci:publish fix (Code Review 2026-12-02)

Review session bebeac5c-af56-4818-af2e-4f8b08d769af. Commit 82861581754c5048f35a62c9b5eee9f27b5334ce (change tmvzzsoo) on main.

```text
46939287084 build push main 82861581754c5048f35a62c9b5eee9f27b5334ce success | build=success publish=success
## build.yml run 46939287084 log lines
build | Runner name: 'armoury-arc-runner-6zbcj'
build | Machine name: 'armoury-arc-runner-6zbcj'
build | ci:build: control_plane_image=registry.okteto.lab.danielbooth.cloud/armoury-gate/armoury-control-plane@sha256:68042e9c9394da10c049e08b45ec06f7a0216253e50865b97e51e16329127e72
build | ci:build: agent_image=registry.okteto.lab.danielbooth.cloud/armoury-gate/armoury-agent@sha256:03f96f2b52c135e3f23d553420522cdb88b043e815b3e56db729586736ceb386
build | Successfully packaged chart and saved it to: /home/runner/_work/_temp/armoury-build/armoury-0.1.0.tgz
publish | Runner name: 'armoury-arc-runner-hpnx8'
publish | Machine name: 'armoury-arc-runner-hpnx8'
publish | ci:publish: ci-gate check run 143664120455 succeeded for 82861581754c5048f35a62c9b5eee9f27b5334ce
publish | ci:publish: ghcr.io/infantry-cloud/armoury-control-plane@sha256:68042e9c9394da10c049e08b45ec06f7a0216253e50865b97e51e16329127e72
publish | ci:publish: ghcr.io/infantry-cloud/armoury-agent@sha256:03f96f2b52c135e3f23d553420522cdb88b043e815b3e56db729586736ceb386
## crane digest of the GHCR tags 2026-12-02T18:32:36Z
crane digest ghcr.io/infantry-cloud/armoury-control-plane:sha-82861581754c5048f35a62c9b5eee9f27b5334ce = sha256:68042e9c9394da10c049e08b45ec06f7a0216253e50865b97e51e16329127e72
crane digest ghcr.io/infantry-cloud/armoury-agent:sha-82861581754c5048f35a62c9b5eee9f27b5334ce = sha256:03f96f2b52c135e3f23d553420522cdb88b043e815b3e56db729586736ceb386
## build.yml permissions
9:permissions:
10:  contents: read
35:    permissions:
36:      # checks: read lets ci:publish wait for the ci-gate check run of the same commit.
37:      checks: read
38:      contents: read
39:      packages: write
```

Result: each GHCR digest equals its built digest (control-plane sha256:68042e9c..., agent sha256:03f96f2b...). Both jobs ran on armoury-arc runners; ci:build ran okteto build and helm package wrote armoury-0.1.0.tgz; publish found the green ci-gate check run 143664120455 before any crane copy. Only publish has packages: write; build.yml has top-level permissions: contents: read. The digests equal the images listed for VAL-8 (review-2-val-8-images.log).
Non-main push (build only): 46935221640 build push develop 8286158175 success | build=success publish=skipped
