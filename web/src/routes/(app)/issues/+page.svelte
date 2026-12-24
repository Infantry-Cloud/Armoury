<!-- Issues (FR13, UX-DR26, UX-DR38): the summary line, the filters, 25 issues a page by severity group and the gap rows; the selected issue's Review tab. The URL holds the filters and the issue. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { onDestroy, tick, untrack } from 'svelte';
	import { registerActions } from '$lib/command/registry';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import InlineError from '$lib/design/InlineError.svelte';
	import Kbd from '$lib/design/Kbd.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import Pager, { keepPage, nextPage, previousPage, type Trail } from '$lib/design/Pager.svelte';
	import Surface from '$lib/design/Surface.svelte';
	import { errorMessage } from '$lib/envelope';
	import {
		groupRows,
		issuesKey,
		issuesQuery,
		loadIssues,
		PAGE_SIZE,
		scopeWords,
		type Filters,
		type MatchingCounts
	} from '$lib/issues/filters';
	import IssueOverview from '$lib/issues/IssueOverview.svelte';
	import {
		abortable,
		findingKey,
		loadFinding,
		loadFindings,
		needsAttentionKey,
		surfaceSummary,
		type FindingDetail
	} from '$lib/issues/issues';
	import { keys, shell } from '$lib/messages/catalogue';
	import { issueList } from '$lib/messages/issues';
	import Gaps from '$lib/posture/Gaps.svelte';
	import { enrichmentLoaded, loadPosture, pollInterval, postureKey } from '$lib/posture/posture';
	import { isNotFound } from '$lib/software/software';
	import IssueEmpty from './IssueEmpty.svelte';
	import IssueFilters from './IssueFilters.svelte';
	import IssueGroups from './IssueGroups.svelte';

	let { data } = $props();

	const queryClient = useQueryClient();
	// Where the last action goes, before the URL follows: a navigation reads the session, so a quick next action would start from the old place.
	type Target = { filters: Filters; issue: string | null };
	let ahead = $state.raw<Target>();
	const filters = $derived((ahead ?? data).filters);
	const named = $derived((ahead ?? data).issue);
	const listOf = $derived(JSON.stringify(issuesKey(filters)));

	// The page of the list named `of`: another filter starts at page 1 without a request for a mixed page.
	// `land`: `J` or `K` turned the page and selects this row when it loads.
	type Place = Trail & { of: string; land?: 'first' | 'last' };
	let place = $state<Place>({ of: '', visited: [] });
	const trail = $derived<Place>(place.of === listOf ? place : { of: listOf, visited: [] });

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
	const found = createQuery(() => ({
		queryKey: issuesKey(filters, trail.cursor),
		queryFn: ({ signal }) => loadIssues(abortable(signal), filters, trail.cursor),
		enabled: !posture.data || checked > 0,
		placeholderData: keepPage(issuesKey(filters).slice(0, -1)),
		refetchInterval: pollInterval(posture.data)
	}));
	const rows = $derived(found.data?.items ?? []);
	// The filters keep their last counts while the next list loads.
	let lastMatching = $state<MatchingCounts>();
	$effect(() => {
		if (found.data) lastMatching = found.data.page.matching;
	});
	const matching = $derived(found.data?.page.matching ?? lastMatching);

	// A link can name an issue that is not on this page: its detail comes by ID, and a 404 falls back to the first row.
	const listed = $derived(rows.find((row) => row.id === named));
	const away = $derived(
		named !== null && !listed && found.data !== undefined && !trail.land ? named : undefined
	);
	const byId = createQuery<FindingDetail>(() => ({
		queryKey: ['findings', 'detail', away ?? ''],
		queryFn: async ({ signal }) => {
			const detail = await loadFinding(abortable(signal), away ?? '');
			queryClient.setQueryData(findingKey(detail.issue), detail);
			return detail;
		},
		enabled: away !== undefined,
		// The issue was on the last page: its detail stays while it is read again.
		placeholderData: () =>
			queryClient
				.getQueriesData<FindingDetail>({ queryKey: ['findings', 'detail', away ?? ''] })
				.find(([, detail]) => detail?.issue.id === away)?.[1]
	}));
	const gone = $derived(away !== undefined && isNotFound(byId.error));
	const issue = $derived(
		listed ?? (away === undefined || gone ? rows[0] : (byId.data?.issue ?? undefined))
	);
	const index = $derived(rows.findIndex((row) => row.id === issue?.id));
	const position = $derived(
		index < 0 || found.isPlaceholderData ? undefined : trail.visited.length * PAGE_SIZE + index + 1
	);
	const summary = $derived(surfaceSummary(posture.data, fleet, attention.isPending));

	const to = (query: string) => `${resolve('/issues')}${query}`;

	/** Shows `target` at once; the URL follows. `replace` adds no history entry. */
	async function go(target: Target, replace = false) {
		ahead = target;
		const query = issuesQuery(target.filters, target.issue ?? undefined);
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- `to` resolves the path
		await goto(to(query), { replaceState: replace, keepFocus: true, noScroll: true });
		if (ahead === target) ahead = undefined;
	}
	const apply = (next: Filters, typed = false) => void go({ filters: next, issue: null }, typed);

	let field = $state<HTMLInputElement>();
	let column = $state<HTMLElement>();

	async function select(id: string) {
		// No history entry for each key press: Back leaves the walk, not one row of it.
		void go({ filters, issue: id }, true);
		await tick();
		column?.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' });
	}

	async function search() {
		// Below 1024px an open issue hides the list and its field.
		if (field && !field.checkVisibility()) {
			void go({ filters, issue: null });
			await tick();
		}
		field?.focus();
		field?.select();
	}

	/** Selects the issue `by` places on; past an end of the page it turns the page, past an end of the list it does nothing. */
	function step(by: 1 | -1) {
		if (!found.data || found.isPlaceholderData || trail.land) return;
		// The detail is of an issue that is not on this page: `J` starts at the first row.
		if (index < 0 && by === -1) return;
		const row = rows[index + by];
		if (row) return void select(row.id);
		const next = found.data.page.next_cursor;
		const more = trail.visited.length * PAGE_SIZE + rows.length < found.data.page.total;
		if (by === 1 && next && more) {
			place = { ...nextPage(trail, next), of: listOf, land: 'first' };
		} else if (by === -1 && trail.visited.length > 0) {
			place = { ...previousPage(trail), of: listOf, land: 'last' };
		}
	}
	$effect(() => {
		if (!trail.land || !found.data || found.isPlaceholderData) return;
		const row = trail.land === 'first' ? rows[0] : rows.at(-1);
		untrack(() => {
			place = { ...trail, land: undefined };
			if (row) void select(row.id);
		});
	});

	// The list shrank, so this page is past its end: back to the first one.
	$effect(() => {
		const past =
			trail.visited.length > 0 && !found.isPlaceholderData && found.data?.items.length === 0;
		if (past) untrack(() => (place = { of: listOf, visited: [] }));
	});

	onDestroy(
		registerActions([
			{ id: 'list.next', label: issueList.nextIssue, group: 'actions', run: () => step(1) },
			{
				id: 'list.previous',
				label: issueList.previousIssue,
				group: 'actions',
				run: () => step(-1)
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

{#snippet end()}
	{#if position !== undefined && found.data}
		<p class="ml-auto flex items-center gap-2 px-detail-cell-x text-13 text-text-2" data-position>
			{issueList.position(position, found.data.page.total)}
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
	open={Boolean(named)}
	current={named && issue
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
									groups={groupRows(answer.items, answer.page.matching.groups, filters.group)}
									{filters}
									selectedId={issue?.id}
								/>
								<Pager
									total={answer.page.total}
									shown={answer.items.length}
									pageSize={PAGE_SIZE}
									next={answer.page.next_cursor}
									bind:cursor={
										() => trail.cursor, (cursor) => (place = { ...trail, cursor, land: undefined })
									}
									bind:visited={
										() => trail.visited,
										(visited) => (place = { ...trail, visited, land: undefined })
									}
								/>
							{/snippet}
						</Loaded>
					</div>
				{/if}
				<Gaps posture={loaded} />
			{/snippet}
		</Loaded>
	{/snippet}
	{#if posture.data && checked > 0}
		{#if issue}
			<!-- Beside a long list, the detail stays in view while the keys move through the rows. -->
			<div class="lg:sticky lg:top-0 lg:max-h-screen lg:overflow-y-auto">
				<IssueOverview
					{issue}
					loaded={enrichmentLoaded(posture.data)}
					tab={issueList.review}
					{end}
				/>
			</div>
		{:else if away !== undefined && byId.isError && !gone}
			<InlineError
				message={errorMessage(byId.error)}
				onRetry={() => byId.refetch({ cancelRefetch: false })}
			/>
		{:else if found.isPending || (away !== undefined && byId.isPending)}
			<div class="flex flex-col gap-3 px-detail-cell-x pt-6" aria-busy="true">
				<Skeleton class="h-5 w-48" />
				<Skeleton class="h-24 w-full" />
			</div>
		{/if}
	{/if}
</Surface>
