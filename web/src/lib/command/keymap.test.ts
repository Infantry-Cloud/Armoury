// Story 1.8 (UX-DR7, WCAG 2.1.4): the fixed keymap, the single-key guard and the 1.5 s `g` window.
import { render } from 'svelte/server';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { text } from '$lib/design/rendered';
import KeyboardMap from './KeyboardMap.svelte';
import { createKeyHandler, isEditable, KEYMAP, SECTIONS, type KeyEvent } from './keymap';

const press = (
	key: string,
	modifiers: Partial<KeyEvent> = {}
): KeyEvent & { prevented: boolean } => {
	const event = {
		key,
		code: '',
		metaKey: false,
		ctrlKey: false,
		altKey: false,
		shiftKey: false,
		repeat: false,
		isComposing: false,
		target: null,
		prevented: false,
		preventDefault: () => {
			event.prevented = true;
		},
		...modifiers
	};
	return event;
};
// A stand-in for a DOM element matched by one simple selector: `closest` honours the selector list it is given.
const element = (matches: string) =>
	({
		isContentEditable: false,
		closest: (selector: string) =>
			selector.split(',').some((part) => part.trim() === matches) ? {} : null
	}) as unknown as EventTarget;
const field = element('input:not([type="radio"])');

test('the map lists the seven g letters, the list keys and the actions, in three sections', () => {
	expect(SECTIONS.map((item) => item.label)).toEqual(['Go to', 'Lists', 'Actions']);
	const rows = KEYMAP.map(
		(binding) => `${binding.section} ${binding.keys.join(' ')} ${binding.label}`
	);
	expect(rows).toEqual([
		'go g h Home',
		'go g s Software',
		'go g f Findings',
		'go g e Exposure',
		'go g r Reports',
		'go g t Settings',
		'go g p Help',
		'lists J Next item',
		'lists K Previous item',
		'lists / Search the list',
		'actions ⌘ K Search or jump to',
		'actions ⌘ ↵ Save and next',
		'actions x Export this view',
		'actions ? Keyboard shortcuts',
		'actions Esc Close the palette'
	]);
	// No `t` or `e` single-key binding in v1.
	expect(KEYMAP.filter((binding) => ['t', 'e'].includes(binding.keys.join('')))).toEqual([]);
});

