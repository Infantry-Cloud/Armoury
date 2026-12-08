<!-- Software's standard rows (UX-DR38): name and version; line 2 the step, the amber "As of" of an unreachable connection, or the source host; one right column. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Clock from '@lucide/svelte/icons/clock';
	import { rightColumn, secondLine, type Artifact, type Connection } from '$lib/software/software';

	let {
		rows,
		selectedId,
		failing,
		timeZone
	}: { rows: Artifact[]; selectedId?: string; failing: Connection[]; timeZone?: string } = $props();

	const href = (id: string) => `${resolve('/software')}?software=${encodeURIComponent(id)}`;
</script>

<div data-software-list>
	{#each rows as row (row.id)}
		{@const current = row.id === selectedId}
		{@const line = secondLine(row, failing, timeZone)}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/software') with the selection query -->
		<a
			href={href(row.id)}
			data-sveltekit-noscroll
			aria-current={current ? 'true' : undefined}
			class={[
				'flex items-center gap-4 border-t px-list-gutter py-row-y',
				current
					? 'border-forest bg-forest text-on-forest focus-visible:outline-lime'
					: 'border-rule hover:bg-row-hover'
			]}
			data-software-row
		>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			<div class="flex min-w-0 flex-1 flex-col gap-1">
				<p class={['truncate text-15 font-semibold', current ? 'text-on-forest' : 'text-text']}>
					{row.name}
					{#if row.version}
						<span class={['font-normal', current ? 'text-sage' : 'text-text-3']}>
							{row.version}
						</span>
					{/if}
				</p>
				<p
					class={[
						'flex items-center gap-1.5 truncate text-14',
						current ? 'text-sage' : line.asOf ? 'text-amber' : 'text-text-2'
					]}
					data-as-of={line.asOf || undefined}
				>
					{#if line.asOf}<Clock class="size-3.5 shrink-0" aria-hidden="true" />{/if}
					{line.text}
				</p>
			</div>
			<span class={['shrink-0 text-14', current ? 'text-sage' : 'text-text-3']}>
				{rightColumn(row)}
			</span>
		</a>
	{/each}
</div>
