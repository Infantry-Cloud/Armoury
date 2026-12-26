<!-- The issues of one piece of software as standard rows (EXPERIENCE Open item 15); each opens its issue in Findings with every status, so a reviewed one shows too (Story 5.2), and with this software for its review (Story 5.8). -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { issuesQuery } from '$lib/issues/filters';
	import IssueRow from '$lib/issues/IssueRow.svelte';
	import type { FindingGroup } from '$lib/issues/issues';

	let { rows, software }: { rows: FindingGroup[]; /** Its ID. */ software: string } = $props();

	const href = (id: string) =>
		`${resolve('/findings')}${issuesQuery({ review: 'all' }, id, software)}`;
</script>

<div data-issue-rows>
	{#each rows as row (row.id)}
		<IssueRow {row} href={href(row.id)} surface="software" />
	{/each}
</div>
