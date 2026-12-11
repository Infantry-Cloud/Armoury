// Shared helpers of the chart render tests: `helm template` output as documents, and finders that
// select objects by what they do (image, hook, selector, reference), not by chart-internal names.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

export const REPO = fileURLToPath(new URL('../..', import.meta.url));
export const CHART = 'charts/armoury';
export const EXTERNAL_VALUES = `${CHART}/ci/external-values.yaml`;
// The chart requires images by digest; a probe digest lets the render run without a build.
const PROBE = `sha256:${'0'.repeat(64)}`;
export const CONTROL_PLANE_IMAGE = `registry.invalid/armoury-control-plane@${PROBE}`;
export const AGENT_IMAGE = `registry.invalid/armoury-agent@${PROBE}`;
export const IMAGES = ['--set', `control-plane.image.ref=${CONTROL_PLANE_IMAGE}`, '--set', `agent.image.ref=${AGENT_IMAGE}`];
// Any tag: Renovate bumps the tag in values.yaml; the tests require the digest pin, not a version.
export const AGE_IMAGE = /(^|\/)apache\/age:[^@\s]+@sha256:[0-9a-f]{64}$/;
export const SEAWEEDFS_IMAGE = /(^|\/)chrislusf\/seaweedfs:[^@\s]+@sha256:[0-9a-f]{64}$/;

export function tool(command, args, input) {
	const result = spawnSync(command, args, { cwd: REPO, encoding: 'utf8', input, maxBuffer: 64 << 20, timeout: 60_000 });
	assert.equal(result.status, 0, `${command} ${args.join(' ')} failed: ${result.error?.message ?? result.stderr}`);
	return result.stdout;
}

// `helm template` output: the YAML text (with its `# Source:` lines) and the parsed documents.
export function render(...args) {
	const yaml = tool('helm', ['template', 'armoury', CHART, '--namespace', 'armoury', ...IMAGES, ...args]);
	const docs = JSON.parse(tool('yq', ['ea', '-o=json', '[.]', '-'], yaml)).filter(Boolean);
	return { yaml, docs };
}

export function only(items, what) {
	assert.equal(items.length, 1, `expected exactly one ${what}, found ${items.length}`);
	return items[0];
}

export const ofKind = (docs, kind) => docs.filter((doc) => doc.kind === kind);
// The Pod template of a workload, also the one inside a CronJob.
const podTemplate = (workload) => workload.spec.jobTemplate?.spec.template ?? workload.spec.template;
export const podSpec = (workload) => podTemplate(workload).spec;
export const podLabels = (workload) => podTemplate(workload).metadata?.labels ?? {};
export const containers = (spec) => [...(spec.initContainers ?? []), ...spec.containers];
export const selects = (selector, labels) => Object.entries(selector?.matchLabels ?? {}).every(([key, value]) => labels[key] === value);

const runs = (image) => (workload) => containers(podSpec(workload)).some((container) => (image instanceof RegExp ? image.test(container.image) : container.image === image));
export const controlPlane = (docs) => only(ofKind(docs, 'Deployment').filter(runs(CONTROL_PLANE_IMAGE)), 'control-plane Deployment');
export const agent = (docs) => only(ofKind(docs, 'Deployment').filter(runs(AGENT_IMAGE)), 'agent Deployment');
export const migrationJob = (docs) => only(ofKind(docs, 'Job').filter((doc) => doc.metadata.annotations?.['helm.sh/hook']), 'migration hook Job');
export const statefulSet = (docs, image, what) => only(ofKind(docs, 'StatefulSet').filter(runs(image)), `${what} StatefulSet`);
// The container that runs the `armoury` binary, in the Deployment, the Job and the CronJob (same image).
export const armouryContainer = (workload) => only(podSpec(workload).containers.filter((container) => container.image === CONTROL_PLANE_IMAGE), `armoury container in ${workload.kind}`);

// Every Secret that a Pod spec reads, through an environment variable or a volume.
export function secretNames(spec) {
	const names = new Set();
	for (const container of containers(spec)) {
		for (const variable of container.env ?? []) if (variable.valueFrom?.secretKeyRef) names.add(variable.valueFrom.secretKeyRef.name);
		for (const source of container.envFrom ?? []) if (source.secretRef) names.add(source.secretRef.name);
	}
	for (const volume of spec.volumes ?? []) {
		if (volume.secret) names.add(volume.secret.secretName);
		for (const source of volume.projected?.sources ?? []) if (source.secret) names.add(source.secret.name);
	}
	return names;
}

// The environment of a container: a literal value, or `secret:<name>` for a value from a Secret.
export function environment(docs, container) {
	const configMap = (name) => only(ofKind(docs, 'ConfigMap').filter((doc) => doc.metadata.name === name), `ConfigMap ${name}`).data ?? {};
	const values = new Map();
	for (const source of container.envFrom ?? []) {
		if (source.secretRef) continue;
		for (const [key, value] of Object.entries(configMap(source.configMapRef.name))) values.set(`${source.prefix ?? ''}${key}`, value);
	}
	for (const variable of container.env ?? []) {
		const from = variable.valueFrom;
		if (from?.secretKeyRef) values.set(variable.name, `secret:${from.secretKeyRef.name}`);
		else if (from?.configMapKeyRef) values.set(variable.name, configMap(from.configMapKeyRef.name)[from.configMapKeyRef.key]);
		else values.set(variable.name, variable.value);
	}
	return values;
}

export const ports = (rule) => (rule.ports ?? []).map((port) => `${port.protocol ?? 'TCP'}/${port.port}`).sort();
