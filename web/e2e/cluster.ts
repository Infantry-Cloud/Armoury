// Reads cluster state for the STORY-1.2 e2e specs through `kubectl`, with an explicit target (D3).
// The specs find objects by what they do (image, command, selector), not by chart-internal names.
import { execFileSync } from 'node:child_process';

export const AGE_IMAGE = /(^|\/)apache\/age:/;
export const SEAWEEDFS_IMAGE = /(^|\/)chrislusf\/seaweedfs:/;
const CONTROL_PLANE = 'app.kubernetes.io/name=armoury-control-plane';

interface EnvSource {
	configMapKeyRef?: { name: string; key: string };
	secretKeyRef?: { name: string; key: string };
}
export interface Container {
	name: string;
	image: string;
	command?: string[];
	args?: string[];
	env?: { name: string; value?: string; valueFrom?: EnvSource }[];
	envFrom?: { prefix?: string; configMapRef?: { name: string }; secretRef?: { name: string } }[];
}
export interface PodSpec {
	containers: Container[];
	volumes?: { persistentVolumeClaim?: { claimName: string } }[];
	ephemeralContainers?: object[];
}
interface Metadata {
	name: string;
	uid: string;
	labels?: Record<string, string>;
	creationTimestamp: string;
	deletionTimestamp?: string;
}
export interface Selector {
	matchLabels?: Record<string, string>;
}
export interface Workload {
	kind: string;
	metadata: Metadata;
	spec: { replicas?: number; selector: Selector; template: { spec: PodSpec } };
	status?: { readyReplicas?: number; succeeded?: number };
}
export interface Pod {
	metadata: Metadata;
	spec: PodSpec;
	status: {
		conditions?: { type: string; status: string }[];
		ephemeralContainerStatuses?: { name: string; state: { terminated?: { exitCode: number } } }[];
	};
}

// The namespace and the kubectl flags: `mise run e2e` passes the context; `okteto test` supplies
// a kubeconfig for its own namespace. The specs never use the current kube context.
function target(): { namespace: string; flags: string[] } {
	const { ARMOURY_KUBE_CONTEXT, ARMOURY_NAMESPACE, OKTETO_NAMESPACE, KUBECONFIG } = process.env;
	if (ARMOURY_KUBE_CONTEXT && ARMOURY_NAMESPACE) {
		return {
			namespace: ARMOURY_NAMESPACE,
			flags: ['--context', ARMOURY_KUBE_CONTEXT, '--namespace', ARMOURY_NAMESPACE]
		};
	}
	if (OKTETO_NAMESPACE && KUBECONFIG && !ARMOURY_KUBE_CONTEXT) {
		return { namespace: OKTETO_NAMESPACE, flags: ['--namespace', OKTETO_NAMESPACE] };
	}
	throw new Error(
		'no explicit cluster target: set ARMOURY_KUBE_CONTEXT and ARMOURY_NAMESPACE (mise run e2e), or run inside okteto test'
	);
}

export const namespace = (): string => target().namespace;

export function kubectl(args: string[], input?: string): string {
	// NOTE: flags first: after `exec <pod> --` they would be arguments of the remote command.
	return execFileSync('kubectl', [...target().flags, ...args], {
		encoding: 'utf8',
		input,
		maxBuffer: 64 << 20,
		timeout: 120_000
	});
}

export function list<T>(resource: string, selector?: string): T[] {
	const args = ['get', resource, '-o', 'json', ...(selector ? ['-l', selector] : [])];
	return (JSON.parse(kubectl(args)) as { items: T[] }).items;
}

function only<T>(items: T[], what: string): T {
	if (items.length !== 1) throw new Error(`expected exactly one ${what}, found ${items.length}`);
	return items[0];
}

// Destructive specs run only where `ci:e2e` deploys: its own namespace or the pull request preview.
export function requireDisposableNamespace(): void {
	if (!/^(armoury-ci-[a-z0-9-]+|pr-[0-9]+)$/.test(namespace())) {
		throw new Error(
			`refusing to change Pods in namespace ${namespace()}: not armoury-ci-* or pr-<n>`
		);
	}
}

