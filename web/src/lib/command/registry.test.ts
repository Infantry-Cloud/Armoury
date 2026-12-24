// Story 1.8 (ARCH25): one registry; actions come and go with their component, and every shortcut runs only a palette entry.
import { expect, test, vi } from 'vitest';
import { createKeyHandler, KEYMAP, type KeyEvent } from './keymap';
import { baseActions, createRegistry, permits, type Action } from './registry';
import { search } from './search';

const panel = (id: string): Action => ({ id, label: id, group: 'actions', run: vi.fn() });

test('register adds the actions in order and its result removes them', () => {
	const registry = createRegistry();
	const remove = registry.register([panel('list.next'), panel('list.previous')]);
	expect(registry.actions().map((item) => item.id)).toEqual(['list.next', 'list.previous']);
	remove();
	expect(registry.actions()).toEqual([]);
});

test('removing an older registration keeps a newer one of the same id', () => {
	const registry = createRegistry();
	const first = panel('list.next');
	const second = panel('list.next');
	const removeFirst = registry.register([first]);
	registry.register([second]);
	removeFirst();
	expect(registry.get('list.next')).toBe(second);
});

test('the base actions go to the seven surfaces and open the theme and shortcuts pages', () => {
	const go = vi.fn();
	const show = vi.fn();
	const actions = baseActions(go, show);
	expect(actions.map((item) => item.label)).toEqual([
		'Go to Home',
		'Go to Software',
		'Go to Findings',
		'Go to Exposure',
		'Go to Reports',
		'Go to Settings',
		'Go to Help',
		'Switch theme…',
		'Keyboard shortcuts'
	]);
	actions.forEach((item) => item.run());
	expect(go.mock.calls.flat()).toEqual([
		'/',
		'/software',
		'/findings',
		'/exposure',
		'/reports',
		'/settings',
		'/help'
	]);
	expect(show.mock.calls.flat()).toEqual(['theme', 'shortcuts']);
});

/** A key event for `key` outside any text field. */
const press = (key: string, modifiers: Partial<KeyEvent> = {}): KeyEvent => ({
	key,
	code: '',
	metaKey: false,
	ctrlKey: false,
	altKey: false,
	shiftKey: false,
	repeat: false,
	isComposing: false,
	target: null,
	preventDefault: () => {},
	...modifiers
});

/** The keys of a binding as key events: `⌘` holds Meta for the next cap. */
function events(keys: string[]): KeyEvent[] {
	if (keys[0] === '⌘') return [press(keys[1] === '↵' ? 'Enter' : keys[1], { metaKey: true })];
	if (keys[0] === 'Esc') return [press('Escape')];
	return keys.map((key) => press(key));
}

test('every shortcut runs only a registered action, and the palette lists each one it runs', () => {
	const registry = createRegistry();
	registry.register(baseActions(vi.fn(), vi.fn()));
	registry.register([panel('list.next'), panel('list.previous')]);
	const listed = new Set(
		search(registry.actions(), '').flatMap((group) => group.items.map((item) => item.id))
	);
	const ran: string[] = [];
	const handler = createKeyHandler({
		has: (id) => registry.get(id) !== undefined,
		run: (id) => ran.push(id),
		togglePalette: () => {},
		paletteOpen: () => false,
		singleKeys: () => true,
		onWindow: () => {}
	});
	for (const binding of KEYMAP) {
		ran.length = 0;
		events(binding.keys).forEach((event) => handler.keydown(event));
		const registered = binding.action !== undefined && registry.get(binding.action) !== undefined;
		expect(ran, binding.label).toEqual(registered ? [binding.action] : []);
		for (const id of ran) expect(listed.has(id), id).toBe(true);
	}
	// The keys whose surfaces arrive later do nothing until those surfaces register them.
	expect(
		KEYMAP.filter((binding) => binding.action && !registry.get(binding.action)).map(
			(binding) => binding.action
		)
	).toEqual(['list.search', 'review.save-next', 'view.export']);
	handler.dispose();
});

test('an action or key needs its role and above; one without a role is for everyone (DW-62)', () => {
	expect(permits('auditor', undefined)).toBe(true);
	expect(permits('auditor', 'analyst')).toBe(false);
	expect(permits('analyst', 'analyst')).toBe(true);
	expect(permits('admin', 'analyst')).toBe(true);
	expect(permits(undefined, 'analyst')).toBe(false);
	const saveNext = KEYMAP.find((binding) => binding.action === 'review.save-next');
	expect(saveNext?.role).toBe('analyst');
});
