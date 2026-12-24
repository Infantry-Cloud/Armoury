// The message catalogue, Settings → Connections part (UX-DR33): registry and package feed connections, their status and failure codes (DW-64).
import type { components } from '$lib/api/schema';

type Schemas = components['schemas'];

/** Settings → Connections. */
export const connections = {
	summary: 'Container registries and package feeds that Armoury reads its software from.',
	readOnly: 'Read only. An admin adds, changes and deletes connections.',
	none: 'No registries or package feeds are connected yet.',
	add: 'Add a connection',
	kind: 'Connection type',
	edit: 'Edit',
	delete: 'Delete',
	confirmDelete: 'Delete this connection? Its software stays, without a connection.',
	keep: 'Keep it',
	test: 'Test connection',
	save: 'Save',
	cancel: 'Cancel',
	url: 'Registry URL',
	urlHint:
		'For example https://registry.example.com, https://europe-docker.pkg.dev/project/repository or https://docker.io/namespace.',
	indexUrl: 'Index URL',
	airGappedUrlHint: 'Air-gapped mode: enter the address of your internal mirror.',
	packages: 'Packages',
	authType: 'Sign-in',
	discoveryMode: 'How to find repositories',
	repositories: 'Repositories',
	repositoriesHint: 'One per line. End a name with / to take every repository under it.',
	username: 'User name',
	password: 'Password or access token',
	accessKeyId: 'Access key ID',
	secretAccessKey: 'Secret access key',
	serviceAccountKey: 'Service-account key (JSON)',
	keepCredentials: 'Leave the credentials empty to keep the stored ones.',
	testPassed: 'The test passed.',
	status: 'Status',
	lastSuccess: 'Last success',
	nextRetry: 'Next retry',
	retryingNow: 'Retrying now',
	// NOTE: OCI artifacts such as signatures and Helm charts are not images (DW-103).
	softwareFound: 'Software found',
	versionsFound: 'Versions found',
	lastError: 'Last error',
	never: 'Never',
	saveFailed: 'The connection test failed, so nothing was saved.',
	connectRegistry: 'Connect a registry'
} as const;

/** Settings → Connections, the cluster agents (Story 3.1). */
export const clusters = {
	title: 'Cluster agents',
	summary:
		'Each cluster’s agent enrols one time with a single-use token, then connects on its own and reports what runs.',
	readOnly: 'Read only. An admin adds clusters, creates their tokens and revokes them.',
	none: 'No cluster is added yet.',
	add: 'Add a cluster',
	name: 'Cluster name',
	nameHint: 'For example prod-eu-west. Each cluster has its own name.',
	save: 'Add',
	cancel: 'Cancel',
	newToken: 'New token',
	revoke: 'Revoke',
	confirmRevoke:
		'Revoke this cluster? Its agent is refused at once. The cluster and its data stay, and a new token enrols it again.',
	keep: 'Keep it',
	tokenTitle: 'Enrolment token',
	tokenOnce: 'Shown one time: copy the command now. Armoury keeps only the token’s hash.'
} as const;

/** The agent install block (Story 3.2, UX-DR28): the trust text and the rules come before the command. */
export const agentInstall = {
	trust:
		'Read-only on your workloads: list and watch only, never cluster-admin. It writes one Secret of its own.',
	rules: 'The exact rules it gets in your cluster:',
	command: 'Install it with Helm, in the cluster:',
	commandBlock: 'The install command',
	copy: 'Copy the install command',
	start: 'Install a cluster agent',
	addressPlaceholder: '<agent-port-address>',
	noAddress:
		'Armoury does not know the address that agents dial. Put the agent port’s host:port in place of <agent-port-address>, or set the Helm value control-plane.agentPort.address.',
	// DW-127: an agent in another cluster cannot resolve a `.svc` name.
	inClusterOnly:
		'This address works only inside the control plane’s cluster. For an agent in another cluster, set the Helm value control-plane.agentPort.address, or enable the agent port’s Ingress.'
} as const;

/** Where a rule reaches: a ClusterRole reads every namespace, a Role only the agent's own. */
const RULE_SCOPES = { cluster: 'in every namespace', namespace: 'in its own namespace' } as const;

/** One rule of the agent as it reads: "list, watch on apps/replicasets in every namespace". */
export const ruleLine = (
	verbs: string[],
	resource: string,
	scope: keyof typeof RULE_SCOPES,
	names: string[] = []
): string =>
	`${verbs.join(', ')} on ${resource}${names.length > 0 ? ` named ${names.join(', ')}` : ''} ${RULE_SCOPES[scope]}`;

export const CLUSTER_STATES: Record<Schemas['ClusterState'], string> = {
	pending: 'Waiting for its agent to enrol',
	enrolled: 'Enrolled',
	revoked: 'Revoked'
};

