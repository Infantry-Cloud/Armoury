<!-- Error band (DESIGN.md error-band): edge to edge in clay-wash, what failed in text, then what it affects, what still works and the likely cause in text-2, with its actions. -->
<script lang="ts">
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import type { Snippet } from 'svelte';

	let {
		title,
		first,
		lines,
		actions
	}: {
		title: string;
		/** What failed, where it needs a link; it shows before the lines. */
		first?: Snippet;
		lines: string[];
		actions?: Snippet;
	} = $props();
</script>

<div role="alert" class="flex gap-3 bg-clay-wash px-list-gutter py-5" data-error-band>
	<CircleAlert class="mt-0.5 size-4 shrink-0 text-clay" aria-hidden="true" />
	<div class="flex min-w-0 flex-1 flex-col gap-1">
		<p class="text-15 font-semibold text-text">{title}</p>
		{@render first?.()}
		{#each lines as line, index (index)}
			<p class="text-14 text-text-2">{line}</p>
		{/each}
		{#if actions}
			<div class="mt-2 flex flex-wrap items-center gap-3">{@render actions()}</div>
		{/if}
	</div>
</div>
