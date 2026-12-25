<!-- Software's standard rows (UX-DR38): name and version; line 2 the step, the amber "As of" of an unreachable connection or a quiet cluster, where it runs, or the source host; one right column. Once an agent reports, the Deployed and Not deployed headings (UX-DR25). -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Clock from '@lucide/svelte/icons/clock';
	import * as Tooltip from '$lib/components/ui/tooltip';
	import { number } from '$lib/messages/home';
	import { software } from '$lib/messages/software';
	import { groupStart, type DeploymentCounts } from '$lib/software/deployment';
	import { rightColumn, secondLine, type Artifact, type Connection } from '$lib/software/software';

	let {
		rows,
		selectedId,
		failing,
		deployment,
		timeZone
	}: {
		rows: Artifact[];
		selectedId?: string;
		failing: Connection[];
		/** The fleet counts; absent until any cluster agent has reported, and the list is not split. */
		deployment?: DeploymentCounts;
		timeZone?: string;
	} = $props();

	const href = (id: string) => `${resolve('/software')}?software=${encodeURIComponent(id)}`;
	const heading =
		'flex items-baseline gap-2 px-list-gutter pt-5 pb-2 text-14 font-semibold text-text';
</script>

{#snippet count(value: number)}
	<span class="font-normal text-text-3">{number(value)}</span>
{/snippet}

<Tooltip.Provider>
	<div data-software-list>
		{#each rows as row, at (row.id)}
			{@const current = row.id === selectedId}
			{@const line = secondLine(row, failing, timeZone)}
			{@const group = groupStart(rows, at, deployment)}
			{#if group === 'deployed' && deployment}
				<h3 class={heading} data-group="deployed">
					{software.deployedGroup}
					{@render count(deployment.deployed)}
				</h3>
			{:else if group === 'not_deployed' && deployment}
				<!-- NOTE: a dashed rule, not colour, sets the Not deployed band apart (UX-DR34 g). -->
				<h3
					class={[heading, at > 0 && 'border-t border-dashed border-rule']}
					data-group="not-deployed"
				>
					<Tooltip.Root>
						<Tooltip.Trigger
							class="flex items-baseline gap-2 rounded-sm text-left"
							data-not-deployed-hint
						>
							{software.notDeployedGroup}
							{@render count(deployment.not_deployed)}
						</Tooltip.Trigger>
						<Tooltip.Content side="bottom">{software.notSeenRunning}</Tooltip.Content>
					</Tooltip.Root>
				</h3>
			{/if}
			<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/software') with the selection query -->
			<a
				href={href(row.id)}
				data-sveltekit-noscroll
				aria-current={current ? 'true' : undefined}
				class={[
					'flex items-center gap-4 border-t px-list-gutter py-row-y -outline-offset-2',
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
</Tooltip.Provider>
