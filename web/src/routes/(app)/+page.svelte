<!-- Home (FR16, UX-DR29): the summary line and last check, the Checking band while software waits, "Across all software" and the freshness strip. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { createQuery } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import CheckingBand from '$lib/design/CheckingBand.svelte';
	import FreshnessStrip from '$lib/design/FreshnessStrip.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import Surface from '$lib/design/Surface.svelte';
	import { connections, shell } from '$lib/messages/catalogue';
	import { home } from '$lib/messages/home';
	import {
		age,
		estimate,
		freshnessItems,
		loadPosture,
		percent,
		pollInterval,
		postureKey,
		summaryLine
	} from '$lib/posture/posture';
	import AcrossAllSoftware from './AcrossAllSoftware.svelte';
	import { canManage } from './settings/connections/connections';

	let { data } = $props();

	const posture = createQuery(() => ({
		queryKey: postureKey,
		queryFn: () => loadPosture(globalThis.fetch),
		refetchInterval: (query) => pollInterval(query.state.data)
	}));
	const answer = $derived(posture.data);
	const connected = $derived((answer?.connections ?? 0) > 0);
	const showConnect = $derived(canManage(data.user?.role) && answer !== undefined && !connected);
	// Nothing is claimed until the posture has answered.
	const summary = $derived(answer ? summaryLine(answer) : undefined);
	const lastChecked = $derived(
		answer?.last_checked_at
			? home.lastChecked(age(answer.last_checked_at, answer.as_of))
			: undefined
	);
</script>

<Surface title={shell.home} {summary} meta={lastChecked}>
	{#snippet list()}
		<Loaded query={posture}>
			{#snippet skeleton()}
				<div class="flex flex-col gap-3 px-list-gutter pb-6">
					<Skeleton class="h-5 w-64 max-w-full" />
					<Skeleton class="h-2 w-full" />
				</div>
			{/snippet}
			{#snippet children(loaded)}
				{@const coverage = loaded.provenance.coverage}
				{#if showConnect}
					<div class="px-list-gutter pb-6">
						<a
							href={resolve('/settings/connections')}
							class="inline-flex rounded-sm bg-primary px-4 py-2 font-medium text-primary-foreground hover:bg-lime-hover"
						>
							{connections.connectRegistry}
						</a>
					</div>
				{/if}
				{#if loaded.checking.active}
					<CheckingBand
						checked={coverage.scanned}
						total={coverage.in_scope}
						waiting={coverage.waiting}
						percent={percent(coverage.scanned, coverage.in_scope)}
						estimate={estimate(loaded.checking.estimate_seconds)}
					/>
				{/if}
			{/snippet}
		</Loaded>
	{/snippet}
	{#if answer && connected}
		<AcrossAllSoftware posture={answer} />
		<FreshnessStrip items={freshnessItems(answer)} sourcesHref={resolve('/settings/sources')} />
	{:else if posture.isPending}
		<div class="flex flex-col gap-3 px-detail-cell-x pt-6" aria-busy="true">
			<Skeleton class="h-5 w-48" />
			<Skeleton class="size-14 rounded-full" />
		</div>
	{/if}
</Surface>
