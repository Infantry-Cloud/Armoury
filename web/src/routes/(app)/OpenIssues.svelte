<!-- Home's Open issues summary (UX-DR22): one row per severity group with its count, then the review line and See all. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Scale from '@lucide/svelte/icons/scale';
	import SeverityMarker from '$lib/design/SeverityMarker.svelte';
	import { summaryRows, type FindingCounts } from '$lib/issues/issues';
	import { number } from '$lib/messages/home';
	import { GROUP_WORDS, issues } from '$lib/messages/issues';

	let { counts }: { counts: FindingCounts } = $props();
</script>

<!-- NOTE: the rows are not links until Epic 5 decides where they go (EXPERIENCE Open item 18). -->
<section aria-labelledby="open-issues" class="pt-6" data-open-issues>
	<h2 id="open-issues" class="px-list-gutter pb-3 text-17 font-semibold text-text">
		{issues.openIssues} <span class="font-normal text-text-3">{number(counts.open)}</span>
	</h2>
	<ul>
		{#each summaryRows(counts) as row (row.group)}
			<li
				class="flex items-center gap-4 border-t border-rule px-list-gutter py-row-y-summary text-14 font-medium"
				data-group={row.group}
			>
				<span class="flex flex-1 flex-wrap items-center gap-x-2.5">
					{#if row.group === 'licence'}
						<span class="inline-flex items-center gap-1.5 text-text-2">
							<Scale class="size-4" aria-hidden="true" />{GROUP_WORDS.licence}
						</span>
					{:else}
						<SeverityMarker level={row.group} />
					{/if}
					{#if row.group === 'critical' && counts.exploited > 0}
						<span class="text-clay">{issues.exploitedCount(counts.exploited)}</span>
					{/if}
				</span>
				<span class="text-text-2">{number(row.count)}</span>
			</li>
		{/each}
	</ul>
	<p
		class="flex flex-wrap items-center gap-x-2 border-t border-rule px-list-gutter py-4 text-14 text-text-2"
		data-review-line
	>
		<span>
			<span class="font-semibold text-text">{issues.notReviewed(counts.statuses.untriaged)}</span>
			<span aria-hidden="true" class="text-text-3">·</span>
			{issues.reviewed(counts.reviewed)}
		</span>
		<span aria-hidden="true" class="text-text-3">·</span>
		<a
			href={resolve('/issues')}
			class="font-medium text-forest-ink underline-offset-2 hover:underline"
		>
			{issues.seeAll}
		</a>
	</p>
</section>
