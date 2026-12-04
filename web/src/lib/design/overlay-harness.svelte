<!-- Test harness: renders `count` Overlays, under the one-modal slot when `slot` is set. -->
<script lang="ts">
	import Overlay from './Overlay.svelte';
	import { provideModalSlot } from './overlay';

	let { count, slot, open = false }: { count: number; slot: boolean; open?: boolean } = $props();

	// svelte-ignore state_referenced_locally
	if (slot) provideModalSlot();
</script>

{#each { length: count }, index (index)}
	<Overlay {open} label={String(index)}><p data-body>{index}</p></Overlay>
{/each}
