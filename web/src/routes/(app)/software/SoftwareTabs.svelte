<!-- Software detail (UX-DR25): the tab bar Overview · Findings N · Packages N · Audit trail, and the open tab; the list tabs are standard rows with the shared pager. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { createQuery, type CreateMutationResult } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import Pager from '$lib/design/Pager.svelte';
	import { keepPage } from '$lib/design/pager';
	import VexExport from '$lib/issues/VexExport.svelte';
	import { reviewedCount } from '$lib/issues/vex';
	import { number } from '$lib/messages/home';
	import { software } from '$lib/messages/software';
	import { trail as words } from '$lib/messages/trail';
	import { endOfLifeRow, endOfLifeSource } from '$lib/software/end-of-life';
	import {
		OVERVIEW_ENTRIES,
		OVERVIEW_ISSUES,
		PAGE_SIZE,
		artifactPartKey,
		loadArtifactIssues,
		loadAuditTrail,
		loadPackages,
		title,
		type ArtifactDetail,
		type Tab
	} from '$lib/software/software';
	import ItemTrail from '$lib/trail/ItemTrail.svelte';
	import IssueRows from './IssueRows.svelte';
	import SoftwareOverview from './SoftwareOverview.svelte';

	let {
		detail,
		tab,
		now,
		reported = false,
		reviewer = false,
		check
	}: {
		detail: ArtifactDetail;
		tab: Tab;
		now: number;
		/** Any cluster agent has reported (Story 3.5). */
		reported?: boolean;
		/** The user may review: an analyst or admin (Story 5.4). */
		reviewer?: boolean;
		check?: CreateMutationResult<void, Error, string>;
	} = $props();

	const id = $derived(detail.id);
	let cursor = $state<string | undefined>();
	// Another piece of software or tab starts its list on the first page; a refetch of the same one does not.
	$effect(() => {
		void id;
		void tab;
		cursor = undefined;
	});

	const issuesPart = $derived(tab === 'issues' ? 'issues' : 'first-issues');
	const issues = createQuery(() => ({
		queryKey: artifactPartKey(id, issuesPart, cursor),
		queryFn: () =>
			loadArtifactIssues(
				globalThis.fetch,
				id,
				tab === 'issues' ? PAGE_SIZE : OVERVIEW_ISSUES,
				tab === 'issues' ? cursor : undefined
			),
		enabled: tab === 'issues' || (tab === 'overview' && detail.state === 'checked'),
		placeholderData: keepPage(artifactPartKey(id, issuesPart).slice(0, -1))
	}));
	const packages = createQuery(() => ({
		queryKey: artifactPartKey(id, 'packages', cursor),
		queryFn: () => loadPackages(globalThis.fetch, id, cursor),
		enabled: tab === 'packages',
		placeholderData: keepPage(artifactPartKey(id, 'packages').slice(0, -1))
	}));
	const trailPart = $derived(tab === 'audit-trail' ? 'audit-trail' : 'latest');
	const trail = createQuery(() => ({
		queryKey: artifactPartKey(id, trailPart, cursor),
		queryFn: () =>
			loadAuditTrail(
				globalThis.fetch,
				id,
				tab === 'audit-trail' ? PAGE_SIZE : OVERVIEW_ENTRIES,
				tab === 'audit-trail' ? cursor : undefined
			),
		enabled: tab === 'overview' || tab === 'audit-trail',
		placeholderData: keepPage(artifactPartKey(id, trailPart).slice(0, -1))
	}));

	const TABS: { tab: Tab; label: string; count?: number }[] = $derived([
		{ tab: 'overview', label: software.overview },
		{ tab: 'issues', label: software.issuesTab, count: detail.issues },
		{ tab: 'packages', label: software.packagesTab, count: detail.package_count },
		{ tab: 'audit-trail', label: software.auditTrail }
	]);
	const href = (to: Tab) =>
		`${resolve('/software')}?software=${encodeURIComponent(id)}${to === 'overview' ? '' : `&tab=${to}`}`;
	const empty = 'px-detail-cell-x py-detail-cell-y text-14 text-text-2';
