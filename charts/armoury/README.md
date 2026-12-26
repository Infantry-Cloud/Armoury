# Armoury Helm chart

Installs the Armoury control plane, the cluster agent and, by default, a bundled Postgres-AGE and a
bundled SeaweedFS on persistent volumes. Requires Helm 4.

```sh
helm install armoury oci://ghcr.io/infantry-cloud/charts/armoury --namespace armoury --create-namespace
```

The published chart and its default image digests arrive with the first release (Epic 10). Do not
use `--wait`, `--atomic` or `--rollback-on-failure`: the migration Job is a `post-install,pre-upgrade` hook, and
the control plane reports ready (`GET /api/v1/readyz`) only after it has finished.

## What the install does

- `<release>-migrate` (Job, `post-install,pre-upgrade` hook) runs `armoury migrate` as the owner
  login: River migrations, then the schema migrations (the first one creates the AGE graph
  `armoury`), then the application login's grants, then the bucket when it does not exist. It
  retries the first database connection and an object store that does not answer yet until
  `migration.timeout` (default `10m`) has passed since its start. A failed Job stays
  for inspection until the next install or upgrade; read it with `kubectl logs job/<release>-migrate`.
- **Hook timeout:** `helm` waits 5 minutes for a hook Job by default. When the database starts
  slowly, `helm` can report a hook timeout while the Job keeps retrying and then succeeds. Pass a
  longer `--timeout` (for example `--timeout 15m`) to `helm install` or `helm upgrade`.
- The control plane uses only the application login and never reads the owner Secret. Liveness is
  `GET /api/v1/healthz`; readiness is `GET /api/v1/readyz` (database answers, schema current, bucket
  exists). `GET /api/v1/instance` reports the air-gap mode; no API operation changes it.
- Sign in as the bootstrap admin (`global.auth.bootstrapAdmin.username`, default `admin`). The
  chart generates its password into the Secret `<release>-bootstrap-admin`, or reads the key
  `password` of `global.auth.bootstrapAdmin.existingSecret`. Read it with:

  ```sh
  kubectl --namespace <namespace> get secret <release>-bootstrap-admin -o jsonpath='{.data.password}' | base64 -d
  ```

  Only the control plane reads it, never the migration Job. The session cookie is always `Secure`,
  so serve the web app over HTTPS, or through `kubectl port-forward` on `localhost`.
  Anyone who can reach the sign-in page can block a known username with wrong passwords
  (`signInLimits`), so choose a username other than `admin` when the page is reachable widely.
  A proxy in front of the web app must not add an `Authorization: Bearer` header: the API reads
  such a request as a CI token and answers 403, also for the sign-in.
- `<release>-maintain` (CronJob, daily at 03:17, one run at a time) runs `armoury maintain` as the
  owner login with the database settings only. It creates the missing month partitions of the
  evidence ledger and of every history table, so that they exist 3 months ahead; `armoury migrate`
  does the same on every install and upgrade.
- `GET /api/v1/evidence/verification` recomputes the evidence ledger's hash chain and reports
  `intact` or the first broken entry. `GET /api/v1/health` reports the ledger, history and database
  size and the headroom of the database volume (see "Storage health"). Both need a session; every
  role may read them.
- Generated passwords and S3 keys are kept across `helm upgrade`. Helm output and `NOTES.txt` never
  print them.
- `helm uninstall` keeps the storage volumes (PVCs) and the Secrets with the generated passwords and
  S3 keys, because the database on the volume still expects those passwords. It also keeps
  `<release>-signing-key`. A clean reinstall deletes all of them first:
  `kubectl delete pvc,secret -l app.kubernetes.io/instance=<release>`. With an external bucket,
  read "Signed ledger checkpoints" first: the bucket keeps the checkpoints of the deleted key.

## Values

