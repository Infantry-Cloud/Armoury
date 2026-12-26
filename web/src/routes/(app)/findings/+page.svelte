<!-- Findings (FR13, UX-DR26, UX-DR38): the summary line, the filters, 25 issues a page by severity group and the gap rows; the selected issue's Review tab with the review panel (Story 5.4) and its History (Story 5.5). The URL holds the filters and the issue; `walk.svelte.ts` goes through the list. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { createQuery } from '@tanstack/svelte-query';
	import { onDestroy, tick } from 'svelte';
	import { permits, registerActions } from '$lib/command/registry';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import InlineError from '$lib/design/InlineError.svelte';
	import Kbd from '$lib/design/Kbd.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import Pager from '$lib/design/Pager.svelte';
	import Surface from '$lib/design/Surface.svelte';
	import { errorMessage } from '$lib/envelope';
	import {
		groupRows,
		issuesQuery,
		PAGE_SIZE,
		scopeWords,
		type Filters,
		type MatchingCounts
	} from '$lib/issues/filters';
	import IssueOverview from '$lib/issues/IssueOverview.svelte';
	import { loadFindings, needsAttentionKey, surfaceSummary } from '$lib/issues/issues';
	import ReviewPanel from '$lib/issues/ReviewPanel.svelte';
	import VexExport from '$lib/issues/VexExport.svelte';
	import { keys, shell } from '$lib/messages/catalogue';
	import { issueList } from '$lib/messages/issues';
	import Gaps from '$lib/posture/Gaps.svelte';
	import { enrichmentLoaded, loadPosture, pollInterval, postureKey } from '$lib/posture/posture';
	import IssueEmpty from './IssueEmpty.svelte';
	import IssueFilters from './IssueFilters.svelte';
	import IssueGroups from './IssueGroups.svelte';
	import { createWalk } from './walk.svelte';

	let { data } = $props();

	const posture = createQuery(() => ({
		queryKey: postureKey,
		queryFn: () => loadPosture(globalThis.fetch),
		refetchInterval: (query) => pollInterval(query.state.data)
	}));
	const checked = $derived(posture.data?.provenance.coverage.scanned ?? 0);
	// Home's entry, so the summary line, the Needs attention option and the badge hold one number.
	const attention = createQuery(() => ({
		queryKey: needsAttentionKey,
		queryFn: () => loadFindings(globalThis.fetch),
		refetchInterval: pollInterval(posture.data)
	}));
	const fleet = $derived(attention.data?.page.counts);
	let field = $state<HTMLInputElement>();
	let column = $state<HTMLElement>();
	let detail = $state<HTMLElement>();
	const walk = createWalk({
		url: () => data,
		enabled: () => !posture.data || checked > 0,
		pollInterval: () => pollInterval(posture.data),
		reveal: () => column?.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' }),
		arrive() {
			detail?.scrollTo({ top: 0 });
			detail?.querySelector('h2')?.focus();
		}
	});
	const { found, byId } = walk;
	const filters = $derived(walk.filters);
	const issue = $derived(walk.issue);
	// The filters keep their last counts while the next list loads.
	let lastMatching = $state<MatchingCounts>();
	$effect(() => {
		if (found.data) lastMatching = found.data.page.matching;
	});
	const matching = $derived(found.data?.page.matching ?? lastMatching);

	// A new selection opens Review again.
	let history = $state(false);
	const issueId = $derived(issue?.id);
	$effect(() => {
		void issueId;
		history = false;
	});

	const reviewer = $derived(permits(data.user?.role, 'analyst'));
	const summary = $derived(surfaceSummary(posture.data, fleet, attention.isPending));

	const to = (query: string) => `${resolve('/findings')}${query}`;
	const apply = (next: Filters, typed = false) =>
		void walk.go({ filters: next, issue: null }, typed);

	async function search() {
		// Below 1024px an open issue hides the list and its field.
		if (field && !field.checkVisibility()) {
			void walk.go({ filters, issue: null });
			await tick();
		}
		field?.focus();
		field?.select();
	}

	onDestroy(
		registerActions([
			{ id: 'list.next', label: issueList.nextIssue, group: 'actions', run: () => walk.step(1) },
			{
				id: 'list.previous',
				label: issueList.previousIssue,
				group: 'actions',
				run: () => walk.step(-1)
			},
			{
				id: 'list.search',
				label: issueList.search,
				group: 'actions',
				// After the palette, when it ran this, has returned the focus.
				run: () => setTimeout(search, 0)
			}
		])
	);

	const link = 'w-fit font-medium text-forest-ink underline-offset-2 hover:underline';
</script>

