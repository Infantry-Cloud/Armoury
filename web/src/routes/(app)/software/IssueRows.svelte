<!-- The issues of one piece of software as standard rows (EXPERIENCE Open item 15); each opens its issue in Findings with every status, so a reviewed one shows too (Story 5.2). -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { issuesQuery } from '$lib/issues/filters';
	import IssueRow from '$lib/issues/IssueRow.svelte';
	import type { FindingGroup } from '$lib/issues/issues';

	let { rows }: { rows: FindingGroup[] } = $props();

	const href = (id: string) => `${resolve('/findings')}${issuesQuery({ review: 'all' }, id)}`;
</script>

<div data-issue-rows>
	{#each rows as row (row.id)}
		<IssueRow {row} href={href(row.id)} surface="software" />
	{/each}
</div>
