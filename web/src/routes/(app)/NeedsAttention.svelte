<!-- Home's Needs attention group (UX-DR22, UX-DR38): standard rows that select an issue by `?issue=`, then "N more" to Findings. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { issuesQuery } from '$lib/issues/filters';
	import IssueRow from '$lib/issues/IssueRow.svelte';
	import type { FindingGroup } from '$lib/issues/issues';
	import { number } from '$lib/messages/home';
	import { issues } from '$lib/messages/issues';

	let { rows, total, selectedId }: { rows: FindingGroup[]; total: number; selectedId?: string } =
		$props();

	const more = $derived(total - rows.length);
	const href = (id: string) => `${resolve('/')}?issue=${encodeURIComponent(id)}`;
</script>

<section aria-labelledby="needs-attention" data-needs-attention>
	<h2 id="needs-attention" class="px-list-gutter pt-2 pb-3 text-17 font-semibold text-text">
		{issues.needsAttention} <span class="font-normal text-text-3">{number(total)}</span>
	</h2>
	{#each rows as row (row.id)}
		<IssueRow {row} href={href(row.id)} surface="home" current={row.id === selectedId} />
	{/each}
	{#if more > 0}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query -->
		<a
			href="{resolve('/findings')}{issuesQuery({ review: 'needs-attention' })}"
			class="flex items-center justify-between border-t border-rule px-list-gutter py-row-y-summary text-14 font-medium text-text-2 -outline-offset-2 hover:bg-row-hover"
			data-more
		>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			{issues.moreNeedAttention(more)}
			<ChevronRight class="size-4" aria-hidden="true" />
		</a>
	{/if}
</section>
