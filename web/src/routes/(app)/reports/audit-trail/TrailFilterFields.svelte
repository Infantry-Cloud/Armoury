<!-- The filters of Reports → Audit trail: the Type and Subject menus and the From and To days; each change applies at once. -->
<script lang="ts">
	import { ENTRY_WORDS, KIND_WORDS, trail } from '$lib/messages/trail';
	import { KINDS, isDay, type TrailFilters } from '$lib/trail/filters';

	let {
		filters,
		subjectName,
		apply
	}: {
		filters: TrailFilters;
		/** The name of the one subject that a link chose; its technical ID stands in. */
		subjectName?: string;
		apply: (next: TrailFilters) => void;
	} = $props();

	const types = $derived(
		filters.type && !Object.hasOwn(ENTRY_WORDS, filters.type)
			? [...Object.entries(ENTRY_WORDS), [filters.type, filters.type]]
			: Object.entries(ENTRY_WORDS)
	);
	/** The option of the one subject; no kind has this name. */
	const ONE = 'one';

	function chooseSubject(value: string) {
		const kind = KINDS.find((kind) => kind === value);
		apply({ ...filters, kind, subject: value === ONE ? filters.subject : undefined });
	}
	/** A year that is half typed is no day yet, so the list waits for the rest. */
	function chooseDay(end: 'from' | 'to', value: string) {
		if (value === '' || isDay(value)) apply({ ...filters, [end]: value || undefined });
	}

	const frame =
		'flex min-h-field-height min-w-0 items-center gap-2 rounded-sm border border-field-border bg-canvas px-3 text-14 text-text-2 hover:border-text-3';
	const field = 'min-w-0 flex-1 self-stretch bg-canvas font-semibold text-text';
</script>

{#snippet day(end: 'from' | 'to')}
	<label class={[frame, 'flex-1 basis-40']}>
		<span>{trail[end]}</span>
		<input
			type="date"
			class={field}
			value={filters[end] ?? ''}
			min={end === 'to' ? filters.from : undefined}
			max={end === 'from' ? filters.to : undefined}
			onchange={(event) => chooseDay(end, event.currentTarget.value)}
		/>
	</label>
{/snippet}

<div class="flex flex-col gap-3 px-list-gutter" data-trail-filters>
	<label class={frame}>
		<span>{trail.type}</span>
		<select
			class={field}
			value={filters.type ?? ''}
			onchange={(event) => apply({ ...filters, type: event.currentTarget.value || undefined })}
		>
			<option value="">{trail.allTypes}</option>
			{#each types as [type, words] (type)}
				<option value={type}>{words}</option>
			{/each}
		</select>
	</label>
	<label class={frame}>
		<span>{trail.subject}</span>
		<select
			class={field}
			value={filters.subject ? ONE : (filters.kind ?? '')}
			onchange={(event) => chooseSubject(event.currentTarget.value)}
		>
			<option value="">{trail.allSubjects}</option>
			{#if filters.subject}
				<option value={ONE}>{subjectName ?? filters.subject}</option>
			{/if}
			{#each KINDS as kind (kind)}
				<option value={kind}>{KIND_WORDS[kind]}</option>
			{/each}
		</select>
	</label>
	<div class="flex flex-wrap gap-3">
		{@render day('from')}
		{@render day('to')}
	</div>
</div>
