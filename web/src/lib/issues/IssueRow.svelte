<!-- The standard issue row (EXPERIENCE Grouped list) of Home, Findings and a software's issues: package and version; severity, Actively exploited and where; one right column. It is a link, so every row works without a pointer. -->
<script lang="ts">
	import ExploitedText from '$lib/design/ExploitedText.svelte';
	import SeverityMarker from '$lib/design/SeverityMarker.svelte';
	import StatusChip from '$lib/design/StatusChip.svelte';
	import { GROUP_WORDS, issues } from '$lib/messages/issues';
	import { statusAt, type FindingGroup } from './issues';

	let {
		row,
		href,
		surface,
		current = false
	}: {
		row: FindingGroup;
		href: string;
		/** Home counts places at the right; Findings and Software show the review status there. */
		surface: 'home' | 'issues' | 'software';
		current?: boolean;
	} = $props();

	const PADDING = {
		home: 'px-list-gutter py-row-y',
		issues: 'px-list-gutter py-row-y-issues',
		software: 'px-detail-cell-x py-row-y'
	} as const;
	const place = $derived(
		surface === 'issues' && row.places > 1
			? issues.places(row.places)
			: [row.first_place.name, row.first_place.version].filter(Boolean).join(' ')
	);
	const quiet = $derived(current ? 'text-sage' : 'text-text-3');
	// A software's row has its own sources; a Findings row has those of every place, and names OSV only when nothing else found it.
	const osv = $derived(
		surface === 'issues'
			? row.sources.every((source) => source === 'osv')
			: surface === 'software' && row.sources.includes('osv')
	);
</script>

{#snippet dot()}<span aria-hidden="true" class={quiet}>·</span>{/snippet}

<!-- eslint-disable svelte/no-navigation-without-resolve -- the page passes a resolved path with its query -->
<a
	{href}
	data-sveltekit-noscroll={surface === 'software' ? undefined : true}
	data-sveltekit-keepfocus={surface === 'software' ? undefined : true}
	aria-current={current ? 'true' : undefined}
	class={[
		'flex items-center gap-4 border-t -outline-offset-2',
		PADDING[surface],
		current
			? 'border-forest bg-forest text-on-forest focus-visible:outline-lime'
			: 'border-rule hover:bg-row-hover'
	]}
	data-issue-row
>
	<!-- eslint-enable svelte/no-navigation-without-resolve -->
	<div class="flex min-w-0 flex-1 flex-col gap-1">
		<p class={['truncate text-15 font-semibold', current ? 'text-on-forest' : 'text-text']}>
			{row.package.name} <span class={['font-normal', quiet]}>{row.package.version}</span>
		</p>
		<p
			class={[
				'flex flex-wrap items-center gap-x-1.5 text-14',
				current ? 'text-sage' : 'text-text-2'
			]}
		>
			{#if row.group === 'licence'}
				<span>{GROUP_WORDS.licence}</span>
			{:else}
				<SeverityMarker level={row.group} selected={current} />
			{/if}
			{#if row.kev}
				{@render dot()}
				<ExploitedText selected={current} />
			{/if}
			{@render dot()}
			{#if surface === 'software'}
				<span class="min-w-0 truncate font-mono text-13">{row.vulnerability_id}</span>
			{:else}
				<span class="min-w-0 truncate">{place}</span>
			{/if}
		</p>
		{#if surface === 'issues'}
			<p class={['truncate font-mono text-12', quiet]} data-key-id>{row.vulnerability_id}</p>
		{/if}
		{#if osv}
			<p class={['text-13', quiet]} data-found-by>{issues.foundBy('osv')}</p>
		{/if}
	</div>
	{#if surface === 'home'}
		<span class={['shrink-0 text-14', quiet]}>{issues.places(row.places)}</span>
	{:else}
		<!-- A software's row has the status there, never Mixed (Story 5.8). -->
		<StatusChip
			status={surface === 'software' ? statusAt(row) : row.triage_status}
			mixed={surface === 'software' ? 0 : row.mixed}
			places={row.places}
			selected={current}
		/>
	{/if}
</a>
