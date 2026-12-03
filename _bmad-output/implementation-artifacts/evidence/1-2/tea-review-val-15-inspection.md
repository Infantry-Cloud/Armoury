# VAL-15 observation record (STORY-1.2 r2, Test Architect inspection)

- Performed by: Murat (TEA Test Review session, 2026-12-03T23:00Z), not the implementation session.
- Tree: jj change `rvmxpznu` (commit `09b35d2d4624`, working copy).
- Procedure: read `README.md` and `charts/armoury/README.md`; compare the documented external rights
  with the roles that `control-plane/tests/blackbox/database.rs` (`Database::create`, VAL-9) creates;
  compare every documented default with `charts/armoury/values.yaml` and the subchart `values.yaml` files (`yq`).

| Expected evidence (VAL-15) | Observation | Result |
| --- | --- | --- |
| One-liner without `--wait`/`--atomic` | `README.md:13` and `charts/armoury/README.md:7`: `helm install armoury oci://ghcr.io/infantry-cloud/charts/armoury --namespace armoury --create-namespace`; both warn against `--wait`/`--atomic` | PASS |
| Every AC-6 value and default | `global.postgres.external.*` (host, port, database, sslMode, ownerUser, appUser, ownerSecret, appSecret) and `global.objectStore.external.*` (endpoint, bucket, region, pathStyle, secret); defaults equal `values.yaml` | PASS |
| Every AC-10 value and default | `airGapped` `false`, `networkPolicy.enabled` `""`, `networkPolicy.extraEgress` `[]`; equal `values.yaml` | PASS |
| Every AC-11 value and default | `control-plane.agentPort.port` 8443, `service.type` `LoadBalancer`, `service.nodePort`, `service.annotations`, `ingress.enabled/className/host/annotations`; equal `charts/control-plane/values.yaml` | PASS |
| Rights list equals the VAL-9 grants | README: `CREATE ROLE armoury_owner LOGIN`, `CREATE ROLE armoury_app LOGIN`, `CREATE DATABASE armoury OWNER armoury_owner`, `CREATE EXTENSION age`, `GRANT USAGE ON SCHEMA ag_catalog TO armoury_owner WITH GRANT OPTION`. `database.rs:45-84` runs the same five statements (run-unique names) | PASS |
| TLS-termination limit | "An Ingress that ends TLS is not supported for the agent port." | PASS |
| CNI requirement | "The policy needs a CNI that enforces egress NetworkPolicies" | PASS |
| `extraEgress` DNS rule for other DNS setups | Names vCluster, OpenShift and NodeLocal DNSCache, with a port-1053 example | PASS |
| Hook timeout and `--timeout` | "Hook timeout: `helm` waits 5 minutes ... Pass a longer `--timeout`" | PASS |

Additional statements not required by AC-13 (no finding): PostgreSQL 15 minimum, `shared_preload_libraries = 'age'`,
the `verify-ca`/`verify-full` public-CA limit, and the uninstall note about kept PVCs and Secrets.

Result candidate: VAL-15 PASS. Code Review must verify this record independently before it writes Delivery Evidence.
