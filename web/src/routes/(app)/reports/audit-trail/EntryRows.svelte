<!-- The ledger entries as standard list rows (DESIGN.md Audit trail): what happened and its subject, the technical ID in mono, who, when and the versions; at the right the recorded type. -->
<script lang="ts">
	import { trailHref, type TrailFilters } from '$lib/trail/filters';
	import { factLine, linkWords, subjectWords, typeWords, type AuditEntry } from '$lib/trail/trail';

	let {
		rows,
		filters,
		openId
	}: { rows: AuditEntry[]; filters: TrailFilters; openId: string | null } = $props();
</script>

<div data-entry-list>
	<!-- NOTE: a tampered ledger can hold an ID or a number twice, so the rows go by their place. -->
	{#each rows as row, at (at)}
		{@const current = row.id === openId}
		{@const subject = subjectWords(row)}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- `trailHref` resolves the path -->
		<a
			href={trailHref(filters, row.id)}
			data-sveltekit-noscroll
			data-sveltekit-keepfocus
			aria-current={current ? 'true' : undefined}
			class={[
				'flex items-start gap-4 border-t px-list-gutter py-row-y -outline-offset-2',
				current
					? 'border-forest bg-forest text-on-forest focus-visible:outline-lime'
					: 'border-rule hover:bg-row-hover'
			]}
			data-entry-row
		>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			<span class="flex min-w-0 flex-1 flex-col gap-1">
				<span
					class={['text-15 font-semibold wrap-anywhere', current ? 'text-on-forest' : 'text-text']}
				>
					{typeWords(row.entry_type)}
					{#if subject}
						<span class={['font-normal', current ? 'text-sage' : 'text-text-3']}>· {subject}</span>
					{/if}
				</span>
				<span
					class={['font-mono text-12 wrap-anywhere', current ? 'text-sage' : 'text-text-3']}
					data-subject
				>
					{row.subject}
				</span>
				<span class={['text-14 wrap-anywhere', current ? 'text-sage' : 'text-text-2']}>
					{factLine(row)}
				</span>
				{#each linkWords(row) as words (words)}
					<span class={['text-13', current ? 'text-sage-hi' : 'text-text-2']}>{words}</span>
				{/each}
			</span>
			<span
				class={[
					'max-w-28 shrink-0 text-right font-mono text-12 wrap-anywhere',
					current ? 'text-sage' : 'text-text-3'
				]}
				data-type
			>
				{#each row.entry_type.split(/(?<=[._])/) as part, index (index)}{part}<wbr />{/each}
			</span>
		</a>
	{/each}
</div>
