// Story 2.3 chart render tests: SBOM workers, the Syft scratch volume and the control-plane limits (AC 4).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { armouryContainer, controlPlane, environment, podSpec, render } from './chart-render.mjs';

test('sbom workers, scratch volume and limits', () => {
	const { docs } = render();
	const plane = controlPlane(docs);
	const container = armouryContainer(plane);

	// Default: no worker setting, so the binary takes the CPU limit (2), at least 2.
	assert.equal(environment(docs, container).has('ARMOURY_SBOM_WORKERS'), false);
	assert.equal(container.resources.limits.cpu, '2');
	assert.equal(container.resources.limits.memory, '3Gi');

	// Syft writes only to the /tmp emptyDir; the root file system stays read-only.
	assert.equal(container.securityContext.readOnlyRootFilesystem, true);
	const mount = container.volumeMounts.find((each) => each.mountPath === '/tmp');
	assert.ok(mount, 'the container mounts a volume at /tmp');
	const volume = podSpec(plane).volumes.find((each) => each.name === mount.name);
	assert.deepEqual(volume.emptyDir, { sizeLimit: '20Gi' });

	const set = render('--set', 'control-plane.sbom.workers=6', '--set', 'control-plane.sbom.scratchSizeLimit=50Gi');
	const changed = controlPlane(set.docs);
	assert.equal(environment(set.docs, armouryContainer(changed)).get('ARMOURY_SBOM_WORKERS'), '6');
	assert.deepEqual(podSpec(changed).volumes.find((each) => each.name === mount.name).emptyDir, { sizeLimit: '50Gi' });

	// 0 reaches the binary, which refuses it at start instead of taking the default.
	const zero = render('--set', 'control-plane.sbom.workers=0');
	assert.equal(environment(zero.docs, armouryContainer(controlPlane(zero.docs))).get('ARMOURY_SBOM_WORKERS'), '0');
});
