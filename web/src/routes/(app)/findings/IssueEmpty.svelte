<!-- An empty Findings list (UX-DR45): the sentence for its filters, what was checked, and the one grey way out. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { emptyWords, issuesQuery, onlyLicences, type Filters } from '$lib/issues/filters';
	import { issueList, issues } from '$lib/messages/issues';

	let { filters, checked, waiting }: { filters: Filters; checked: number; waiting: number } =
		$props();

	const licences = $derived(onlyLicences(filters));
	const action = $derived.by((): { label: string; to: Partial<Filters> } | undefined => {
		// No status has a licence before Epic 7, so the way out is another type.
		if (licences)
			return {
				label: issueList.showAllTypes,
				to: { ...filters, kind: undefined, group: undefined }
			};
		if (filters.q) return { label: issueList.clearSearch, to: { ...filters, q: '' } };
		if (filters.review === 'all') return undefined;
		return { label: issueList.showAllStatuses, to: { ...filters, review: 'all' } };
	});
</script>

<div class="flex flex-col gap-3 px-list-gutter py-6 text-15 text-text-2" data-empty>
	<p class="font-semibold break-words text-text">{emptyWords(filters)}</p>
	{#if !licences}
		<p>{issues.scope(checked, waiting)}</p>
	{/if}
	{#if action}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query -->
		<a
			href="{resolve('/findings')}{issuesQuery(action.to)}"
			class="inline-flex min-h-button-height-sm w-fit items-center rounded-sm border-b border-chip-hover bg-chip px-4 text-14 font-medium text-text hover:bg-chip-hover"
		>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			{action.label}
		</a>
	{/if}
</div>
