<!-- One Settings panel in the detail column: its heading, then its content or the calm empty line. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { surfaces } from '$lib/messages/catalogue';

	let { title, children }: { title: string; children?: Snippet } = $props();
</script>

<section
	aria-labelledby="panel-title"
	class="flex flex-col gap-6 px-detail-cell-x py-detail-cell-y"
>
	<h2 id="panel-title" class="text-24 font-semibold tracking-[-0.02em]">{title}</h2>
	{#if children}
		{@render children()}
	{:else}
		<p class="text-text-2">{surfaces.nothingYet}</p>
	{/if}
</section>
