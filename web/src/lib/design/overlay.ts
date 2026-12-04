// The one-modal slot (UX-DR36): the (app) layout provides it through context; the one Overlay claims it.
import { getContext, setContext } from 'svelte';

type ModalSlot = { claimed: boolean };

const KEY = Symbol('modal-slot');

/** Provides an empty one-modal slot to every component below the caller. */
export const provideModalSlot = (): void => void setContext<ModalSlot>(KEY, { claimed: false });

/** Claims the slot for the caller; throws without a slot or when a modal already holds it. Returns the release. */
export function claimModalSlot(): () => void {
	const slot = getContext<ModalSlot | undefined>(KEY);
	if (!slot) throw new Error('An Overlay needs the one-modal slot of the (app) layout.');
	if (slot.claimed) throw new Error('Armoury allows one modal, the ⌘K dialog: no stacked modal.');
	slot.claimed = true;
	return () => (slot.claimed = false);
}
