// A move made while a decision is saved waits for it (EXPERIENCE Review flow, Story 5.4): it happens after the save, and not at all when the save fails.
import { beforeNavigate, goto } from '$app/navigation';

export function createSaveGate() {
	let saving = false;
	let waiting: (() => void) | undefined;

	/** Keeps `move` for later and gives true while a save runs; only the last one happens. */
	function waits(move: () => void): boolean {
		if (saving) waiting = move;
		return saving;
	}

	beforeNavigate((navigation) => {
		const { to, willUnload } = navigation;
		// Signing out ends the session that the save needs, so it does not wait.
		if (willUnload || !to || to.route.id === '/sign-in') return;
		const within = to.route.id === '/(app)/findings';
		const move =
			navigation.type === 'popstate'
				? () => history.go(navigation.delta)
				: // eslint-disable-next-line svelte/no-navigation-without-resolve -- the URL of the navigation that waited
					() => void goto(to.url, { keepFocus: within, noScroll: within });
		if (waits(move)) navigation.cancel();
	});

	return {
		waits,
		start: () => (saving = true),
		/** The save ended: gives the move that waited, for the caller to make or drop. */
		end() {
			const move = waiting;
			saving = false;
			waiting = undefined;
			return move;
		}
	};
}