| Value | Default | Meaning |
| --- | --- | --- |
| `airGapped` | `false` | No outbound connection except to the database and object store; turns on the egress NetworkPolicy. |
| `networkPolicy.enabled` | `""` | The egress policy: empty follows `airGapped`; `true` or `false` overrides it. The object store ingress policy does not depend on it (see "Object store ports"). |
| `networkPolicy.extraEgress` | `[]` | Extra egress rules, appended unchanged (see below). |
| `storage.headroomWarningPercent` | `80` | `GET /api/v1/health` warns when the database uses this share (%) of its volume or budget. |
| `migration.timeout` | `10m` | How long `armoury migrate` retries the first database connection and an object store that does not answer. |
| `global.postgres.external.host` | `""` | Set to use an external Postgres-AGE; the bundled one is then not rendered. |
| `global.postgres.external.port` | `5432` | External database port. |
| `global.postgres.external.database` | `armoury` | External database name. |
| `global.postgres.external.sslMode` | `require` | `disable`, `allow`, `prefer`, `require`, `verify-ca` or `verify-full`. `verify-ca` and `verify-full` trust only public CAs (the chart mounts no CA certificate); use `require` for a server with a private CA. |
| `global.postgres.external.ownerUser` | `armoury_owner` | Owner login (migration Job only). |
| `global.postgres.external.appUser` | `armoury_app` | Application login (control plane). |
| `global.postgres.external.ownerSecret` | `""` | Existing Secret with key `password` for the owner login. Required with an external database. |
| `global.postgres.external.appSecret` | `""` | Existing Secret with key `password` for the application login. Required with an external database. |
| `global.postgres.external.budget` | `""` | The storage that an external database may use, as bytes or a Kubernetes quantity (`200Gi`); the storage health measures against it. Empty: no budget, and `GET /api/v1/health` reports the sizes only, with the note `no budget set — headroom unknown`. |
| `global.objectStore.external.endpoint` | `""` | Set to use an external S3 endpoint (for example `https://s3.eu-west-1.amazonaws.com`); the bundled SeaweedFS is then not rendered. An `https` endpoint must have a certificate from a public CA (the chart mounts no CA certificate). The control plane connects directly and ignores `HTTP_PROXY`/`HTTPS_PROXY`. |
| `global.objectStore.external.bucket` | `armoury` | Bucket; `armoury migrate` creates it when it does not exist. Also used by the bundled store. |
| `global.objectStore.external.region` | `us-east-1` | S3 region. |
| `global.objectStore.external.pathStyle` | `true` | Path-style URLs (`false`: virtual-host style). |
| `global.objectStore.external.secret` | `""` | Existing Secret with keys `access-key-id` and `secret-access-key`. Required with an external store. |
| `global.auth.bootstrapAdmin.username` | `admin` | Username of the bootstrap admin. |
| `global.credentials.existingSecret` | `""` | Existing Secret with the key `master-key` (at least 32 characters) and, during a rotation, `previous-master-key`; only the control plane reads it. Empty generates and keeps `<release>-master-key` (see "Registry credentials and the master key"). |
| `global.auth.bootstrapAdmin.existingSecret` | `""` | Existing Secret with key `password` for the bootstrap admin; empty generates and keeps `<release>-bootstrap-admin`. The password must not contain an HTML tag such as `<b>`: the API refuses such input. |
| `global.auth.session.idleTimeout` | `8h` | A session unused for this long ends (`s`, `m` or `h`). |
| `global.auth.session.maxLifetime` | `24h` | A session ends this long after sign-in, used or not. |
| `global.auth.signInLimits.usernameFailures` | `5` | Failed sign-ins for one username within `usernameWindow` that block it. |
| `global.auth.signInLimits.usernameWindow` | `15m` | Window of the username failures. |
| `global.auth.signInLimits.usernameBlock` | `15m` | How long a blocked username is refused, even with the right password. |
| `global.auth.signInLimits.addressAttempts` | `20` | Sign-in attempts from one TCP peer address within `addressWindow`. Behind a proxy or SNAT all clients share one address. Each OIDC sign-in start counts too. |
| `global.auth.signInLimits.addressWindow` | `15m` | Window of the address attempts. The limits live in the control plane's memory: one replica, reset on restart. |
| `global.auth.oidc.issuer` | `""` | OIDC issuer URL (`https`); empty turns OIDC sign-in off, so only the bootstrap admin signs in. The control plane contacts the issuer only during an OIDC sign-in. With the egress policy on, allow the issuer in `networkPolicy.extraEgress`, and also the hosts of its `token_endpoint` and `jwks_uri` when they are different. The issuer must have a certificate from a public CA (the chart mounts no CA certificate). The control plane connects directly and ignores `HTTP_PROXY`/`HTTPS_PROXY`. The IdP must sign ID tokens with RS256. |
| `global.auth.oidc.clientId` | `""` | Client ID at the IdP. Required with an issuer. Put a numeric ID in quotes. |
| `global.auth.oidc.existingSecret` | `""` | Existing Secret with key `client-secret` (confidential client); only the control plane reads it. Empty: a public client with PKCE only. The secret is sent with `client_secret_basic` and must not end in a line break. |
| `global.auth.oidc.redirectUrl` | `""` | `https://<host>/api/v1/auth/oidc/callback`; register this redirect URI at the IdP. Required with an issuer. |
| `global.auth.oidc.scopes` | `[openid, profile, email]` | Scopes of the authorization request; `openid` is always sent. |
| `global.auth.oidc.usernameClaim` | `preferred_username` | ID-token claim of the username; `email`, then `sub`, when it is absent. |
| `global.auth.oidc.roleClaim` | `groups` | One top-level ID-token claim, a string or a list of strings, that maps to the role. Add the scope to `scopes` if the IdP needs one for this claim (for example `groups`). |
| `global.auth.oidc.roles` | `{admin: [], analyst: [], auditor: []}` | Claim values per role; the highest mapped role wins. A user with no mapped value is denied, never given a default role. A change of the role at the IdP or of this mapping applies at the next sign-in; a session keeps its role up to `session.maxLifetime`. |
| `control-plane.image.ref` / `agent.image.ref` | `""` | Images by digest (`repository@sha256:<digest>`); a tag-only reference does not render. |
| `control-plane.agentPort.port` | `8443` | The agent port (container port `agent`). |
| `control-plane.agentPort.address` | `""` | `host:port` that agents dial; Settings → Connections puts it in the agent install one-liner. Empty: `<ingress.host>:443` when the Ingress is enabled with a host, else the in-cluster Service address `<release>-agent-port.<namespace>.svc:<port>`, which works for an agent in the same cluster only. |
| `control-plane.agentPort.certificateLifetime` | `720h` | Lifetime of an agent's client certificate, `1h` to `2160h` (90 days); the agent renews at half of it. A value out of range refuses the start. |
| `control-plane.agentPort.tokenLifetime` | `1h` | Lifetime of a single-use enrollment token, above `0s` and at most `24h`. |
| `control-plane.agentPort.staleAfter` | `5m` | A cluster whose last agent heartbeat is older reads `stale` in Settings → Connections and the API, `1m` to `24h`. Its running data stays, marked stale as of that heartbeat. |
| `control-plane.agentPort.disconnectedAfter` | `60m` | A cluster whose last heartbeat is older reads `disconnected`; above `staleAfter`, at most `720h`. An invalid pair refuses the start. |
| `control-plane.agentPort.service.type` | `LoadBalancer` | `LoadBalancer` or `NodePort`; the Service is `ClusterIP` when the Ingress is enabled. |
| `control-plane.agentPort.service.nodePort` | `""` | Fixed node port for `NodePort`; empty lets Kubernetes choose. |
| `control-plane.agentPort.service.annotations` | `{}` | Annotations of the agent Service. |
| `control-plane.agentPort.ingress.enabled` | `false` | An Ingress with TLS passthrough to the agent Service. |
| `control-plane.agentPort.ingress.className` | `""` | Ingress class that supports TLS passthrough. |
| `control-plane.agentPort.ingress.host` | `""` | Host name of the agent endpoint (required with the Ingress). |
| `control-plane.agentPort.ingress.annotations` | `{}` | Annotations that turn on passthrough, for example `nginx.ingress.kubernetes.io/ssl-passthrough: "true"`. |
| `control-plane.agentPort.tls.secretName` | `""` | A `kubernetes.io/tls` Secret (for example from cert-manager) with a server certificate from your own CA for the host that agents dial. The port presents its `tls.crt` chain instead of the built-in one; only the control-plane Pod mounts it. An unreadable or invalid pair refuses the start; a renewed Secret takes effect at the next restart. See "Agent port". |
| `agent.controlPlane.address` | `""` | `host:port` of the control plane's agent port, for example `agents.armoury.example:8443`. Empty: the agent starts and waits, with one log line. |
| `agent.controlPlane.caBundle` | `""` | PEM certificates of the CA that issued `control-plane.agentPort.tls.secretName` (`--set-file agent.controlPlane.caBundle=ca.pem`), in a ConfigMap. Set: the agent verifies the port's chain against this bundle and the host of `agent.controlPlane.address`. An unreadable or empty bundle refuses the start. |
| `agent.enrollment.token` | `""` | The single-use enrollment token from Settings → Connections. It goes into the Secret `<release>-agent-enrollment` (`armoury-agent-enrollment` for the one-liner's release), which only the agent reads. |
| `agent.transport` | `auto` | How the agent reports: `auto` (gRPC first at each reconnect; HTTPS long-poll at once when gRPC cannot connect or fails within 60 s), `grpc`, or `long-poll` (one HTTP/1.1 `POST` per report, for networks that block HTTP/2). Any other value does not render. |
| `agent.proxy.url` | `""` | `http://[user:password@]host:port` of an egress proxy. Every call of the agent to the agent port opens a `CONNECT` tunnel through it, with Basic proxy authentication from the user info; calls to the Kubernetes API do not use it. It goes into the agent's Secret `<release>-agent-enrollment`. Another scheme (`https://`) or a path refuses the start. Empty: the agent dials directly and ignores the proxy variables of its environment. |
| `agent.watch.scope` | `cluster` | What the agent reads: `cluster` (a ClusterRole; every namespace) or `namespace` (a Role with the same rules; the release namespace only, for a namespace that cannot create cluster objects). Any other value does not render. |
| `control-plane.enumeration.interval` | `15m` | How often every connection is enumerated again (`30s`, `15m`, `1h`); new digests are then SBOM'd and scanned without a trigger, and digests the registry no longer lists (no tag points at them) are marked no longer present. Zero refuses the start. |
| `control-plane.sbom.workers` | `""` | Concurrent Syft runs (SBOM jobs); empty: the CPU limit of the Pod, at least 2. See "SBOM generation". |
| `control-plane.scan.workers` | `""` | Concurrent Grype runs (scan jobs, re-evaluation rescans included); empty: the CPU limit of the Pod, at least 2. Zero or another value that is not a positive whole number refuses the start. See "Vulnerability scanning". |
| `control-plane.sbom.timeout` | `""` | How long one Syft run may take (`30s`, `20m`) before it is killed and the SBOM job retries; empty: 20 minutes. Zero refuses the start. A value above 24 minutes has no effect: an SBOM job attempt ends then. |
| `control-plane.sbom.scratchSizeLimit` | `20Gi` | Size limit of the `/tmp` emptyDir where Syft downloads image layers. |
| `control-plane.feeds.sizeLimit` | `14Gi` | Size limit of the `feeds` emptyDir (`/var/lib/armoury/feeds`) that holds the current and previous Grype vulnerability DBs and a staging import. See "Vulnerability scanning". |
| `control-plane.feeds.updateInterval` | `6h` | How often a connected control plane checks the Grype DB listing for a newer DB (`30m`, `6h`); it also checks at start. Zero refuses the start. Air-gapped: never. |
| `control-plane.enrichment.updateInterval` | `6h` | How often a connected control plane fetches the CISA KEV catalogue, the EPSS scores, the CVE List, OSV and the end-of-life data (`30m`, `6h`); it also fetches at start. Zero refuses the start. Air-gapped: never. |
| `control-plane.freshness.staleAfter.{vulnerabilityDb,kev,epss,cveList,osv,endOfLife}` | `48h` each | Connected: how long after its last update (the Grype DB: after its build) each feed reads stale. A stale feed turns amber on the Home strip, adds one plain caveat to the Home summary and to `provenance.caveats`, and Home no longer claims nothing needs you. The end-of-life data is not on Home: its caveat shows on Software detail and in Settings → Sources. Zero, no unit or an unreadable value refuses the start. |
| `control-plane.freshness.bundleStaleAfter` | `168h` | Air-gapped: how long after its creation the active feed bundle, and every feed it brought, reads stale; its one caveat then speaks for the feeds. Zero, no unit or an unreadable value refuses the start. |
| `control-plane.evidence.checkpointInterval` | `24h` | How often the head of the evidence ledger is signed and kept outside the database (`30m`, `24h`); at start too when none exists or one is overdue. Zero refuses the start. Air-gapped too. See "Signed ledger checkpoints". |
| `control-plane.signing.existingSecret` | `""` | Existing Secret with the checkpoint signing key in cosign's `k8s://` layout (`cosign.key`, `cosign.password`); only the control plane mounts it. Only an ECDSA P-256 key is accepted; another key refuses the start. Empty generates a P-256 key and keeps it in `<release>-signing-key`. GitOps tools without `lookup` must set this. |
| `control-plane.signing.previousPublicKeys` | `[]` | PEM public keys (ECDSA P-256) of earlier signing keys, so their checkpoints still verify after a rotation. An entry that is no such key refuses the start. |
| `control-plane.feeds.bundle.trustedPublicKeys` | `[]` | PEM public keys (cosign ECDSA P-256) that an offline feed bundle import trusts; empty refuses every import. Remove a key to stop trusting it. An entry that is no such key refuses the start. Apart from `signing.previousPublicKeys`. See "Offline feed bundles". |
| `control-plane.signatures.trustedSigners` | `[]` | The signers whose artifact signatures Armoury trusts: `{kind: key, publicKey: <PEM>}` (ECDSA P-256) or `{kind: keyless, issuer: <OIDC issuer>, subject: <certificate subject>}`, exact strings. Not empty: this list is the signature policy, Settings → Policy is read-only, and a changed list is a new policy version at start. Empty: admins set the signers in Settings → Policy, and until then no signature is checked; a list that was set and is then emptied becomes a new empty version at start, so its signers are no longer trusted. An entry that is not valid refuses the start. See "Artifact signatures". |
| `control-plane.signatures.trustedRoot` | `""` | A Sigstore `trusted_root.json` (its text: `--set-file control-plane.signatures.trustedRoot=trusted_root.json`) that replaces the built-in public-good root, for a private Sigstore or a newer root. Empty: the built-in root. Text that is not JSON, or JSON without the trusted root `mediaType`, refuses the start. |
| `control-plane.resources` | requests `100m`/`128Mi`/`12Gi` ephemeral storage, limits `4` CPU/`5Gi` | The control-plane container; Syft and Grype run inside it and share its CPU and memory. For about 3,000 images set the limits to `8` CPU/`10Gi` (see "Vulnerability scanning", "Size"). The Pod stays `Pending` until a node has `12Gi` of ephemeral storage to allocate (two Grype DBs and a staging import). |
| `postgres-age.persistence.size` | `20Gi` | Bundled Postgres volume. |
| `postgres-age.persistence.storageClass` | `""` | Empty: the cluster default StorageClass. |
| `seaweedfs.persistence.size` | `50Gi` | Bundled SeaweedFS volume. |
| `seaweedfs.persistence.storageClass` | `""` | Empty: the cluster default StorageClass. |

The bundled Postgres runs `apache/age:release_PG18_1.8.0` and the bundled SeaweedFS runs
`chrislusf/seaweedfs:4.56` (`weed mini`, S3 on port 8333, admin UI and telemetry off; see "Object
store ports"), both pinned by digest. The bundled database has three generated passwords in three Secrets: the superuser (only
the Postgres Pod reads it), `armoury_owner` and `armoury_app`.

## Agent port

Cluster agents connect to a separate port, 8443, through its own Service. The control plane ends
the agents' mutual TLS itself with its own built-in certificate authority (CA), so an Ingress must
pass TLS through unchanged. **An Ingress that ends TLS is not supported for the agent port.** The
agent opens every connection; the control plane never connects to an agent.

- **Enrolment.** An admin adds a cluster in Settings → Connections and copies its enrollment token
  (shown one time; single use; valid for `control-plane.agentPort.tokenLifetime`). Install the agent
  with `agent.controlPlane.address` and `agent.enrollment.token`. The token carries the fingerprint
  of the CA, so the agent checks the server before it sends the token (with a CA bundle it checks
  the server against the bundle instead: see "A server certificate from your own CA"). The agent
  makes its own key, which never leaves its cluster, and gets a client certificate for that cluster.
- **Value names.** This README names each agent value as the umbrella chart takes it, with the
  `agent.` prefix. The one-liner of Settings → Connections installs the agent chart alone, which
  takes the same names without the prefix: `--set transport=long-poll`,
  `--set proxy.url=http://proxy.corp.example:3128`, `--set-file controlPlane.caBundle=ca.pem`. That
  chart refuses a value with the `agent.` prefix, so no setting is ignored without a message.
- **The agent's rights.** Read-only on your workloads: list and watch only, never cluster-admin. It
  writes one Secret of its own. The agent lists and watches `pods`, `apps/replicasets` and
  `batch/jobs` (a ClusterRole, or a Role with `agent.watch.scope=namespace`) and nothing else; Settings
  → Connections shows these rules before install. Its only write is `get` and `patch` on
  `<release>-agent-credentials` in its namespace: the chart makes that Secret empty and keeps it at
  `helm uninstall`, and the agent patches in its key, its certificate and the CA, so a Pod restart
  keeps the identity. To enrol again, set a new `agent.enrollment.token`: the agent enrols when the
  token differs from the one that made its identity. Do not empty the Secret while a spent token is
  in the values: the agent then has no identity and its token is refused (`TOKEN_USED`).
  **Upgrade from an earlier agent:** it kept its identity in `<release>-agent-identity`, which the
  agent no longer reads. Issue a new token for its cluster, upgrade the agent with it, then delete
  the old Secret.
- **Cluster-scoped RBAC.** The default `agent.watch.scope: cluster` makes a ClusterRole and a
  ClusterRoleBinding. So the person who installs the agent needs the right to create cluster-scoped
  RBAC objects. `agent.watch.scope=namespace` avoids it: the chart then makes a Role and a
  RoleBinding only, and the agent reads only its own namespace.
- **Removing an agent for good.** `helm uninstall` keeps the identity Secret
  `<release>-agent-credentials` (`helm.sh/resource-policy: keep`). It holds a client key that works
  until its certificate expires. To remove an agent for good, revoke the cluster in Settings →
  Connections, then delete that Secret.
- **Reports.** Over the same mutual TLS, the agent streams its running containers to the agent port
  (gRPC on HTTP/2, or the long-poll fallback below): a snapshot when it connects, then each change, and a heartbeat every 30 s. It
  sends where each container runs and its image digest, never an SBOM or a finding. A container
  without a digest is reported with its image reference as unresolved. A revoked cluster's stream
  ends at its next heartbeat; its rows stay, stale as of the revocation. A connection also ends when
  its certificate expires.
- **Renewal and revocation.** The agent renews its certificate at half its lifetime. An admin can
  revoke a cluster: its certificates are then refused at once. An admin can also issue a new token
  for it (also after a revocation): when an agent enrols with that token, every earlier certificate
  of that cluster is refused, and the cluster keeps its ID and its history. When a
  certificate has expired, the admin issues a new token and the agent is upgraded with it.
- **Locked-down networks: the long-poll fallback.** Where a proxy or firewall blocks HTTP/2, the agent
  reports over HTTPS long-poll on the same port with the same client certificate: each snapshot,
  change and heartbeat is one HTTP/1.1 `POST` in a session. With `agent.transport=auto` (the default)
  each reconnect tries gRPC first. A long-poll session that works stays until it fails, also after
  the network passes HTTP/2 again: restart the agent Pod to try gRPC at once. Settings → Connections
  shows the transport of each cluster's last heartbeat ("Transport: gRPC stream" or "Transport:
  HTTPS long-poll").
- **Proxies.** Set `agent.proxy.url` (`http://[user:password@]host:port`; percent-encode a reserved
  character such as `@`, `:` or `/` in the user or password, and a comma as `%2C`, because `--set`
  splits a value at a comma): enrolment, renewal and both report
  transports tunnel through it with `CONNECT`, so the mutual TLS stays end to end. The agent
  never reads `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` or `NO_PROXY`. A proxy that opens TLS (TLS
  inspection) cannot carry the mutual TLS: exempt the agent port from TLS inspection.
- **A server certificate from your own CA.** When policy needs one, put it with its key in a
  `kubernetes.io/tls` Secret for the host that agents dial (the chain in `tls.crt`, leaf first) and
  set `control-plane.agentPort.tls.secretName`. Install the agents with that CA in
  `agent.controlPlane.caBundle`: they then check the chain against the bundle and the dialled host.
  Client certificates still come from the built-in CA, and an agent enrols only when the CA that
  enrolment returns has the token's fingerprint; a renewal keeps that CA. An agent without the
  bundle refuses such a port.
  The switch has no overlap: an agent with the bundle refuses the built-in chain, and an agent
  without it refuses yours. Set the Secret on the control plane, then upgrade each agent with the
  bundle at once; agents report again after their upgrade. The bundle must hold only the CA that
  issues the agent port's certificate: enrolment sends its token to any server that the bundle trusts
  for that host, so a broad bundle (for example a TLS-inspecting proxy's CA) can expose and use up
  the token.
- **Limits.** A stolen agent key works until its certificate expires or an admin revokes the
  cluster. The control plane's CA key is sealed under the master key (see "Registry credentials and
  the master key"), and a master-key rotation re-wraps it.

## External database

The server must be PostgreSQL 15 or later: on earlier versions every login can create tables in
schema `public`, which the owner login cannot revoke. An administrator prepares the database once.
The owner login then needs exactly these rights;
`armoury migrate` fails with a message that names a missing one:

```sql
CREATE ROLE armoury_owner LOGIN PASSWORD '<owner password>';
CREATE ROLE armoury_app LOGIN PASSWORD '<application password>';
CREATE DATABASE armoury OWNER armoury_owner;   -- the owner creates schemas in it
\connect armoury
CREATE EXTENSION age;
GRANT USAGE ON SCHEMA ag_catalog TO armoury_owner WITH GRANT OPTION;
```

The server must load AGE (`shared_preload_libraries = 'age'`). `armoury migrate` creates the schemas
`river` and `armoury` (the graph) and grants `armoury_app` what it needs on every run; the
application login owns nothing and cannot create schemas or tables, temporary tables included
(`armoury migrate` revokes `TEMPORARY` on the database from `PUBLIC`).

The control plane opens at most `control-plane.sbom.workers` + `control-plane.scan.workers` + 10
connections as `armoury_app` (one for each job worker and 8 shared), so leave that room below the server's `max_connections`.
Both worker counts follow the CPU limit when they are empty.

## Air-gapped mode and the egress NetworkPolicy

With `airGapped: true` the chart renders an egress NetworkPolicy for the control-plane, migration
Job and maintenance CronJob Pods. It allows only:

- DNS (UDP and TCP 53) to the Pods `k8s-app=kube-dns` in `kube-system`;
- the bundled database (TCP 5432) and object store (TCP 8333), or an external database or object
  store given as an IPv4 address;
- the rules in `networkPolicy.extraEgress`.

The policy needs a CNI that enforces egress NetworkPolicies (for example Cilium or Calico); without
one it has no effect. Add rules to `networkPolicy.extraEgress`:

- for an external database or object store given by host name (an `ipBlock` for its addresses);
- for each container registry that a connection names (Settings → Connections): a connection URL is
  an explicit endpoint, never a default public one, and without a rule its test reports
  `unreachable`. Admit also the hosts that a connection calls besides the registry: the token
  realm that the registry names in its `WWW-Authenticate` challenge (for example `auth.docker.io`
  for Docker Hub); `api.ecr.<region>.amazonaws.com` for an Amazon ECR connection;
  `oauth2.googleapis.com` and, in provider mode, `artifactregistry.googleapis.com` for a Google
  connection; `registry-1.docker.io` and, in provider mode, `hub.docker.com` for a Docker Hub
  connection;
- when the cluster DNS Pods are not `k8s-app=kube-dns` in `kube-system` on port 53, for example in
  a vCluster, on OpenShift or with NodeLocal DNSCache. Example for a vCluster whose DNS listens on
  port 1053:

```yaml
networkPolicy:
  extraEgress:
    - to:
        - namespaceSelector: {}
      ports:
        - protocol: UDP
          port: 1053
        - protocol: TCP
          port: 1053
```

## SBOM generation

The control plane runs the pinned Syft of its image (checked against its published SHA-256) for
each image it enumerates, one SBOM per image digest. For a multi-platform index it takes the
`linux/amd64` image, or the first image of the index when it has no `linux/amd64` one; a
single-platform image is read as it is. No SBOM made elsewhere is accepted.

Enumeration reads the manifest of each new digest once (one `GET`, which Docker Hub counts as a
pull) and records anything that is not an image as an `oci_artifact` with its media type: Helm
charts, signatures, attestations, AI models. Syft reads Docker AI models (`--from oci-model`, only
the GGUF headers); every other type gets the SBOM state `unsupported`, a coverage gap without Syft
or a retry.

- **Workers:** at most `control-plane.sbom.workers` Syft runs at once. Empty, the count is the CPU
  limit of the Pod (`resources.limits.cpu`, default 4), at least 2. Without a CPU limit the count
  is the node's CPU count, so keep a CPU limit or set `control-plane.sbom.workers`. More workers
  need a higher CPU and memory limit.
- **Memory:** Syft shares the container's memory limit (default `5Gi`: four runs and the server); a
  large image can need about 1 GiB per run. Raise `resources.limits.memory` with the workers.
- **Disk:** Syft downloads the image layers to the `/tmp` emptyDir (`control-plane.sbom.scratchSizeLimit`,
  default `20Gi`); each run removes its folder. Kubernetes evicts the Pod when the limit is passed.
  A package SBOM uses up to about 5 GiB of it per worker: the archive (at most 1 GiB) and its
  unpacked files (at most 4 GiB).
- **Air-gapped:** Syft pulls from the registry of the image's connection, with that connection's
  credentials (passed in its environment, never in its arguments); it never checks for updates. It
  downloads the image layers, which some registries serve from other hosts: Docker Hub from its CDN
  (for example `production.cloudflare.docker.com`), Amazon ECR from an S3 bucket
  (`prod-<region>-starport-layer-bucket.s3.<region>.amazonaws.com`) and GHCR from
  `pkg-containers.githubusercontent.com`. Add those hosts to `networkPolicy.extraEgress` too, or
  the SBOM jobs fail and retry. A package feed can serve its archives from another host, like
  `files.pythonhosted.org` for `pypi.org` or `static.crates.io` (the `dl` of its `config.json`) for
  `index.crates.io`: add that host as you add the feed's own. Maven Central and `proxy.golang.org`
  serve their files from their own host. A Go proxy has no checksums, so each new version's zip is
  downloaded once to measure its digest (a run starts these downloads for up to 60 s per module;
  the rest in the next run).
- A failed SBOM marks the artifact `sbom_failed` with the reason and retries after 1 min, doubling
  to at most 1 h; it is never dropped.

## Vulnerability scanning

The control plane scans each stored SBOM with the pinned Grype of its image, with one fleet-wide
configuration: `grype sbom:<file> -o json --by-cve`, no configuration file, no automatic DB update and no per-artifact or API setting. No finding made
elsewhere is accepted.

- **Vulnerability DB:** the `feeds` emptyDir at `/var/lib/armoury/feeds`
  (`control-plane.feeds.sizeLimit`, default `14Gi`; each DB is about 3.5 GB unpacked) holds each DB
  in its own version folder: the current one and the previous one, so a scan that runs during an
  update keeps its DB. Older versions are removed. A Pod restart empties it, so the newest DB
  downloads again; a re-evaluation needs no previous DB.
- **Grype build:** the image builds Grype from its release source (checked against a pinned SHA-256)
  with the fix of anchore/grype pull request 3947, so a scan does not hash the whole DB again; the
  import still checks it. The recorded version says so, for example `0.122.1+pr3947`.
- **Connected mode:** at start and then every `control-plane.feeds.updateInterval` (default `6h`),
  the control plane reads the listing `https://grype.anchore.io/databases/v6/latest.json`. When it
  names a newer DB, the control plane downloads the archive into a staging folder, checks its
  SHA-256 against the listing, imports it with `grype db import`, checks that Grype reports the
  listed schema version and build time, records the version (its checksum, archive URL and
  retrieval time) with a `feed.grype_db.activated` ledger entry, and only then renames it into
  place. Any failure keeps the current DB active: `GET /api/v1/posture` reports the vulnerability
  data stale with the reason, and the next attempt follows after 1 min, doubling to at most 1 h or
  the interval. The control plane connects directly, with the image's CA certificates, and ignores
  `HTTP_PROXY`/`HTTPS_PROXY`. With `networkPolicy.enabled: true` in connected mode,
  admit `grype.anchore.io` in `networkPolicy.extraEgress`. Until the first DB is active, each
  artifact reports "no vulnerability database yet — the download has not finished".
- **Air-gapped mode:** no update runs and no request reaches the listing, so there is no DB and
  no scan runs; each artifact reports "no vulnerability database — import a feed bundle", a
  coverage gap, never zero findings. An offline feed bundle carries the data across and its import
  activates it (next section).
- **KEV and EPSS enrichment:** in connected mode, at start and then every
  `control-plane.enrichment.updateInterval` (default `6h`), the control plane fetches the CISA KEV
  catalogue (`https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json`)
  and the EPSS scores (`https://epss.empiricalsecurity.com/epss_scores-current.csv.gz`). Each
  document is validated whole; a new one (another SHA-256) becomes the current snapshot with its
  version, retrieval time and an `enrichment.kev.activated` or `enrichment.epss.activated` ledger
  entry, in one transaction. Finding groups join the current snapshots on any alias when they are read, so
  no rescan runs. Any failure keeps the previous snapshot: `GET /api/v1/posture` reports the source
  stale with the reason and retries after 1 min, doubling to at most 1 h or the interval. With
  `networkPolicy.enabled: true` in connected mode, admit `www.cisa.gov` and
  `epss.empiricalsecurity.com` in `networkPolicy.extraEgress`. Air-gapped: no request is made.
- **CVE List and OSV enrichment:** on the same schedule, the control plane mirrors the CVE List v5
  from its GitHub releases (`https://github.com/CVEProject/cvelistV5/releases/download/`): a
  baseline of every record (looked for in each hourly release of today, then of yesterday; about
  700 MB, unpacked in the scratch folder, so allow about 1.5 GB of `scratchSizeLimit`), then each
  end-of-day delta. `control-plane.enrichment.osv.mode` picks how OSV
  records are fetched: `ids` (default) asks `https://api.osv.dev` only for the records of the
  aliases of findings (`GET /v1/vulns/{id}`) and sends no package name, version or purl; `fleet`
  (opt-in) also sends the purl of each package in stored SBOMs, except those that start with a
  prefix in `control-plane.enrichment.osv.exclude` (for example `pkg:npm/@acme/` or
  `pkg:golang/git.corp.internal/`; matched percent-decoded and in any case; an entry that is not
  `pkg:<type>/...` or holds a space refuses the start; the log counts the packages left out and
  the prefixes that matched no package, and never names them); `full` downloads every record
  (`https://osv-vulnerabilities.storage.googleapis.com/all.zip`, about 3.3 GB) to the scratch
  folder each check. Each document or run that writes records is one snapshot with an
  `enrichment.cve_list.activated` or `enrichment.osv.activated` ledger entry; a correction is a
  superseding record version, and failures behave as for KEV and EPSS. With
  `networkPolicy.enabled: true` in connected mode, admit `github.com`, its release-asset redirect
  host `release-assets.githubusercontent.com` and `api.osv.dev` in `networkPolicy.extraEgress`,
  and for `full` mode `osv-vulnerabilities.storage.googleapis.com`. Air-gapped: no request is made.

  **Upgrade note (Story 4.12):** the OSV default was `fleet`, which sent every in-house package
  name and version to OSV; an upgrade with the value unset runs `ids`. To keep the package
  advisories, opt in to `fleet` and list your private namespaces (a list needs `--set-json` or a
  values file; a plain `--set` string refuses the start):

  ```sh
  --set control-plane.enrichment.osv.mode=fleet \
  --set-json 'control-plane.enrichment.osv.exclude=["pkg:npm/@acme/","pkg:golang/git.corp.internal/"]'
  ```

  **OSV findings (Stories 4.13 and 4.14):** in `fleet` and `full` mode (connected, or by bundle) the
  control plane also evaluates the stored OSV records itself, with no network call, against the npm,
  PyPI, Go, crates.io, Maven, NuGet, RubyGems and Packagist packages of each stored SBOM: a record
  whose `SEMVER` or `ECOSYSTEM` range holds a package version, and that no Grype finding of the same
  package aliases, becomes a finding with the source `osv` (`GET /api/v1/findings` gives each finding
  group its `sources`). It runs in each Grype scan and, within 30 s of each new OSV snapshot, a mode
  change or an upgrade that changes the evaluation rules, over every artifact in scope, with
  `scan.osv_evaluated` and `scan.osv_fleet_evaluated` ledger entries. A later Grype match or a
  withdrawn record removes the finding. Its severity comes from the record's CVSS vector, else its
  `Ubuntu` word, else the word in `database_specific.severity`, else it is critical for a
  malicious-package record (`MAL-`), else Not rated yet. `GIT` ranges, records with only a list of
  versions, and versions that do not parse in their ecosystem's order (`latest`, `dev-main`, a gem
  with a platform) are not evaluated, and the pass counts them as `not_evaluated`. Distribution
  packages (deb, rpm, apk) are out of scope, not evaluated and not counted: Grype matches them
  against each distribution's own security data. In `ids` mode OSV adds no finding, and Settings →
  Sources says so.

  **Upgrade note (Story 4.14):** the first start runs one new OSV pass, so malicious-package findings
  change from Not rated yet to critical. GitHub advisories that were stored without their severity
  word get it at the next OSV check. Air-gapped, they get it from the next bundle, or from the last
  one: its import is accepted one more time when it gives a word.

- **End-of-life data:** on the same schedule, the control plane fetches the endoflife.date dataset
  (`https://endoflife.date/api/v1/products/full`, about 3 MB; data and API under the MIT licence,
  copyright endoflife.date contributors; no image ships it). Each new document (another SHA-256, a
  `generated_at` not older than the current one) becomes the current snapshot with an
  `enrichment.end_of_life.activated` ledger entry. Software detail joins each package to it at read
  time by exact purl (type, namespace and name) and the longest release cycle that the version
  starts with; a package without such a match reads "No end-of-life data", never supported. OS
  releases are not covered. End-of-life status makes no finding group and no Needs attention count. A
  distribution package is judged by its upstream release cycle, and a distribution may still patch
  it after that upstream end of life.
  Failures behave as for KEV and EPSS. With `networkPolicy.enabled: true` in connected mode, admit
  `endoflife.date` in `networkPolicy.extraEgress`. Air-gapped: no request is made; the data comes
  in the offline feed bundle.
- **Workers:** at most `control-plane.scan.workers` Grype runs at once. Empty, the count is the CPU
  limit of the Pod (`resources.limits.cpu`, default 4), at least 2; without a CPU limit it is the
  node's CPU count. One run uses one CPU, so more workers need a higher CPU limit.
- **Re-evaluation:** each new Grype DB checks every stored SBOM of present software again with these
  workers, behind the first scans of new software. An image that comes back to the registry is scanned then. No image is pulled and no SBOM is made again.
- **Size:** for about 3,000 images set `control-plane.resources.limits` to `cpu: "8"` and
  `memory: 10Gi` on a node with at least 8 cores. The target is a re-evaluation within one hour; this size
  is a projection from a run with 4 cores until `perf/reeval/record.md` has a row with 8. The defaults
  (4 CPU, `5Gi`) are for smaller fleets. Each re-evaluation also stores one new scan result for each image,
  about 300 KiB, so about 0.9 GB for 3,000 images: size `seaweedfs.persistence.size` for the updates you keep.
- A failed scan marks the image `scan_failed` with the reason and retries after 1 min, doubling to
  at most 1 h; an earlier finished scan and its findings stay.

### Offline feed bundles

An offline feed bundle is one uncompressed tar file with the Grype DB, the KEV catalogue, the EPSS
scores, the CVE List and OSV records, the end-of-life data, and a `manifest.json` that lists each file's source,
version, retrieval time and SHA-256. The manifest is signed with cosign and your key; the control
plane image carries the pinned cosign (3.1.6, checked against its published SHA-256). Create a bundle
with the `armoury` binary of the instance's version: an instance refuses a bundle with a component it
does not know or without one it requires (format 1 now requires the end-of-life data).

1. **Key pair**, once, on the connected machine: `cosign generate-key-pair` writes `cosign.key`
   (encrypted with the password you type) and `cosign.pub`. Keep the private key off the
   air-gapped instance; the public key verifies bundles.
2. **Scope**, in the air-gapped instance: `kubectl exec deploy/<release>-control-plane -- armoury
   bundle scope > scope.json` writes the instance's CVE List version, its OSV mode and, in `ids`
   (default) and `fleet` mode, the aliases of its findings; only `fleet` mode adds the OSV query of
   each package in scope that `control-plane.enrichment.osv.exclude` does not list. It holds no
   credential, connection name, registry host, purl qualifier, exclusion entry or excluded package.
   In `fleet` mode it names the other in-scope packages and versions, and `create` sends them to
   `api.osv.dev`: review the file. `ids` mode names no package; `full` sends none either (the
   bundle then carries the full OSV mirror).
3. **Create**, on a connected machine, with the `armoury` binary and cosign 3.1.6 on the path (the
   control-plane image has both): `read -s COSIGN_PASSWORD; export COSIGN_PASSWORD`, then
   `armoury bundle create --key cosign.key --scope scope.json [--out <file>]` (the password only in
   the environment, never in shell history; empty for a key without one). With the image (its
   entrypoint is `armoury`): `docker run --rm --user "$(id -u):$(id -g)" -e COSIGN_PASSWORD -v
   "$PWD:/work" -w /work <control-plane image> bundle create --key cosign.key --scope scope.json
   --out /work/bundle.tar` (the folder holds the key and scope and must be writable by that user).
   Allow free space beside the output of at least twice the bundle, plus about 1.5 GB when it
   carries a CVE List baseline (unpacked to validate it). `create` connects directly and ignores
   `HTTP_PROXY` and `HTTPS_PROXY`. It downloads every source from the same URLs as the online
   updates, validates each document with the same parser, stages the files beside the output, and
   signs the manifest; a wrong key or password fails before the downloads. The CVE List travels as the daily deltas
   from the scope's version (a baseline when it has none or it is more than 30 days old) and OSV in
   the scope's mode (`ids.zip` or `fleet.zip` of the scope's records, or `all.zip`), so an `ids` or
   `fleet` bundle is the Grype DB (about 190 MB) and a few tens of MB more
   (226 MB measured). Without `--scope` the bundle is complete: the CVE List baseline and the full
   OSV mirror, about 4.3 GB; that run takes tens of minutes (46 measured with a debug build), and
   `create` prints its report only at the end. Any failure, Ctrl-C or SIGTERM leaves no bundle.
   A dropped session (SIGHUP) ends `create` like a kill, so run a long `create` with `nohup`, or
   in `tmux` or `screen`. A kill or a power loss can leave a hidden `.armoury-bundle-<id>` folder
   and `<file>.partial` beside the output: delete them. It refuses to run with `airGapped`.