export const controlPlane = (): Workload =>
	only(list<Workload>('deployments', CONTROL_PLANE), 'control-plane Deployment');

// `okteto up` serves from a copy of the Deployment and scales the original to 0 replicas.
export const servingControlPlane = (): Workload =>
	only(
		list<Workload>('deployments', CONTROL_PLANE).filter(
			(workload) => (workload.spec.replicas ?? 1) > 0
		),
		'serving control-plane Deployment'
	);

export const statefulSet = (image: RegExp, what: string): Workload =>
	only(
		list<Workload>('statefulsets').filter((workload) =>
			workload.spec.template.spec.containers.some((container) => image.test(container.image))
		),
		`${what} StatefulSet`
	);

export const selects = (selector: Selector, labels: Record<string, string> = {}): boolean =>
	Object.entries(selector.matchLabels ?? {}).every(([key, value]) => labels[key] === value);

// The live Pods of a workload, without Pods that are terminating.
export function pods(workload: Workload): Pod[] {
	const selector = Object.entries(workload.spec.selector.matchLabels ?? {})
		.map(([key, value]) => `${key}=${value}`)
		.join(',');
	return list<Pod>('pods', selector).filter((pod) => !pod.metadata.deletionTimestamp);
}

export const isReady = (pod: Pod): boolean =>
	(pod.status.conditions ?? []).some(
		(condition) => condition.type === 'Ready' && condition.status === 'True'
	);

// The container that runs the `armoury` binary in the control-plane Deployment.
export const armouryContainer = (workload: Workload): Container =>
	only(
		workload.spec.template.spec.containers.filter(
			(container) => container.name === 'control-plane'
		),
		`container control-plane in ${workload.metadata.name}`
	);

// The environment that the chart gives a container, with ConfigMap and Secret values resolved;
// `only` limits the `env` entries that it resolves, since each kubectl call can take seconds.
export function environment(container: Container, only?: string[]): Record<string, string> {
	const data = (resource: string, name: string): Record<string, string> =>
		(
			JSON.parse(kubectl(['get', resource, name, '-o', 'json'])) as {
				data?: Record<string, string>;
			}
		).data ?? {};
	const secret = (name: string): Record<string, string> =>
		Object.fromEntries(
			Object.entries(data('secret', name)).map(([key, value]) => [
				key,
				Buffer.from(value, 'base64').toString('utf8')
			])
		);
	const values: Record<string, string> = {};
	for (const source of container.envFrom ?? []) {
		const entries = source.secretRef
			? secret(source.secretRef.name)
			: data('configmap', source.configMapRef?.name ?? '');
		for (const [key, value] of Object.entries(entries))
			values[`${source.prefix ?? ''}${key}`] = value;
	}
	for (const variable of container.env ?? []) {
		if (only && !only.includes(variable.name)) continue;
		const from = variable.valueFrom;
		if (from?.secretKeyRef)
			values[variable.name] = secret(from.secretKeyRef.name)[from.secretKeyRef.key];
		else if (from?.configMapKeyRef)
			values[variable.name] = data('configmap', from.configMapKeyRef.name)[
				from.configMapKeyRef.key
			];
		else values[variable.name] = variable.value ?? '';
	}
	return values;
}

export const SESSION_COOKIE = 'armoury_session';

type Credential = { username: string; password: string };
let credential: Credential | undefined;

// NOTE: kept for the worker: each kubectl call can take 8 s, and three of them fill a 30 s sign-in hook (DW-102).
export const bootstrapAdmin = (): Credential => (credential ??= readBootstrapAdmin());

// The bootstrap admin credential from the serving control plane, read as an operator would read it.
function readBootstrapAdmin(): Credential {
	const env = environment(armouryContainer(servingControlPlane()), [
		'ARMOURY_BOOTSTRAP_ADMIN_USERNAME',
		'ARMOURY_BOOTSTRAP_ADMIN_PASSWORD'
	]);
	const username = env.ARMOURY_BOOTSTRAP_ADMIN_USERNAME;
	const password = env.ARMOURY_BOOTSTRAP_ADMIN_PASSWORD;
	if (!username || !password)
		throw new Error('the control plane has no bootstrap admin credential');
	return { username, password };
}
