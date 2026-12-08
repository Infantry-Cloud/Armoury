<!-- Audit trail entries as standard rows (EXPERIENCE Open item 15): what happened in plain words, then who and when; entries are never edited or removed. -->
<script lang="ts">
	import { entryLine, entryWords, type AuditEntry } from '$lib/software/software';

	let { entries, now }: { entries: AuditEntry[]; now: number } = $props();
</script>

<div data-trail-rows>
	{#each entries as entry (entry.id)}
		<div class="flex flex-col gap-1 border-t border-rule px-detail-cell-x py-row-y">
			<p class="text-15 font-semibold text-text">{entryWords(entry)}</p>
			<p class="text-14 text-text-2">{entryLine(entry, now)}</p>
		</div>
	{/each}
</div>
