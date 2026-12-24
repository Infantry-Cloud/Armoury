// Story 1.9 (UX-DR36, DESIGN.md Accent and selection): each lime job holds only where DESIGN.md puts it, and the view count sees lime fills only.
import { expect, test } from 'vitest';
import { limeFills, limeJob } from './lime';

// NOTE: every sample is joined at run time, so this file itself passes the scan.
const j = (...parts: string[]) => parts.join('');
const LIME = j('li', 'me');

test.each([
	['routes/x/+page.svelte', j('bg-pri', 'mary'), '', 'the one primary action'],
	['routes/x/+page.svelte', j('hover:bg-', LIME, '-hover'), '', 'the one primary action'],
	[
		'lib/design/Sidebar.svelte',
		j('bg-', LIME),
		'',
		'the active nav item, the Findings badge and the logo'
	],
	[
		'lib/design/Sidebar.svelte',
		j('fill-', LIME),
		'',
		'the active nav item, the Findings badge and the logo'
	],
	[
		'routes/x/+page.svelte',
		j('focus-visible:outline-', LIME),
		'bg-forest text-on-forest',
		'focus ring on ink or forest'
	],
	[
		'lib/design/Sidebar.svelte',
		j('[&_*:focus-visible]:outline-', LIME),
		'flex bg-ink',
		'focus ring on ink or forest'
	],
	['routes/x/+page.svelte', j('selection:bg-', LIME), '', 'text selection'],
	[
		'lib/exposure/ExposureMap.svelte',
		j('fill-', LIME),
		'',
		'the selected map node and its centre dot'
	],
	['lib/design/AllClear.svelte', j('bg-', LIME, '-wash'), '', 'the all-clear tints']
])('in %s, %s does its job', (file, token, classes, job) => {
	expect(limeJob(file, token, classes)).toBe(job);
});

test.each([
	['routes/x/+page.svelte', j('bg-', LIME), ''],
	['lib/design/SidebarBadge.svelte', j('bg-', LIME), ''],
	['routes/x/+page.svelte', j('focus-visible:outline-', LIME), 'bg-canvas bg-forest-wash'],
	['lib/design/Sidebar.svelte', j('bg-', LIME, '-wash'), ''],
	['routes/x/+page.svelte', j('bg-pri', 'mary/50'), ''],
	['lib/design/AllClear.svelte', j('bg-', LIME), '']
])('in %s, %s does no job', (file, token, classes) => {
	expect(limeJob(file, token, classes)).toBeUndefined();
});

test('limeFills counts each element with a lime fill once, never a variant or a foreground', () => {
	const html = j(
		'<a class="flex bg-',
		LIME,
		' text-ink">Home</a><button class="bg-pri',
		'mary text-primary-foreground hover:bg-',
		LIME,
		'-hover bg-',
		LIME,
		'">Save</button><p class="text-pri',
		'mary-foreground hover:bg-',
		LIME,
		' bg-',
		LIME,
		'-wash">x</p>'
	);
	expect(limeFills(html)).toBe(2);
	expect(limeFills('<p class="bg-canvas">x</p>')).toBe(0);
});
