// Story 1.7 (UX-DR35): the Settings load marks an item open on every path below /settings; the a11y spec checks every panel.
import { readdirSync } from 'node:fs';
import { expect, test } from 'vitest';
import { SAMPLES } from '../../../../e2e/routes';
import { load } from './+layout';
import { PANELS, stepPanel } from './panels';

const loaded = (path: string) =>
	(load as unknown as (event: { url: URL }) => { panel: string | null; open: boolean })({
		url: new URL(path, 'http://armoury.test')
	});

test.each([
	['/settings', { panel: null, open: false }],
	['/settings/', { panel: null, open: false }],
	['/settings/access', { panel: 'access', open: true }],
	['/settings/nope', { panel: null, open: true }]
])('%s loads %o', (path, expected) => {
	expect(loaded(path)).toEqual(expected);
});

test('the a11y spec samples every panel that has no folder of its own', () => {
	const folders = readdirSync(new URL('./', import.meta.url), { withFileTypes: true })
		.filter((entry) => entry.isDirectory() && !entry.name.startsWith('['))
		.map((entry) => entry.name);
	const checked = [...SAMPLES.panel, ...folders];
	expect(new Set(checked)).toEqual(new Set(PANELS.map((panel) => panel.slug)));
});

test('J and K step through the panels in list order and stop at either end', () => {
	expect(stepPanel('access', 1)?.slug).toBe('signals');
	expect(stepPanel('access', -1)?.slug).toBe('policy');
	expect(stepPanel('connections', -1)).toBeNull();
	expect(stepPanel('personal', 1)).toBeNull();
	expect(stepPanel(null, 1)?.slug).toBe('connections');
	expect(stepPanel(null, -1)).toBeNull();
});