4. **Verify**, offline, with cosign 3.1.6 on the path: the last line `create` prints is `armoury
   bundle verify --key cosign.pub <bundle>`. It checks the signature with no transparency log or
   network request, then every file's size and SHA-256 and the exact set of entries: a changed
   byte fails it.
5. **Import**, in the air-gapped instance, as an admin: Settings → Sources → Import, or
   `curl -X POST --data-binary @bundle.tar -H 'Content-Type: application/octet-stream'
   https://<host>/api/v1/feed-bundles` with the session cookie of an admin (at most 8 GiB; one
   import at a time). The import also works in connected mode. The upload and its unpacked files
   use about twice the bundle's size in `/tmp` (`control-plane.sbom.scratchSizeLimit`, shared with
   Syft); raise that limit before you import a bundle without `--scope`. A proxy in front of
   Armoury must accept a request body of that size and wait several minutes for the answer (with
   ingress-nginx: `nginx.ingress.kubernetes.io/proxy-body-size` and `proxy-read-timeout`). The
   import finishes even when the proxy stops waiting; the posture then shows its result.

The control plane trusts the public keys in `control-plane.feeds.bundle.trustedPublicKeys` (default
none, so every import is refused until you add `cosign.pub`); it picks the key by the signature's key
hint, so a bundle signed by another key reads "signed by a key that this instance does not trust".
It verifies the signature, every file's size and SHA-256 and every document's schema, then
activates all newer components in one database transaction and writes one `feed.bundle.imported`
ledger entry with the manifest digest. Re-evaluation and the enrichment join then follow as for
online updates. A rejected bundle changes nothing: the previous feeds stay active, and the posture
reports each feed and the bundle stale with the reason. A bundle that is not newer than the active
feeds (each component older or equal, the Grype DB by its build time) is refused with "This bundle
is not newer than the active feeds". In air-gapped mode the posture shows the bundle age, stale
after `control-plane.freshness.bundleStaleAfter` (default 7 days).

