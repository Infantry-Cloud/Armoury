<!-- Home (FR16, UX-DR29, UX-DR22): the two setup actions when empty, the summary line and last check, the Checking band, Needs attention and Open findings; the selected issue or All clear, "Across all software" and the freshness strip. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { createQuery } from '@tanstack/svelte-query';
	import { goto } from '$app/navigation';
	import { permits, useRegistry } from '$lib/command/registry';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import CheckingBand from '$lib/design/CheckingBand.svelte';
	import FreshnessStrip from '$lib/design/FreshnessStrip.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import Surface from '$lib/design/Surface.svelte';
	import { issuesQuery } from '$lib/issues/filters';
	import IssueOverview from '$lib/issues/IssueOverview.svelte';
	import {
		loadFindings,
		needsAttentionKey,
		nothingNeedsYou,
		selected,
		surfaceSummary
	} from '$lib/issues/issues';
	import { connections, shell } from '$lib/messages/catalogue';
	import { home } from '$lib/messages/home';
	import { review } from '$lib/messages/review';
	import {
		age,
		enrichmentLoaded,
		estimate,
		freshnessItems,
		hasBundle,
		loadPosture,
		percent,
		pollInterval,
		postureKey
	} from '$lib/posture/posture';
	import AcrossAllSoftware from './AcrossAllSoftware.svelte';
	import AllClear from './AllClear.svelte';
	import InstallAgent from './InstallAgent.svelte';
	import NeedsAttention from './NeedsAttention.svelte';
	import OpenIssues from './OpenIssues.svelte';
	import { canManage } from './settings/connections/connections';

	let { data } = $props();

	const posture = createQuery(() => ({
		queryKey: postureKey,
		queryFn: () => loadPosture(globalThis.fetch),
		refetchInterval: (query) => pollInterval(query.state.data)
	}));
	// The layout reads the same entry for the Findings badge, so this poll refreshes the badge too.
	// Read in the options, not a callback, so the poll starts when the posture answers after the findings.
	const findings = createQuery(() => ({
		queryKey: needsAttentionKey,
		queryFn: () => loadFindings(globalThis.fetch),
		refetchInterval: pollInterval(posture.data)
	}));
	const answer = $derived(posture.data);
	const connected = $derived((answer?.connections ?? 0) > 0);
	const checked = $derived(answer?.provenance.coverage.scanned ?? 0);
	const showConnect = $derived(canManage(data.user?.role) && answer !== undefined && !connected);
	const summary = $derived(surfaceSummary(answer, findings.data?.page.counts, findings.isPending));
	const lastChecked = $derived(
		answer?.last_checked_at
			? home.lastChecked(age(answer.last_checked_at, answer.as_of))
			: undefined
	);
	const issue = $derived(findings.data ? selected(findings.data.items, data.issue) : undefined);
	const reviewer = $derived(permits(data.user?.role, 'analyst'));
	// With the Needs attention filter, so Save and next goes on through what needs attention (Story 5.4).
	const reviewHref = $derived(
		issue && checked > 0
			? `${resolve('/findings')}${issuesQuery({ review: 'needs-attention' }, issue.id)}`
			: undefined
	);
	const registry = useRegistry();
	$effect(() => {
		const href = reviewHref;
		if (!href) return;
		return registry?.register([
			{
				id: 'review.open',
				label: review.open,
				group: 'actions',
				role: 'analyst',
				// eslint-disable-next-line svelte/no-navigation-without-resolve -- `reviewHref` is resolved
				run: () => void goto(href)
			}
		]);
	});
	const allClear = $derived(checked > 0 && findings.data?.page.counts.needs_attention === 0);
</script>

{#snippet reviewLink()}
	<!-- eslint-disable svelte/no-navigation-without-resolve -- `reviewHref` is resolved -->
	<a
		href={reviewHref}
		class="inline-flex min-h-button-height w-fit items-center rounded-sm border-b border-chip-hover bg-chip px-4 font-medium text-text hover:bg-chip-hover"
		data-review
	>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{review.open}
	</a>
{/snippet}

<Surface
	title={shell.home}
	{summary}
	meta={lastChecked}
	open={Boolean(data.issue)}
	stacked
	current={data.issue && issue ? `${issue.package.name} ${issue.package.version}` : undefined}
>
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
					<!-- Exactly two setup actions; the registry one stays a link (DW-107). -->
					<div class="flex flex-col items-start gap-4 px-list-gutter pb-6">
						<a
							href={resolve('/settings/connections')}
							class="inline-flex rounded-sm bg-primary px-4 py-2 font-medium text-primary-foreground hover:bg-lime-hover"
						>
							{connections.connectRegistry}
						</a>
						<InstallAgent />
					</div>
				{/if}
				{#if loaded.checking.active}
					<CheckingBand
						checked={coverage.scanned}
						total={coverage.in_scope}
						waiting={coverage.waiting}
						percent={percent(coverage.scanned, coverage.in_scope)}
						estimate={estimate(loaded.checking.estimate_seconds)}
						rechecking={loaded.checking.reevaluating}
					/>
				{/if}
				<!-- Before anything is checked, zero issues would claim what is unknown. -->
				{#if coverage.scanned > 0}
					<div class="pt-6 pb-8">
						<Loaded query={findings}>
							{#snippet skeleton()}
								<div class="flex flex-col gap-3 px-list-gutter">
									<Skeleton class="h-5 w-40" />
									<Skeleton class="h-12 w-full" />
								</div>
							{/snippet}
							{#snippet children(list)}
								{#if list.page.counts.needs_attention > 0}
									<NeedsAttention
										rows={list.items}
										total={list.page.counts.needs_attention}
										selectedId={issue?.id}
									/>
								{/if}
								<OpenIssues counts={list.page.counts} {reviewer} />
							{/snippet}
						</Loaded>
					</div>
				{/if}
			{/snippet}
		</Loaded>
	{/snippet}
	{#if answer && connected}
		{#if issue && checked > 0}
			<IssueOverview
				{issue}
				loaded={enrichmentLoaded(answer)}
				children={reviewer ? reviewLink : undefined}
			/>
		{:else if allClear && findings.data}
			<AllClear
				heading={nothingNeedsYou(answer)}
				counts={findings.data.page.counts}
				{checked}
				waiting={answer.provenance.coverage.waiting}
				percent={percent(checked, answer.provenance.coverage.in_scope)}
			/>
		{/if}
		<AcrossAllSoftware
			posture={answer}
			open={checked > 0 ? findings.data?.page.counts.open : undefined}
		/>
		<FreshnessStrip
			items={freshnessItems(answer)}
			sourcesHref={resolve('/settings/sources')}
			action={canManage(data.user?.role) && hasBundle(answer)
				? { label: home.importBundle, href: resolve('/settings/sources') }
				: undefined}
		/>
	{:else if posture.isPending}
		<div class="flex flex-col gap-3 px-detail-cell-x pt-6" aria-busy="true">
			<Skeleton class="h-5 w-48" />
			<Skeleton class="size-14 rounded-full" />
		</div>
	{/if}
</Surface>