describe('the key handler', () => {
	let ran: string[];
	let toggled: number;
	let windows: boolean[];
	let open: boolean;
	let single: boolean;
	let handler: ReturnType<typeof createKeyHandler>;

	beforeEach(() => {
		vi.useFakeTimers();
		ran = [];
		toggled = 0;
		windows = [];
		open = false;
		single = true;
		handler = createKeyHandler({
			has: () => true,
			run: (id) => ran.push(id),
			togglePalette: () => (toggled += 1),
			paletteOpen: () => open,
			singleKeys: () => single,
			onWindow: (shown) => windows.push(shown)
		});
	});
	afterEach(() => {
		handler.dispose();
		vi.useRealTimers();
	});

	test('⌘K and Ctrl+K toggle the palette everywhere, also in a text field and with the switch off', () => {
		single = false;
		const meta = press('k', { metaKey: true, target: field });
		handler.keydown(meta);
		handler.keydown(press('K', { ctrlKey: true }));
		expect(toggled).toBe(2);
		expect(meta.prevented).toBe(true);
	});

	test('a held ⌘K, ⌘↵ or g acts once: auto-repeats are ignored', () => {
		handler.keydown(press('k', { metaKey: true }));
		const repeat = press('k', { metaKey: true, repeat: true });
		handler.keydown(repeat);
		expect(toggled).toBe(1);
		expect(repeat.prevented).toBe(true);
		handler.keydown(press('Enter', { ctrlKey: true }));
		handler.keydown(press('Enter', { ctrlKey: true, repeat: true }));
		expect(ran).toEqual(['review.save-next']);
		handler.keydown(press('g'));
		handler.keydown(press('g', { repeat: true }));
		expect(windows).toEqual([true]);
		handler.keydown(press('f'));
		expect(ran).toEqual(['review.save-next', 'go.findings']);
	});

	test('Ctrl+Shift+K and ⌘⇧↵ are left to the browser', () => {
		const devtools = press('K', { ctrlKey: true, shiftKey: true });
		handler.keydown(devtools);
		handler.keydown(press('Enter', { metaKey: true, shiftKey: true }));
		expect(toggled).toBe(0);
		expect(ran).toEqual([]);
		expect(devtools.prevented).toBe(false);
	});

	test('⌘↵ does nothing while the palette is open', () => {
		open = true;
		handler.keydown(press('Enter', { metaKey: true }));
		expect(ran).toEqual([]);
	});

	test('a keydown without a key (Chrome autofill) is ignored', () => {
		const autofill = { ...press('g'), key: undefined } as unknown as KeyEvent;
		expect(() => handler.keydown(autofill)).not.toThrow();
		expect(windows).toEqual([]);
	});

	test('⌘K opens the palette on a non-Latin layout through the physical K key', () => {
		handler.keydown(press('л', { ctrlKey: true, code: 'KeyK' }));
		expect(toggled).toBe(1);
	});

	test('⌘↵ and Ctrl+↵ run Save and next in a text field and with the switch off', () => {
		single = false;
		handler.keydown(press('Enter', { metaKey: true, target: field }));
		handler.keydown(press('Enter', { ctrlKey: true }));
		expect(ran).toEqual(['review.save-next', 'review.save-next']);
	});

	test('g then a letter within 1.5 s runs Go to; the letters show and then hide', () => {
		handler.keydown(press('g'));
		expect(windows).toEqual([true]);
		vi.advanceTimersByTime(1400);
		handler.keydown(press('f'));
		expect(ran).toEqual(['go.findings']);
		expect(windows).toEqual([true, false]);
	});

	test('g then i, the old letter of Findings, runs nothing and closes the window', () => {
		handler.keydown(press('g'));
		const old = press('i');
		handler.keydown(old);
		expect(ran).toEqual([]);
		expect(old.prevented).toBe(false);
		expect(windows).toEqual([true, false]);
	});

	test('after the 1.5 s window a letter does nothing and the letters are hidden', () => {
		handler.keydown(press('g'));
		vi.advanceTimersByTime(1500);
		expect(windows).toEqual([true, false]);
		handler.keydown(press('f'));
		expect(ran).toEqual([]);
	});

	test('any other key cancels the window; Shift alone does not', () => {
		handler.keydown(press('g'));
		handler.keydown(press('Shift'));
		expect(windows).toEqual([true]);
		handler.keydown(press('j'));
		handler.keydown(press('f'));
		expect(ran).toEqual([]);
		expect(windows).toEqual([true, false]);
	});

	test('single keys run their actions, either case for letters', () => {
		for (const key of ['j', 'J', 'K', '/', 'x', '?']) handler.keydown(press(key));
		expect(ran).toEqual([
			'list.next',
			'list.next',
			'list.previous',
			'list.search',
			'view.export',
			'palette.shortcuts'
		]);
	});

	test.each([
		['in a text field', { target: field }],
		['in an open menu', { target: element('[role="menu"]') }],
		['during composition', { isComposing: true }],
		['with Ctrl', { ctrlKey: true }],
		['with Meta', { metaKey: true }],
		['with Alt', { altKey: true }]
	])('single keys do nothing %s', (_, modifiers) => {
		for (const key of ['g', 'j', '?']) handler.keydown(press(key, modifiers));
		expect(ran).toEqual([]);
		expect(windows).toEqual([]);
	});

	test('single keys do nothing while the palette is open or with the switch off', () => {
		open = true;
		handler.keydown(press('j'));
		open = false;
		single = false;
		handler.keydown(press('g'));
		handler.keydown(press('?'));
		expect(ran).toEqual([]);
		expect(windows).toEqual([]);
	});

	test('a key whose action is not registered does nothing and keeps its default', () => {
		const quiet = createKeyHandler({
			has: () => false,
			run: (id) => ran.push(id),
			togglePalette: () => {},
			paletteOpen: () => false,
			singleKeys: () => true,
			onWindow: () => {}
		});
		const slash = press('/');
		quiet.keydown(slash);
		expect(ran).toEqual([]);
		expect(slash.prevented).toBe(false);
	});
});

test('a text field is an input, textarea, select or contenteditable element; a menu or listbox counts too', () => {
	expect(isEditable(null)).toBe(false);
	expect(isEditable(element('button'))).toBe(false);
	expect(isEditable(element('[contenteditable="false"]'))).toBe(false);
	expect(isEditable(element('input[type="radio"]'))).toBe(false);
	for (const selector of [
		'input:not([type="radio"])',
		'textarea',
		'select',
		'[contenteditable]:not([contenteditable="false"])',
		'[role="menu"]',
		'[role="listbox"]'
	]) {
		expect(isEditable(element(selector)), selector).toBe(true);
	}
	expect(
		isEditable({ isContentEditable: true, closest: () => null } as unknown as EventTarget)
	).toBe(true);
});

test('the keyboard map lists Save and next for analysts and up only (DW-62)', () => {
	const map = (role: 'auditor' | 'analyst') => text(render(KeyboardMap, { props: { role } }).body);
	expect(map('auditor')).not.toContain('Save and next');
	expect(map('analyst')).toContain('Save and next ⌘ ↵');
});
