<!-- Coverage-gap row (DESIGN.md coverage-gap-row): where the missing data would be; not dismissible or collapsible, it links to its cause. -->
<script lang="ts">
	import { home, number } from '$lib/messages/home';

	let {
		heading = home.notCheckedYet,
		count,
		sentence,
		href,
		linkLabel,
		terms = []
	}: {
		/** "Not checked yet", or what the gap is when its software is known (DW-108). */
		heading?: string;
		count: number;
		sentence: string;
		/** Absent when the cause is the page itself. */
		href?: string;
		linkLabel: string;
		/** Technical terms, small (the media types of software we cannot check yet). */
		terms?: string[];
	} = $props();
</script>

<div class="flex flex-col gap-1 border-t border-rule px-list-gutter py-row-y" data-gap-row>
	<p class="text-15 font-semibold text-text">
		{heading}
		{#if count > 0}<span class="font-normal text-text-3">{number(count)}</span>{/if}
	</p>
	<p class="text-14 text-text-2">{sentence}</p>
	{#if terms.length > 0}
		<p class="font-mono text-12 break-all text-text-3">{terms.join(' · ')}</p>
	{/if}
	{#if href}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- the page passes an app-root path, as in Sidebar.svelte -->
		<a {href} class="w-fit text-14 font-medium text-forest-ink underline-offset-2 hover:underline">
			{linkLabel}
		</a>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
	{/if}
</div>