A scoped bundle carries CVE List deltas from the scope's version. When the active CVE List is not
that version (for example after an older bundle was imported), the import refuses it and names both
versions. The way out: create a bundle without `--scope`, which carries a CVE List baseline, and
import that. The same way out applies when `create` fails because the end-of-day delta of an
earlier day is missing (HTTP 404); its reason names that day.

The Grype DB folders live in an emptyDir, so a Pod restart removes the imported DB and its scans
stop until the next import. After a restart, import the same bundle again: its Grype DB counts as
newer than the missing one, and the other components are `unchanged`.

## Registry credentials and the master key

Registry connections store their read-only credentials encrypted (AES-256-GCM, one data key per
credential, wrapped under the master key). The control plane reads the master key from the key
`master-key` of the Secret `<release>-master-key`, which the chart generates (64 random characters)
and keeps across `helm upgrade` and `helm uninstall`, or from `global.credentials.existingSecret`.
Only the control plane reads it. The key of the agents' CA (see "Agent port") is sealed the same
way. Back the Secret up with the database: without it, no stored credential opens, and each
connection shows `credentials_unreadable` at its next check (its next test, edit or enumeration),
and the agents' CA does not open, so the agent port accepts no agent.

GitOps tools that render the chart without a cluster (Argo CD, Flux with `helm template`) cannot run
`lookup`, so they would generate a new key on every sync: create the Secret yourself and set
`global.credentials.existingSecret`.

