<!-- Home's Needs attention group (UX-DR22, UX-DR38): standard rows that select an issue by `?issue=`, then "N more" to Issues. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Activity from '@lucide/svelte/icons/activity';
	import SeverityMarker from '$lib/design/SeverityMarker.svelte';
	import type { FindingGroup } from '$lib/issues/issues';
	import { number } from '$lib/messages/home';
	import { GROUP_WORDS, issues } from '$lib/messages/issues';

	let { rows, total, selectedId }: { rows: FindingGroup[]; total: number; selectedId?: string } =
		$props();

	const more = $derived(total - rows.length);
	const href = (id: string) => `${resolve('/')}?issue=${encodeURIComponent(id)}`;
	const where = (place: FindingGroup['first_place']) =>
		place.version ? `${place.name} ${place.version}` : place.name;
</script>

<section aria-labelledby="needs-attention" data-needs-attention>
	<h2 id="needs-attention" class="px-list-gutter pt-2 pb-3 text-17 font-semibold text-text">
		{issues.needsAttention} <span class="font-normal text-text-3">{number(total)}</span>
	</h2>
	{#each rows as row (row.id)}
		{@const current = row.id === selectedId}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/') with the issue query -->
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
			data-issue-row
		>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			<div class="flex min-w-0 flex-1 flex-col gap-1">
				<p class={['truncate text-15 font-semibold', current ? 'text-on-forest' : 'text-text']}>
					{row.package.name}
					<span class={['font-normal', current ? 'text-sage' : 'text-text-3']}>
						{row.package.version}
					</span>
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
						<span aria-hidden="true" class={current ? 'text-sage' : 'text-text-3'}>·</span>
						<span
							class={[
								'inline-flex items-center gap-1 font-medium',
								current ? 'text-sage-hi' : 'text-clay'
							]}
						>
							<Activity class="size-3.25" aria-hidden="true" />{issues.exploited}
						</span>
					{/if}
					<span aria-hidden="true" class={current ? 'text-sage' : 'text-text-3'}>·</span>
					<span class="truncate">{where(row.first_place)}</span>
				</p>
			</div>
			<span class={['shrink-0 text-14', current ? 'text-sage' : 'text-text-3']}>
				{issues.places(row.places)}
			</span>
		</a>
	{/each}
	{#if more > 0}
		<a
			href={resolve('/issues')}
			class="flex items-center justify-between border-t border-rule px-list-gutter py-row-y-summary text-14 font-medium text-text-2 hover:bg-row-hover"
			data-more
		>
			{issues.moreNeedAttention(more)}
			<ChevronRight class="size-4" aria-hidden="true" />
		</a>
	{/if}
</section>