/** A revoked cluster's state with its revocation time. */
export const revokedAt = (when: string): string => `Revoked ${when}`;

/** An enrolled cluster's connection (Story 3.3): its last heartbeat is recent, or since when it is quiet. */
export const reporting = 'Reporting';
export const staleSince = (when: string): string => `Stale since ${when}`;
export const disconnectedSince = (when: string): string => `Disconnected since ${when}`;
export const noHeartbeatYet = 'Disconnected: no heartbeat yet';

/** How an enrolled cluster's last heartbeat arrived (Story 3.4). */
export const TRANSPORTS: Record<Schemas['AgentTransport'], string> = {
	grpc: 'Transport: gRPC stream',
	long_poll: 'Transport: HTTPS long-poll'
};

/** Over the token: the cluster that it enrols. */
export const tokenFor = (cluster: string): string => `Enrolment token for ${cluster}`;

/** Under the token: until when it works. */
export const tokenValidUntil = (when: string): string => `Valid until ${when}, for one enrolment.`;

export const CONNECTION_STATUSES: Record<Schemas['ConnectionStatus'], string> = {
	pending: 'Waiting for its first check',
	ok: 'Connected',
	failing: 'Failing, retrying on its own'
};

export const CONNECTION_KINDS: Record<Schemas['ConnectionKind'], string> = {
	registry: 'Container registry',
	npm: 'npm package feed',
	pypi: 'PyPI package feed',
	maven: 'Maven repository',
	cargo: 'Cargo registry',
	go: 'Go module proxy'
};

type FeedKind = Exclude<Schemas['ConnectionKind'], 'registry'>;

/** What a feed's URL is, under the URL field. */
export const FEED_URL_HINTS: Record<FeedKind, string> = {
	npm: 'The npm registry, or a mirror of it, for example https://nexus.example.com/repository/npm.',
	pypi: 'The simple index that pip uses as its index URL, for example https://pypi.org/simple.',
	maven: 'The repository root, for example https://repo1.maven.org/maven2.',
	cargo: 'The sparse index root, where its config.json is, for example https://index.crates.io.',
	go: 'The module proxy that GOPROXY names, for example https://proxy.golang.org.'
};

/** What a feed's package list takes, under the list. */
export const FEED_PACKAGE_HINTS: Record<FeedKind, string> = {
	npm: 'One per line: a package name, or a scope such as @team/ to take every package in it.',
	pypi: 'One project name per line.',
	maven:
		'One per line: groupId:artifactId, or a groupId alone to take everything the repository lists in that group.',
	cargo: 'One crate name per line.',
	go: 'One module path per line, such as golang.org/x/text; a path takes only that module.'
};

export const AUTH_TYPES: Record<Schemas['AuthType'], string> = {
	anonymous: 'No credentials (public)',
	basic: 'User name and password or token',
	aws: 'AWS access key (Amazon ECR)',
	google: 'Google service-account key (Google Cloud)'
};

export const DISCOVERY_MODES: Record<Schemas['DiscoveryMode'], string> = {
	catalog: 'Registry catalogue',
	provider: 'Provider API (Amazon ECR, Google Cloud, Docker Hub)',
	repository_list: 'Repository list'
};

/** What each failure code means for the person who fixes it. */
export const CONNECTION_FAILURES: Record<Schemas['FailureCode'], string> = {
	unreachable:
		'Armoury cannot reach the registry or feed. Check the URL, and in air-gapped mode that the egress policy admits it.',
	unauthorized:
		'The registry or feed refused the credentials. Check them, and that they may read the repositories or packages.',
	no_catalog:
		'The registry does not list its repositories, or the feed cannot search a scope or list a group.',
	not_found: 'The registry or feed has no such repository or package.',
	provider_error: 'The registry, feed or provider answered with an error. Armoury tries again.',
	credentials_unreadable:
		'The stored credentials cannot be opened with the current master key. Enter them again.',
	invalid_response: 'The registry or feed answered in a way that Armoury does not understand.'
};

/** The no-catalogue advice: the failure and the mode to choose instead. */
export const useModeInstead = (mode: Schemas['DiscoveryMode']): string =>
	`${CONNECTION_FAILURES.no_catalog} Choose ${DISCOVERY_MODES[mode]} instead.`;

/** The software (images and other OCI artifacts) found under a registry connection. */
export const softwareFound = (count: number): string =>
	count === 1 ? '1 piece of software' : `${count.toLocaleString('en-GB')} pieces of software`;

/** The number of package versions found under a feed. */
export const versionsFound = (count: number): string =>
	count === 1 ? '1 version' : `${count} versions`;