To rotate the master key:

1. Copy the current `master-key` value to the key `previous-master-key` of the same Secret.
2. Set `master-key` to a new value of at least 32 characters, then restart the control plane
   (`kubectl rollout restart deployment/<release>-control-plane`).
3. At start the control plane re-wraps every data key of the previous key under the new key (the
   agent CA key included), in one transaction, and logs `credentials re-wrapped under the current master key` with the count
   (also 0).
4. Remove `previous-master-key` only after the rollout has finished and that log line appeared.
   During a rolling update the old Pod can still seal a saved connection under the old key; if a
   connection was saved during the rollout, restart the control plane once more and wait for the
   line again.

## Object store ports

The bundled SeaweedFS (`weed mini` 4.56) turns off every port that it can: WebDAV (7333), the
Iceberg (8181) and Lance (9101) catalogues, the admin UI and the legacy admin port. With
`-admin.allowInsecureBind=false` the admin interface (12535 and its gRPC port 22535) listens on
loopback only. These SeaweedFS ports stay open, because `weed mini` cannot turn them off and binds
them to the same address as S3:
- 8333: S3, the only port that Armoury uses (with the generated keys), and its gRPC port 18333;
- 8888 (filer), 9333 (master) and 9340 (volume), and their gRPC ports 18888, 19333 and 19340: the
  parts of `weed mini` that store the objects. They answer without authentication.