</script>

{#snippet rowsSkeleton()}
	<div class="flex flex-col gap-3 px-detail-cell-x py-detail-cell-y">
		<Skeleton class="h-5 w-56 max-w-full" />
		<Skeleton class="h-12 w-full" />
	</div>
{/snippet}

<section aria-label={`${detail.name} ${detail.version ?? ''}`.trim()} data-software-detail>
	<nav aria-label={software.tabs} class="flex h-tab-height border-b border-rule">
		{#each TABS as item (item.tab)}
			{@const current = item.tab === tab}
			<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/software') with the selection query -->
			<a
				href={href(item.tab)}
				data-sveltekit-noscroll
				aria-current={current ? 'page' : undefined}
				class={[
					'flex items-center gap-1.5 px-6.5 text-15 font-semibold -outline-offset-2',
					current
						? 'bg-forest text-on-forest focus-visible:outline-lime dark:inset-ring dark:inset-ring-forest-2'
						: 'text-text-2 hover:bg-row-hover'
				]}
			>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
				{item.label}
				{#if item.count !== undefined}
					<span class={['font-normal', current ? 'text-sage' : 'text-text-3']}>
						{number(item.count)}
					</span>
				{/if}
			</a>
		{/each}
	</nav>
	{#if tab === 'overview'}
		<SoftwareOverview
			{detail}
			issues={issues.data}
			latest={trail.data?.items}
			{now}
			{reported}
			{reviewer}
			{check}
		/>
	{:else if tab === 'issues'}
		<Loaded query={issues}>
			{#snippet skeleton()}{@render rowsSkeleton()}{/snippet}
			{#snippet children(list)}
				{#if list.items.length === 0}<p class={empty}>{software.noIssuesListed}</p>{/if}
				<IssueRows rows={list.items} />
				<Pager
					total={list.page.total}
					shown={list.items.length}
					pageSize={PAGE_SIZE}
					next={list.page.next_cursor}
					bind:cursor
				/>
			{/snippet}
		</Loaded>
		{#if issues.data}
			{#key id}
				<div class="px-detail-cell-x py-detail-cell-y">
					<VexExport
						reviewed={reviewedCount(issues.data.page.matching.statuses)}
						software={{ id, title: title(detail) }}
					/>
				</div>
			{/key}
		{/if}
	{:else if tab === 'packages'}
		<Loaded query={packages}>
			{#snippet skeleton()}{@render rowsSkeleton()}{/snippet}
			{#snippet children(list)}
				{#if list.items.length === 0}<p class={empty}>{software.noPackagesListed}</p>{/if}
				{#each list.items as item (`${item.name}@${item.version}@${item.type}@${item.purl ?? ''}`)}
					{@const source = endOfLifeSource(item.end_of_life)}
					<div class="flex flex-col gap-1 border-t border-rule px-detail-cell-x py-row-y">
						<p class="truncate text-15 font-semibold text-text">
							{item.name} <span class="font-normal text-text-3">{item.version}</span>
						</p>
						<p class="text-14 break-all text-text-2">
							{item.type}{#if item.purl}<span class="text-text-3"> · </span><span
									class="font-mono text-13"
								>
									{item.purl}
								</span>{/if}
						</p>
						<p class="text-14 text-text-2" data-end-of-life>
							{endOfLifeRow(item.end_of_life)}{#if source}<span class="text-text-3"> · </span><span
									class="text-13 text-text-3"
								>
									{source}
								</span>{/if}
						</p>
					</div>
				{/each}
				<Pager
					total={list.page.total}
					shown={list.items.length}
					pageSize={PAGE_SIZE}
					next={list.page.next_cursor}
					bind:cursor
				/>
			{/snippet}
		</Loaded>
	{:else}
		<ItemTrail query={trail} subject={`artifact:${id}`} empty={words.noEntries} {now} bind:cursor />
	{/if}
</section>
