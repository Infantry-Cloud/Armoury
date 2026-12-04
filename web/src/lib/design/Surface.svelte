<!-- A surface (UX-DR37): the list column with the page title and one summary line, then the detail column. -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		title,
		summary,
		list,
		children
	}: { title: string; summary: string; list?: Snippet; children?: Snippet } = $props();
</script>

<svelte:head>
	<title>{title} · Armoury</title>
</svelte:head>

<section
	aria-label={title}
	class="flex w-list-width shrink-0 flex-col border-r border-rule bg-paper"
>
	<div class="px-list-gutter pt-9 pb-6">
		<h1 class="text-30 font-semibold tracking-[-0.025em] text-text">{title}</h1>
		<p class="mt-2 text-15 text-text-2" data-summary>{summary}</p>
	</div>
	{@render list?.()}
</section>
<div class="flex min-w-0 flex-1 flex-col bg-canvas">
	{@render children?.()}
</div>
