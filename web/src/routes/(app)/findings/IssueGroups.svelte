<!-- The severity groups of one page (EXPERIENCE Findings → Long groups): each heading with its count, its rows here, then "N more High" or, with no row here, "Show all 169 Low". -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Scale from '@lucide/svelte/icons/scale';
	import SeverityMarker from '$lib/design/SeverityMarker.svelte';
	import { issuesQuery, type Filters, type GroupRows } from '$lib/issues/filters';
	import IssueRow from '$lib/issues/IssueRow.svelte';
	import { number } from '$lib/messages/home';
	import { GROUP_WORDS, issueList, type SeverityGroup } from '$lib/messages/issues';

	let {
		groups,
		filters,
		selectedId
	}: { groups: GroupRows[]; filters: Filters; selectedId?: string } = $props();

	const open = (group: SeverityGroup) =>
		`${resolve('/findings')}${issuesQuery({ ...filters, group })}`;
	const rowHref = (id: string) => `${resolve('/findings')}${issuesQuery(filters, id)}`;
</script>

{#each groups as { group, count, rows, more } (group)}
	<section aria-labelledby="issues-{group}" class="pt-5" data-issue-group={group}>
		<h2
			id="issues-{group}"
			class="flex items-center gap-2 px-list-gutter pb-2 text-17 font-semibold"
		>
			{#if group === 'licence'}
				<Scale class="size-4 text-text-2" aria-hidden="true" />{GROUP_WORDS.licence}
			{:else}
				<SeverityMarker level={group} heading />
			{/if}
			<span class="font-normal text-text-3">{number(count)}</span>
		</h2>
		{#each rows as row (row.id)}
			<IssueRow {row} href={rowHref(row.id)} surface="issues" current={row.id === selectedId} />
		{/each}
		{#if more > 0}
			<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query -->
			<a
				href={open(group)}
				class="flex items-center justify-between border-t border-rule px-list-gutter py-row-y-summary text-14 font-medium text-text-2 -outline-offset-2 hover:bg-row-hover"
				data-more={group}
			>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
				{rows.length > 0 ? issueList.moreIn(more, group) : issueList.showAllIn(count, group)}
				<ChevronRight class="size-4" aria-hidden="true" />
			</a>
		{/if}
	</section>
{/each}