An ingress NetworkPolicy, rendered whenever the bundled SeaweedFS is (air-gapped or not), admits
only the control plane and the migration Job (label `armoury.infantry.cloud/object-store-client`),
and only on port 8333. Every other Pod, the maintenance CronJob included, reaches no SeaweedFS port.

The first upgrade from a release without this policy has a short gap: the old control-plane Pod
has no client label, so it loses the object store and is not ready until the new Pod replaces it.

The object store ingress policy needs a CNI that enforces NetworkPolicy (for example Cilium or
Calico). Without one every Pod in the cluster can read the stored objects through the filer port.

## Artifact signatures

The control plane runs the pinned cosign to check the signatures of each registry image and OCI
artifact (not the signature, attestation and Sigstore bundle manifests, package feed versions or
uploads) against the trusted signers: at its first discovery, at Check again and after each change
of the signers. It reads the cosign signature (`sha256-<hex>.sig`) and the Sigstore bundle attached
as a referrer, by digest, from the same registry with the connection's read-only credentials, which
reach cosign only in a Docker `config.json` in its private run folder. A result is shown on
Software detail and appended to the evidence ledger; it is never a finding group and never counts toward
Needs attention.

A signature check never calls public Fulcio, Rekor or the Sigstore TUF repository, connected or
air-gapped: a key signer is checked without the transparency log, a keyless signer only against the
trusted root (built in, pinned by SHA-256, or `control-plane.signatures.trustedRoot`), and every
cosign call goes through its own loopback proxy, which refuses the Sigstore hosts and those that the
trusted root names. Other hosts pass, because many registries redirect blobs to another host (GHCR
to `pkg-containers.githubusercontent.com`; "Air-gapped mode" lists the egress rules). It tunnels
HTTPS only, so a plain-HTTP registry must serve its blobs itself. A host that the proxy refuses or
cannot reach makes the check `failed`, never "No signature found". cosign also says "no signatures
found" when the registry fails its read of the referrers or of a bundle, so the control plane reads
the referrers itself before it records "No signature found": a failed read, or a listed Sigstore
bundle that cosign did not read, makes the check `failed`. A keyless signature needs its
certificate chain, timestamp and log entry in the signature itself. The built-in root is not
refreshed online; replace it with the value when Sigstore rotates its keys.