{#snippet rowsSkeleton()}
	<div class="flex flex-col gap-3 px-list-gutter py-6">
		<Skeleton class="h-5 w-32" />
		<Skeleton class="h-12 w-full" />
		<Skeleton class="h-12 w-full" />
		<Skeleton class="h-12 w-full" />
	</div>
{/snippet}

{#snippet panel()}
	{#if issue && data.user}
		{#key issue.id}
			<ReviewPanel
				{issue}
				username={data.user.username}
				from={walk.software}
				walk={walk.review}
				bind:history
			/>
		{/key}
	{/if}
{/snippet}

{#snippet end()}
	{#if walk.position}
		<p
			class="ml-auto flex items-center gap-2 px-detail-cell-x py-2 text-13 text-text-2"
			data-position
		>
			{issueList.position(walk.position.at, walk.position.total)}
			<span class="inline-flex gap-1" aria-hidden="true">
				<Kbd>{keys.caps.next}</Kbd><Kbd>{keys.caps.previous}</Kbd>
			</span>
		</p>
	{/if}
{/snippet}

<Surface
	title={shell.issues}
	{summary}
	width="w-list-width-issues"
	open={Boolean(walk.named)}
	navigation={walk.opened}
	current={walk.named && issue
		? `${issue.package.name} ${issue.package.version} ${issue.vulnerability_id}`
		: undefined}
>
	{#snippet list()}
		<Loaded query={posture} skeleton={rowsSkeleton}>
			{#snippet children(loaded)}
				{@const coverage = loaded.provenance.coverage}
				<!-- Before anything is checked, a list with no issue would claim what is unknown. -->
				{#if coverage.scanned > 0}
					<IssueFilters
						{filters}
						{matching}
						needsAttention={fleet?.needs_attention}
						bind:field
						{apply}
					/>
					<div class="flex flex-col gap-1 px-list-gutter pt-4 text-13 text-text-2">
						<!-- Outside the list, so that a new count is read out when it changes. -->
						<p class="break-words" aria-live="polite" data-scope>
							{found.data ? scopeWords(found.data.page.total, filters) : ''}
						</p>
						<p>{issueList.order}</p>
						{#if filters.group}
							<!-- eslint-disable svelte/no-navigation-without-resolve -- `to` resolves the path -->
							<a href={to(issuesQuery({ ...filters, group: undefined }))} class={link}>
								<!-- eslint-enable svelte/no-navigation-without-resolve -->
								{issueList.showAllGroups}
							</a>
						{/if}
					</div>
					<div bind:this={column} data-issue-list>
						<Loaded query={found} skeleton={rowsSkeleton}>
							{#snippet children(answer)}
								{#if answer.page.total === 0}
									<IssueEmpty {filters} checked={coverage.scanned} waiting={coverage.waiting} />
								{/if}
								<IssueGroups
									groups={groupRows(
										walk.rows,
										answer.page.matching.groups,
										filters.group,
										walk.matching
									)}
									{filters}
									selectedId={issue?.id}
								/>
								<Pager
									{...walk.pager(answer)}
									pageSize={PAGE_SIZE}
									bind:cursor={() => walk.trail.cursor, (cursor) => walk.page({ cursor })}
									bind:visited={() => walk.trail.visited, (visited) => walk.page({ visited })}
								/>
							{/snippet}
						</Loaded>
					</div>
					{#if fleet}
						<div class="px-list-gutter py-6">
							<!-- Below 1024px an open issue hides the list, and a failure with it. -->
							<VexExport decided={fleet.decided} show={() => walk.go({ filters, issue: null })} />
						</div>
					{/if}
				{/if}
				<Gaps posture={loaded} />
			{/snippet}
		</Loaded>
	{/snippet}
	{#if posture.data && checked > 0}
		{#if issue}
			<!-- Beside a long list, the detail stays in view while the keys move through the rows. -->
			<div bind:this={detail} class="lg:sticky lg:top-0 lg:max-h-screen lg:overflow-y-auto">
				<IssueOverview
					{issue}
					loaded={enrichmentLoaded(posture.data)}
					tab="review"
					bind:history
					{end}
					children={reviewer ? panel : undefined}
				/>
			</div>
		{:else if walk.away && byId.isError && !walk.gone}
			<InlineError
				message={errorMessage(byId.error)}
				onRetry={() => byId.refetch({ cancelRefetch: false })}
			/>
		{:else if found.isPending || (walk.away && byId.isPending)}
			<div class="flex flex-col gap-3 px-detail-cell-x pt-6" aria-busy="true">
				<Skeleton class="h-5 w-48" />
				<Skeleton class="h-24 w-full" />
			</div>
		{/if}
	{/if}
</Surface>
