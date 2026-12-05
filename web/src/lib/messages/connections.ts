// The message catalogue, Settings → Connections part (UX-DR33): registry connections, their status and failure codes (DW-64).
import type { components } from '$lib/api/schema';

type Schemas = components['schemas'];

/** Settings → Connections. */
export const connections = {
	summary: 'Container registries that Armoury reads its software from.',
	readOnly: 'Read only. An admin adds, changes and deletes connections.',
	none: 'No registries are connected yet.',
	add: 'Add a registry',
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
	imagesFound: 'Images found',
	lastError: 'Last error',
	never: 'Never',
	saveFailed: 'The connection test failed, so nothing was saved.',
	connectRegistry: 'Connect a registry'
} as const;

export const CONNECTION_STATUSES: Record<Schemas['ConnectionStatus'], string> = {
	pending: 'Waiting for its first check',
	ok: 'Connected',
	failing: 'Failing, retrying on its own'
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
		'Armoury cannot reach the registry. Check the URL, and in air-gapped mode that the egress policy admits it.',
	unauthorized:
		'The registry refused the credentials. Check them, and that they may read the repositories.',
	no_catalog: 'The registry does not list its repositories.',
	not_found: 'The registry has no such repository.',
	provider_error: 'The registry or its provider answered with an error. Armoury tries again.',
	credentials_unreadable:
		'The stored credentials cannot be opened with the current master key. Enter them again.',
	invalid_response: 'The registry answered in a way that Armoury does not understand.'
};

/** The no-catalogue advice: the failure and the mode to choose instead. */
export const useModeInstead = (mode: Schemas['DiscoveryMode']): string =>
	`${CONNECTION_FAILURES.no_catalog} Choose ${DISCOVERY_MODES[mode]} instead.`;

/** The number of images found under a connection. */
export const imagesFound = (count: number): string => (count === 1 ? '1 image' : `${count} images`);
