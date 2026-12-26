<!-- The entries of one item as standard rows (EXPERIENCE Open item 15): what happened, a decision with its status, its software when it is about one, and its reason, then who and when. -->
<script lang="ts">
	import StatusChip from '$lib/design/StatusChip.svelte';
	import { trail } from '$lib/messages/trail';
	import { trailHref } from './filters';
	import { agoWords, onlyWords, timeWords, typeWords, type AuditEntry } from './trail';

	let {
		entries,
		now
	}: {
		entries: AuditEntry[];
		/** Shows ages from this time; absent, the date and time. */
		now?: number;
	} = $props();
</script>

{#snippet other(id: string, words: string)}
	<!-- eslint-disable svelte/no-navigation-without-resolve -- `trailHref` resolves the path -->
	<a
		href={trailHref({}, id)}
		class="text-13 font-medium text-forest-ink underline-offset-2 hover:underline"
	>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{words}
	</a>
{/snippet}

<div data-trail-rows>
	<!-- NOTE: a tampered ledger can hold an ID or a number twice, so the rows go by their place. -->
	{#each entries as entry, at (at)}
		{@const only = onlyWords(entry)}
		<div class="flex flex-col items-start gap-1 border-t border-rule px-detail-cell-x py-row-y">
			<p class="text-15 font-semibold text-text">{typeWords(entry.entry_type)}</p>
			{#if entry.decision}
				<StatusChip status={entry.decision.status} />
				{#if only}<p class="text-14 break-words text-text" data-only>{only}</p>{/if}
				{#if entry.decision.reason}
					<p class="max-w-[58ch] text-14 break-words whitespace-pre-wrap text-text">
						{entry.decision.reason}
					</p>
				{/if}
			{/if}
			<p class="text-14 text-text-2">
				{trail.actorAt(
					entry.actor,
					now === undefined ? timeWords(entry.recorded_at) : agoWords(entry.recorded_at, now)
				)}
			</p>
			{#each entry.superseded_by as newer, index (index)}
				{@render other(newer, trail.replaced)}
			{/each}
			{#if entry.supersedes}{@render other(entry.supersedes, trail.replaces)}{/if}
		</div>
	{/each}
</div>
