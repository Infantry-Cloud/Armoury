<!-- The one shared overlay (UX-DR36): the centred dialog over the scrim, holding the one-modal slot; no side sheet or drawer. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import * as Dialog from '$lib/components/ui/dialog';
	import { claimModalSlot } from './overlay';

	let {
		open = $bindable(false),
		label,
		onCloseAutoFocus,
		children
	}: {
		open?: boolean;
		/** The dialog's accessible name, read out on open. */
		label: string;
		onCloseAutoFocus?: (event: Event) => void;
		children: Snippet;
	} = $props();

	// NOTE: claimed while mounted, not while open; released in an effect, which never runs under svelte/server.
	const release = claimModalSlot();
	$effect(() => release);
</script>

<Dialog.Root bind:open>
	<Dialog.Content {onCloseAutoFocus}>
		<Dialog.Title class="sr-only">{label}</Dialog.Title>
		{@render children()}
	</Dialog.Content>
</Dialog.Root>
