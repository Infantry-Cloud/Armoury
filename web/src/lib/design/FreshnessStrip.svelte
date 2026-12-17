<!-- Freshness strip (DESIGN.md freshness-strip): each source with its age (the clusters with none), a stale one amber with a dot and its age in words; an optional action link. -->
<script lang="ts">
	import Clock from '@lucide/svelte/icons/clock';
	import { home } from '$lib/messages/home';

	type Item = { label: string; term: string; age?: string; stale: boolean };
	type Action = { label: string; href: string };
	let { items, sourcesHref, action }: { items: Item[]; sourcesHref: string; action?: Action } =
		$props();
</script>

<div
	class="mt-auto flex flex-wrap items-center gap-x-2 gap-y-1 border-t border-rule bg-paper px-detail-cell-x py-3 text-13 text-text-2"
	data-freshness
>
	{#each items as item, index (item.label)}
		{#if index > 0}<span aria-hidden="true">·</span>{/if}
		<span
			class={['inline-flex items-center gap-1.5', item.stale && 'text-amber']}
			data-stale={item.stale}
		>
			{#if item.stale}
				<span class="size-2 shrink-0 rounded-full bg-amber-dot" aria-hidden="true"></span>
				<Clock class="size-3.5 shrink-0" aria-hidden="true" />
			{/if}
			{item.label}
			<span class="text-12 text-text-3">{item.term}</span>
			{#if item.age}{item.age}{/if}
			{#if item.stale}<span class="sr-only">{home.stale}</span>{/if}
		</span>
	{/each}
	<!-- eslint-disable svelte/no-navigation-without-resolve -- the page passes an app-root path, as in Sidebar.svelte -->
	<span class="ml-auto inline-flex items-center gap-x-4">
		{#if action}
			<a href={action.href} class="font-medium text-forest-ink underline-offset-2 hover:underline">
				{action.label}
			</a>
		{/if}
		<a href={sourcesHref} class="font-medium text-forest-ink underline-offset-2 hover:underline">
			{home.sources}
		</a>
	</span>
	<!-- eslint-enable svelte/no-navigation-without-resolve -->
</div>
