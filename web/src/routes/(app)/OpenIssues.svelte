<!-- Home's Open findings summary (UX-DR22): one row per severity group with its count, which opens the group in Findings, then the review line, See all and the lime Review all N (Story 5.4). -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Scale from '@lucide/svelte/icons/scale';
	import SeverityMarker from '$lib/design/SeverityMarker.svelte';
	import { issuesQuery } from '$lib/issues/filters';
	import { summaryRows, type FindingCounts } from '$lib/issues/issues';
	import { number } from '$lib/messages/home';
	import { GROUP_WORDS, issues, type SeverityGroup } from '$lib/messages/issues';
	import { review } from '$lib/messages/review';

	let {
		counts,
		reviewer = false
	}: {
		counts: FindingCounts;
		/** The user may review: an analyst or admin. */
		reviewer?: boolean;
	} = $props();

	// The counts are over every status, so each link shows every status.
	const href = (group?: SeverityGroup) =>
		`${resolve('/findings')}${issuesQuery({ review: 'all', group })}`;
</script>

<section aria-labelledby="open-issues" class="pt-6" data-open-issues>
	<h2 id="open-issues" class="px-list-gutter pb-3 text-17 font-semibold text-text">
		{issues.openIssues} <span class="font-normal text-text-3">{number(counts.open)}</span>
	</h2>
	<ul>
		{#each summaryRows(counts) as row (row.group)}
			<li data-group={row.group}>
				<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query -->
				<a
					href={href(row.group)}
					class="flex items-center gap-4 border-t border-rule px-list-gutter py-row-y-summary text-14 font-medium -outline-offset-2 hover:bg-row-hover"
				>
					<!-- eslint-enable svelte/no-navigation-without-resolve -->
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
					<ChevronRight class="size-4 text-text-2" aria-hidden="true" />
				</a>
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
		<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query -->
		<a href={href()} class="font-medium text-forest-ink underline underline-offset-2">
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			{issues.seeAll}
		</a>
	</p>
	{#if reviewer && counts.needs_attention > 0}
		<div class="px-list-gutter">
			<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query -->
			<a
				href="{resolve('/findings')}{issuesQuery({ review: 'needs-attention' })}"
				class="inline-flex min-h-button-height items-center rounded-sm bg-primary px-4 font-medium text-primary-foreground hover:bg-lime-hover"
				data-review-all
			>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
				{review.all(counts.needs_attention)}
			</a>
		</div>
	{/if}
</section>
