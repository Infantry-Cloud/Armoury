// Stories 2.3 to 2.5 chart render tests: SBOM and scan workers, the Syft timeout and scratch volume, the
// control-plane limits, the Grype DB volume, the re-enumeration interval and the Postgres probe timeout (DW-111).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AGE_IMAGE, armouryContainer, controlPlane, environment, only, podSpec, render, statefulSet } from './chart-render.mjs';

test('sbom workers, scratch volume and limits', () => {
	const { docs } = render();
	const plane = controlPlane(docs);
	const container = armouryContainer(plane);

	// Default: no worker setting, so the binary takes the CPU limit (4), at least 2.
	assert.equal(environment(docs, container).has('ARMOURY_SBOM_WORKERS'), false);
	assert.equal(container.resources.limits.cpu, '4');
	assert.equal(container.resources.limits.memory, '5Gi');
	// Two Grype DBs and a staging import; without a request a full node evicts this Pod first (DW-202).
	assert.equal(container.resources.requests['ephemeral-storage'], '12Gi');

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

test('the scan workers are the binary default unless they are set (DW-181)', () => {
	const { docs } = render();
	assert.equal(environment(docs, armouryContainer(controlPlane(docs))).has('ARMOURY_SCAN_WORKERS'), false);

	const set = render('--set', 'control-plane.scan.workers=8');
	assert.equal(environment(set.docs, armouryContainer(controlPlane(set.docs))).get('ARMOURY_SCAN_WORKERS'), '8');

	// 0 reaches the binary, which refuses it at start instead of taking the default.
	const zero = render('--set', 'control-plane.scan.workers=0');
	assert.equal(environment(zero.docs, armouryContainer(controlPlane(zero.docs))).get('ARMOURY_SCAN_WORKERS'), '0');
});

test('the Syft timeout is the binary default unless it is set', () => {
	const { docs } = render();
	assert.equal(environment(docs, armouryContainer(controlPlane(docs))).has('ARMOURY_SBOM_TIMEOUT'), false);

	const set = render('--set', 'control-plane.sbom.timeout=45m');
	assert.equal(environment(set.docs, armouryContainer(controlPlane(set.docs))).get('ARMOURY_SBOM_TIMEOUT'), '45m');

	// 0 reaches the binary, which refuses it at start instead of taking the default.
	const zero = render('--set', 'control-plane.sbom.timeout=0');
	assert.equal(environment(zero.docs, armouryContainer(controlPlane(zero.docs))).get('ARMOURY_SBOM_TIMEOUT'), '0');
});

test('the Grype DB lives in the feeds emptyDir', () => {
	const { docs } = render();
	const plane = controlPlane(docs);
	const container = armouryContainer(plane);
	// The binary's default ARMOURY_FEEDS_DIR; a Pod restart downloads the newest DB again (Story 4.6).
	assert.equal(environment(docs, container).has('ARMOURY_FEEDS_DIR'), false);
	const mount = container.volumeMounts.find((each) => each.mountPath === '/var/lib/armoury/feeds');
	assert.ok(mount, 'the container mounts a volume at /var/lib/armoury/feeds');
	const volume = podSpec(plane).volumes.find((each) => each.name === mount.name);
	// Two DB versions and a staging import (Story 4.1).
	assert.deepEqual(volume.emptyDir, { sizeLimit: '14Gi' });

	const set = render('--set', 'control-plane.feeds.sizeLimit=20Gi');
	assert.deepEqual(podSpec(controlPlane(set.docs)).volumes.find((each) => each.name === mount.name).emptyDir, { sizeLimit: '20Gi' });
});

test('the Grype DB listing is checked at the update interval', () => {
	const { docs } = render();
	assert.equal(environment(docs, armouryContainer(controlPlane(docs))).get('ARMOURY_FEEDS_UPDATE_INTERVAL'), '6h');

	const set = render('--set', 'control-plane.feeds.updateInterval=30m');
	assert.equal(environment(set.docs, armouryContainer(controlPlane(set.docs))).get('ARMOURY_FEEDS_UPDATE_INTERVAL'), '30m');

	// 0 reaches the binary, which refuses it at start instead of taking the default.
	const zero = render('--set', 'control-plane.feeds.updateInterval=0');
	assert.equal(environment(zero.docs, armouryContainer(controlPlane(zero.docs))).get('ARMOURY_FEEDS_UPDATE_INTERVAL'), '0');
});

test('KEV and EPSS are fetched at the enrichment interval', () => {
	const { docs } = render();
	assert.equal(environment(docs, armouryContainer(controlPlane(docs))).get('ARMOURY_ENRICHMENT_UPDATE_INTERVAL'), '6h');

	const set = render('--set', 'control-plane.enrichment.updateInterval=30m');
	assert.equal(environment(set.docs, armouryContainer(controlPlane(set.docs))).get('ARMOURY_ENRICHMENT_UPDATE_INTERVAL'), '30m');
});

test('the OSV mode is a Helm value', () => {
	// Story 4.12: `ids` is the default, so an upgrade with the value unset sends no package name.
	const { docs } = render();
	const defaults = environment(docs, armouryContainer(controlPlane(docs)));
	assert.equal(defaults.get('ARMOURY_OSV_MODE'), 'ids');
	assert.equal(defaults.get('ARMOURY_OSV_EXCLUDE'), '[]');

	const set = render('--set', 'control-plane.enrichment.osv.mode=full');
	assert.equal(environment(set.docs, armouryContainer(controlPlane(set.docs))).get('ARMOURY_OSV_MODE'), 'full');

	const fleet = render(
		'--set', 'control-plane.enrichment.osv.mode=fleet',
		'--set-json', 'control-plane.enrichment.osv.exclude=["pkg:npm/@acme/","pkg:golang/git.corp.internal/"]',
	);
	const opted = environment(fleet.docs, armouryContainer(controlPlane(fleet.docs)));
	assert.equal(opted.get('ARMOURY_OSV_MODE'), 'fleet');
	assert.deepEqual(JSON.parse(opted.get('ARMOURY_OSV_EXCLUDE')), ['pkg:npm/@acme/', 'pkg:golang/git.corp.internal/']);
});

test('every connection is enumerated again at the interval', () => {
	const { docs } = render();
	assert.equal(environment(docs, armouryContainer(controlPlane(docs))).get('ARMOURY_REENUMERATE_INTERVAL'), '15m');

	const set = render('--set', 'control-plane.enumeration.interval=1h');
	assert.equal(environment(set.docs, armouryContainer(controlPlane(set.docs))).get('ARMOURY_REENUMERATE_INTERVAL'), '1h');

	// 0 reaches the binary, which refuses it at start instead of taking the default.
	const zero = render('--set', 'control-plane.enumeration.interval=0');
	assert.equal(environment(zero.docs, armouryContainer(controlPlane(zero.docs))).get('ARMOURY_REENUMERATE_INTERVAL'), '0');
});

test('the bundled Postgres probes allow 5 s, so a busy node does not restart the database', () => {
	const { docs } = render();
	const postgres = statefulSet(docs, AGE_IMAGE, 'Postgres');
	const container = only(podSpec(postgres).containers, 'Postgres container');
	assert.equal(container.readinessProbe.timeoutSeconds, 5);
	assert.equal(container.livenessProbe.timeoutSeconds, 5);
});