## Signed ledger checkpoints

Every `control-plane.evidence.checkpointInterval` (default `24h`), and at start when none exists or
one is overdue, the control plane signs a checkpoint of the evidence ledger: a statement of the chain head (its
`seq`, `id` and hash), the entry count and the covered time range. It appends the statement and its
Sigstore bundle to the ledger as `ledger.checkpoint_signed`, then writes both to the object store
under `ledger/checkpoints/<made_at>.json` and `<made_at>.json.sigstore.json`, never replacing an
object there. An external object store must refuse a PUT with `If-None-Match: *` on an existing key
(status 412) and must allow a list of that prefix; the bundled SeaweedFS does both. `GET /api/v1/evidence/verification` checks every checkpoint signature against the
mounted key and `control-plane.signing.previousPublicKeys`, never against a key that the database
holds, and requires the ledger to hold the head of the newest checkpoint in the object store. It
names the latest checkpoint and the entries that no checkpoint covers yet. A failed attempt keeps
the previous checkpoint, shows as the health warning `checkpoint` and is retried.

The signing key comes from `<release>-signing-key`, which the chart generates at the first install
and keeps, or from `control-plane.signing.existingSecret`. The control plane mounts it read-only and
needs no Kubernetes right on Secrets. Each public key in use is appended to the ledger as
`signing.public_key_added`. The control plane loads the key once at start. Back the Secret up, or
at least its public key, with the database: without that key the earlier checkpoints do not verify.

