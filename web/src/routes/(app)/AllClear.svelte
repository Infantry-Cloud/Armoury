<!-- All clear on Home (UX-DR45): nothing needs attention, scoped to what is checked; stats, the severity line and a grey See open issues. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { issuesQuery } from '$lib/issues/filters';
	import { severityLine, type FindingCounts } from '$lib/issues/issues';
	import { number } from '$lib/messages/home';
	import { issues } from '$lib/messages/issues';

	let {
		heading,
		counts,
		checked,
		waiting,
		percent
	}: {
		/** "Nothing needs you today.", or scoped to the data we have while a feed is stale. */
		heading: string;
		counts: FindingCounts;
		checked: number;
		waiting: number;
		percent: number;
	} = $props();

	const stats = $derived([
		{ value: number(counts.needs_attention), label: issues.statNeedAttention },
		{ value: number(counts.open), label: issues.statOpen },
		{ value: `${percent}%`, label: issues.statChecked }
	]);
	const line = $derived(severityLine(counts));
</script>

<!-- NOTE: the lime Review all and Audit report actions arrive with Stories 5.4 and 9.5. -->
<section
	aria-labelledby="all-clear"
	class="flex flex-col items-center gap-5 px-detail-cell-x py-12 text-center"
	data-all-clear
>
	<h2 id="all-clear" class="text-30 font-semibold text-text">{heading}</h2>
	<p class="max-w-[58ch] text-15 text-text-2">{issues.scope(checked, waiting)}</p>
	<dl class="flex divide-x divide-rule border-y border-rule">
		{#each stats as stat (stat.label)}
			<div class="flex flex-col-reverse gap-1 px-6 py-4">
				<dt class="text-13 text-text-2">{stat.label}</dt>
				<dd class="text-24 font-semibold text-text">{stat.value}</dd>
			</div>
		{/each}
	</dl>
	{#if line}
		<p class="text-14 text-text-2" data-severity-line>{line}</p>
	{/if}
	<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query -->
	<a
		href="{resolve('/findings')}{issuesQuery({ review: 'all' })}"
		class="inline-flex h-button-height items-center rounded-sm border-b border-chip-hover bg-chip px-4 text-12 font-semibold tracking-[0.07em] text-text uppercase hover:bg-chip-hover"
	>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{issues.seeOpenIssues}
	</a>
</section>
