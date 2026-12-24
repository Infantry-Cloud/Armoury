// The fixed v1 keyboard map (UX-DR7) and the one key handler: the guard for single keys and the `g` window.
import { keys } from '$lib/messages/catalogue';
import { MAIN_NAV, SECONDARY_NAV, goActionId } from '$lib/design/nav';
import type { Role } from './registry';

export type Section = 'go' | 'lists' | 'actions';

/** One binding: its key caps in order, its label, its section, and the palette action it runs (none for the palette's own keys). */
export type Binding = {
	keys: string[];
	label: string;
	section: Section;
	action?: string;
	/** The lowest role that may use it; the map shows it to that role and above (DW-62). */
	role?: Role;
};

export const SECTIONS: readonly { section: Section; label: string }[] = [
	{ section: 'go', label: keys.go },
	{ section: 'lists', label: keys.lists },
	{ section: 'actions', label: keys.actions }
];

const { caps } = keys;

/** Every binding, in the order the Keyboard shortcuts view lists them. */
export const KEYMAP: readonly Binding[] = [
	...[...MAIN_NAV, ...SECONDARY_NAV].map((item): Binding => ({
		keys: [caps.go, item.key],
		label: item.label,
		section: 'go',
		action: goActionId(item.href)
	})),
	{ keys: [caps.next], label: keys.next, section: 'lists', action: 'list.next' },
	{ keys: [caps.previous], label: keys.previous, section: 'lists', action: 'list.previous' },
	{ keys: [caps.search], label: keys.search, section: 'lists', action: 'list.search' },
	{ keys: [caps.command, caps.k], label: keys.palette, section: 'actions' },
	{
		keys: [caps.command, caps.enter],
		label: keys.saveNext,
		section: 'actions',
		action: 'review.save-next',
		role: 'analyst'
	},
	{ keys: [caps.export], label: keys.export, section: 'actions', action: 'view.export' },
	{ keys: [caps.help], label: keys.shortcuts, section: 'actions', action: 'palette.shortcuts' },
	{ keys: [caps.escape], label: keys.close, section: 'actions' }
];

/** How long the `g` window waits for its letter. */
export const G_WINDOW_MS = 1500;

// The palette's own keys have no action; ⌘↵ is the one modified binding with an action.
const bound = (binding: Binding) =>
	binding.action !== undefined && binding.keys[0] !== caps.command;
/** The action of each single key (lower case), outside the `g` window. */
const SINGLE_KEYS: Record<string, string | undefined> = Object.fromEntries(
	KEYMAP.filter((binding) => bound(binding) && binding.keys.length === 1).map((binding) => [
		binding.keys[0].toLowerCase(),
		binding.action
	])
);
/** The action of each letter after `g`. */
const GO_KEYS: Record<string, string | undefined> = Object.fromEntries(
	KEYMAP.filter((binding) => bound(binding) && binding.keys[0] === caps.go).map((binding) => [
		binding.keys[1],
		binding.action
	])
);
// Lower case, so that the copy guard does not read them as words.
const MODIFIERS = new Set(['shift', 'control', 'alt', 'meta', 'capslock', 'altgraph', 'os']);

export type KeyEvent = Pick<
	KeyboardEvent,
	| 'key'
	| 'code'
	| 'metaKey'
	| 'ctrlKey'
	| 'altKey'
	| 'shiftKey'
	| 'repeat'
	| 'isComposing'
	| 'target'
	| 'preventDefault'
>;

export type KeyHandlerOptions = {
	/** True when the action is registered; a key runs only a registered action. */
	has: (id: string) => boolean;
	run: (id: string) => void;
	togglePalette: () => void;
	paletteOpen: () => boolean;
	/** The stored `single_key_shortcuts`; false until the preferences load. */
	singleKeys: () => boolean;
	/** The `g` window opened (true) or closed (false): the nav shows its letters while it is open. */
	onWindow: (open: boolean) => void;
};

/** True for a text field (input, textarea, select, contenteditable; not a radio button) or an open menu or listbox, or inside one. */
export function isEditable(target: EventTarget | null): boolean {
	const element = target as Partial<HTMLElement> | null;
	if (!element || typeof element.closest !== 'function') return false;
	if (element.isContentEditable) return true;
	return (
		element.closest(
			'input:not([type="radio"]), textarea, select, [contenteditable]:not([contenteditable="false"]), [role="menu"], [role="listbox"]'
		) !== null
	);
}

/** The window `keydown` handler and its cleanup; it holds the `g` window state (idle or pending until a timer). */
export function createKeyHandler(options: KeyHandlerOptions) {
	let timer: ReturnType<typeof setTimeout> | undefined;

	const closeWindow = () => {
		if (timer === undefined) return;
		clearTimeout(timer);
		timer = undefined;
		options.onWindow(false);
	};
	const openWindow = () => {
		closeWindow();
		timer = setTimeout(closeWindow, G_WINDOW_MS);
		options.onWindow(true);
	};
	const runIfRegistered = (event: KeyEvent, id: string | undefined) => {
		if (!id || !options.has(id)) return;
		event.preventDefault();
		options.run(id);
	};

	function keydown(event: KeyEvent) {
		// NOTE: Chrome autofill dispatches a keydown without a key.
		if (typeof event.key !== 'string') return;
		const key = event.key.toLowerCase();
		if (MODIFIERS.has(key)) return;
		const command = event.metaKey || event.ctrlKey;
		// The modified keys work everywhere, also in text fields and with the switch off; the code finds K on a non-Latin layout.
		if (command && !event.altKey && !event.shiftKey && (key === 'k' || event.code === 'KeyK')) {
			event.preventDefault();
			if (event.repeat) return;
			closeWindow();
			options.togglePalette();
			return;
		}
		if (command && !event.shiftKey && key === 'enter') {
			closeWindow();
			if (event.repeat || options.paletteOpen()) return;
			runIfRegistered(event, 'review.save-next');
			return;
		}
		// A held `g` keeps its window open.
		if (event.repeat && key === 'g') return;
		const pending = timer !== undefined;
		closeWindow();
		if (
			command ||
			event.altKey ||
			event.isComposing ||
			options.paletteOpen() ||
			!options.singleKeys() ||
			isEditable(event.target)
		) {
			return;
		}
		// Any key ends the window; only a surface letter runs.
		if (pending) return runIfRegistered(event, GO_KEYS[key]);
		if (key === 'g') {
			event.preventDefault();
			openWindow();
			return;
		}
		runIfRegistered(event, SINGLE_KEYS[key]);
	}

	return { keydown, dispose: closeWindow };
}