GitOps tools that render the chart without a cluster (Argo CD, Flux with `helm template`) cannot run
`lookup`, so they would generate a new signing key on every sync: create the Secret yourself and set
`control-plane.signing.existingSecret`.

To rotate the key:

1. Add the old public key to `control-plane.signing.previousPublicKeys`. Without it the earlier
   checkpoints do not verify and the job signs nothing. Verification trusts every listed key, so do
   not list a key that another person holds.
2. Replace the Secret. For the generated Secret, delete `<release>-signing-key` and run
   `helm upgrade`: the chart keeps an existing key.
3. Restart the control plane: `kubectl --context <context> --namespace <namespace> rollout restart
   deployment/<release>-control-plane`.

Get the public key for an offline check. It is also in the `signing.public_key_added` entry.

- The generated Secret: `kubectl --context <context> --namespace <namespace> get secret
  <release>-signing-key -o jsonpath='{.data.signing-key\.pem}' | base64 -d | openssl ec -pubout >
  signing.pub`.
- An operator Secret in cosign's layout: `cosign public-key --key
  k8s://<namespace>/<existingSecret> > signing.pub`.

Verify a checkpoint offline with cosign 3 and that public key:

```sh
# The two objects of one checkpoint, copied from ledger/checkpoints/ in the bucket.
cosign verify-blob --key signing.pub \
  --bundle checkpoint.json.sigstore.json \
  --insecure-ignore-tlog=true \
  checkpoint.json
```

This proves the signature of the statement. To prove the ledger, compare the statement's `head`
(`seq`, `id`, `hash`) with that entry of the ledger.

Run `armoury ledger checkpoint` in the control-plane Pod (`kubectl exec`) for one checkpoint now.
A database restore removes the newest entries, which verification reports as a ledger that ends
before the newest checkpoint kept outside the database, and the job then signs nothing. After a real
restore, record it with `armoury ledger record-restore --reason <text>` in the Pod: it appends
`ledger.restore_recorded` with the lost checkpoint and the restored head, then signs a checkpoint.

A new database on a bucket that already holds the checkpoints of an earlier install reports that the
ledger ends before the newest checkpoint kept outside the database. Run `armoury ledger
record-restore` once, or use a new bucket. `record-restore` needs a trusted key for that checkpoint:
when the earlier install had another signing key, add its public key to
`control-plane.signing.previousPublicKeys` first. Without that key the verification answers an
error and the job signs nothing; then only a new bucket, or a bucket without the old
`ledger/checkpoints/` objects, works.

Limits: a change to entries newer than the latest checkpoint is not detected until the
next checkpoint; the `uncovered_entries` count of the verification shows how many there are.

A person who controls the database, the object store and the signing key together can rewrite the
ledger and its checkpoints; only Rekor anchoring of the checkpoints (a later release) covers that.

A person who controls the database and can delete objects in the bucket can remove the newest
entries together with their checkpoints outside the database. Credentials for the control plane
that cannot delete under `ledger/checkpoints/` (a bucket policy that denies `s3:DeleteObject`
there), or Rekor anchoring, cover that. Object lock alone does not: a delete then hides the object
from the list that the control plane reads.

## Storage health

`GET /api/v1/health` reports the size of the ledger, of all history tables and of the database
(`pg_database_size`), and warns (`status: warning`) when the database uses
`storage.headroomWarningPercent` (default 80 %) of its capacity, or when less than one month of
partitions remains.

- Bundled database: the capacity is the size of the Postgres PersistentVolumeClaim. The control
  plane may `get` that one claim (a Role and RoleBinding, and the ServiceAccount token); it has no
  other Kubernetes right. Volume size minus `pg_database_size` is an approximation: it ignores WAL
  and file-system overhead.
- External database: the capacity is `global.postgres.external.budget`. There is no default
  budget: without one the endpoint reports the sizes only, with the note
  `no budget set — headroom unknown`, and no headroom warning. The control plane gets no token.

With the egress NetworkPolicy on (air-gapped mode), the control plane cannot reach the Kubernetes
API server, so the endpoint reports the sizes only, with the note `volume size not readable`. To
read the volume, admit the API server in `networkPolicy.extraEgress`: an `ipBlock` for each address
and the port that `kubectl get endpointslices -n default kubernetes` shows (usually 6443):

```yaml
networkPolicy:
  extraEgress:
    - to:
        - ipBlock:
            cidr: 192.0.2.10/32
      ports:
        - protocol: TCP
          port: 6443
```

Most CNIs apply the policy after they translate a Service address, so the address of the
`kubernetes` Service (for example `10.96.0.1`, port 443) does not match. With Cilium an `ipBlock`
does not match an API server that runs on a cluster node: use a CiliumNetworkPolicy with
`toEntities: [kube-apiserver]` for the control-plane Pods instead.
