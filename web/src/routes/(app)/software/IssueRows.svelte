<!-- The issues of one piece of software as standard rows (EXPERIENCE Open item 15): package and version; line 2 severity, Actively exploited and the vulnerability; an OSV-found line (Story 4.13); the review chip. -->
<script lang="ts">
	import Circle from '@lucide/svelte/icons/circle';
	import ExploitedText from '$lib/design/ExploitedText.svelte';
	import SeverityMarker from '$lib/design/SeverityMarker.svelte';
	import type { FindingGroup } from '$lib/issues/issues';
	import { REVIEW_STATUSES } from '$lib/messages/catalogue';
	import { GROUP_WORDS, issues } from '$lib/messages/issues';

	let { rows }: { rows: FindingGroup[] } = $props();
</script>

<div data-issue-rows>
	{#each rows as row (row.id)}
		<div class="flex items-center gap-4 border-t border-rule px-detail-cell-x py-row-y">
			<div class="flex min-w-0 flex-1 flex-col gap-1">
				<p class="truncate text-15 font-semibold text-text">
					{row.package.name} <span class="font-normal text-text-3">{row.package.version}</span>
				</p>
				<p class="flex flex-wrap items-center gap-x-1.5 text-14 text-text-2">
					{#if row.group === 'licence'}
						<span>{GROUP_WORDS.licence}</span>
					{:else}
						<SeverityMarker level={row.group} />
					{/if}
					{#if row.kev}
						<span aria-hidden="true" class="text-text-3">·</span>
						<ExploitedText />
					{/if}
					<span aria-hidden="true" class="text-text-3">·</span>
					<span class="min-w-0 truncate font-mono text-13">{row.vulnerability_id}</span>
				</p>
				{#if row.sources.includes('osv')}
					<p class="text-13 text-text-3" data-found-by>{issues.foundBy('osv')}</p>
				{/if}
			</div>
			<span
				class="inline-flex shrink-0 items-center gap-1.5 rounded-sm bg-chip px-2 py-0.5 text-13 text-text-2"
				data-status-chip
			>
				<Circle class="size-3.5" aria-hidden="true" />{REVIEW_STATUSES[row.triage_status]}
			</span>
		</div>
	{/each}
</div>
