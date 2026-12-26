<!-- "Only this software" under the Review status of a finding (EXPERIENCE Findings → Review scope, Story 5.8): each place with its own decision, the first five of them. -->
<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import InlineError from '$lib/design/InlineError.svelte';
	import StatusChip from '$lib/design/StatusChip.svelte';
	import { errorMessage } from '$lib/envelope';
	import { reviewFacts, reviewScope } from '$lib/messages/review';
	import type { FindingGroup } from './issues';
	import { placeNames, placesQuery } from './places';

	let { issue }: { issue: FindingGroup } = $props();

	const SHOWN = 5;
	const places = createQuery(() => placesQuery(issue, true));
	const names = $derived(placeNames(places.data ?? []));
	const own = $derived(
		(places.data ?? []).flatMap(({ artifact_id: id, decision }) =>
			decision ? [{ id, decision }] : []
		)
	);
</script>

<div class="flex flex-col gap-2" data-own-decisions>
	<p class="text-14 font-semibold text-text">{reviewScope.one}</p>
	{#if places.isError && !places.data}
		<InlineError
			message={errorMessage(places.error)}
			onRetry={() => places.refetch({ cancelRefetch: false })}
		/>
	{:else if places.isPending}
		<p class="text-14 text-text-2">{reviewScope.loading}</p>
	{:else}
		<ul class="flex flex-col gap-3">
			{#each own.slice(0, SHOWN) as { id, decision } (id)}
				<li class="flex flex-col items-start gap-1">
					<span class="flex flex-wrap items-center gap-x-3 gap-y-1">
						<span class="wrap-anywhere text-text">{names.get(id)}</span>
						<StatusChip status={decision.status} />
					</span>
					<span class="text-14 text-text-2">
						{reviewFacts.decided(decision.author, decision.decided_at)}
					</span>
					{#if decision.justification}
						<span class="max-w-[58ch] text-14 break-words whitespace-pre-wrap text-text">
							{decision.justification}
						</span>
					{/if}
				</li>
			{/each}
		</ul>
		{#if own.length > SHOWN}
			<p class="text-14 text-text-2">{reviewScope.more(own.length - SHOWN)}</p>
		{/if}
	{/if}
</div>
