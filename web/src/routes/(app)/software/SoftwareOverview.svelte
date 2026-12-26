<!-- Software Overview in UX-DR25 order: Info beside Packages over Where it runs; Findings (or why there are none to show); the Findings trend; the latest audit-trail entries. -->
<script lang="ts">
	import Clock from '@lucide/svelte/icons/clock';
	import type { CreateMutationResult } from '@tanstack/svelte-query';
	import Sparkline from '$lib/design/Sparkline.svelte';
	import { resolve } from '$app/paths';
	import { issuesQuery } from '$lib/issues/filters';
	import { statusAt } from '$lib/issues/issues';
	import { number } from '$lib/messages/home';
	import { review } from '$lib/messages/review';
	import { software } from '$lib/messages/software';
	import { trail } from '$lib/messages/trail';
	import { lastDeployedWords, runningPaths } from '$lib/software/deployment';
	import { endOfLifeCaveat, endOfLifeLines } from '$lib/software/end-of-life';
	import { issuesGap, type ArtifactDetail, type FindingList } from '$lib/software/software';
	import type { AuditEntry } from '$lib/trail/trail';
	import TrailRows from '$lib/trail/TrailRows.svelte';
	import IssueRows from './IssueRows.svelte';
	import SoftwareInfo from './SoftwareInfo.svelte';

	let {
		detail,
		issues,
		latest,
		now,
		reported = false,
		reviewer = false,
		check
	}: {
		detail: ArtifactDetail;
		/** The first issues; absent while they load. */
		issues?: FindingList;
		latest?: AuditEntry[];
		now: number;
		/** Any cluster agent has reported: without `deployment` the software cannot run. */
		reported?: boolean;
		/** The user may review: an analyst or admin (Story 5.4). */
		reviewer?: boolean;
		check?: CreateMutationResult<void, Error, string>;
	} = $props();

	const gap = $derived(issuesGap(detail, now));
	// ponytail: over the issues that the cell shows; a `status=untriaged` read finds a later one, at the cost of DW-109.
	const toReview = $derived(
		issues?.items.find((issue) => statusAt(issue) === 'untriaged') ?? issues?.items[0]
	);
	const trend = $derived(detail.issues_trend.map((point) => point.open));
	const packages = $derived(detail.packages);
	const paths = $derived(runningPaths(detail.locations));
	const endOfLife = $derived(endOfLifeLines(detail.packages));
	const endOfLifeStale = $derived(endOfLifeCaveat(detail));
	const cell = 'px-detail-cell-x py-detail-cell-y';
	const heading = 'text-17 font-semibold text-text';
</script>

<div class="grid border-b border-rule lg:grid-cols-[3fr_2fr]">
	<div class="{cell} border-rule lg:border-r">
		<SoftwareInfo {detail} {now} {reported} {check} />
	</div>
	<div class="flex flex-col">
		<section aria-labelledby="software-packages" class="{cell} border-b border-rule" data-packages>
			<h3 id="software-packages" class={heading}>{software.packagesTab}</h3>
			{#if detail.package_count !== undefined}
				<p class="mt-2 text-15 text-text">{software.packagesCount(packages.count)}</p>
				{#if packages.direct !== undefined && packages.indirect !== undefined}
					<p class="mt-1 text-14 text-text-2">
						{software.direct}
						{number(packages.direct)} · {software.indirect}
						{number(packages.indirect)}
					</p>
				{/if}
				<!-- Story 4.9: end of life in plain words, never a severity colour (O13, O14). -->
				<div data-end-of-life>
					{#each endOfLife as line, at (at)}
						<p class={['mt-1 text-14', at === 0 ? 'text-text-2' : 'text-text-3']}>{line}</p>
					{/each}
					{#if endOfLifeStale}
						<p class="mt-1 text-13 text-text-3" data-end-of-life-caveat>{endOfLifeStale}</p>
					{/if}
				</div>
			{:else}
				<p class="mt-2 text-14 text-text-3">{software.notCheckedYet}</p>
			{/if}
		</section>
		<section aria-labelledby="software-where" class={cell} data-where-it-runs>
			<h3 id="software-where" class={heading}>{software.whereItRuns}</h3>
			{#if paths.length > 0}
				<ul class="mt-2 flex flex-col gap-1 text-15 break-words text-text">
					{#each paths as path, at (at)}
						<!-- A quiet cluster's copies read as of its last heartbeat, in amber with the clock (Story 3.6). -->
						<li
							class={path.asOf ? 'flex items-center gap-1.5 text-amber' : undefined}
							data-as-of={path.asOf || undefined}
						>
							{#if path.asOf}<Clock class="size-3.5 shrink-0" aria-hidden="true" />{/if}
							{path.text}
						</li>
					{/each}
				</ul>
			{:else if detail.deployment}
				<p class="mt-2 text-14 text-text-2">{software.notSeenRunning}</p>
				<p class="mt-1 text-14 text-text-3">{lastDeployedWords(detail.deployment, now)}</p>
			{:else if reported && detail.type !== 'image'}
				<p class="mt-2 text-14 text-text-2">{software.notSeenRunning}</p>
			{:else}
				<p class="mt-2 text-14 text-text-2">{software.noAgent}</p>
			{/if}
		</section>
	</div>
</div>
<section aria-labelledby="software-issues" class="border-b border-rule" data-issues-cell>
	<h3 id="software-issues" class="{heading} px-detail-cell-x pt-detail-cell-y pb-3">
		{software.issuesCell}
		{#if !gap && detail.issues !== undefined}
			<span class="font-normal text-text-3">{software.open(detail.issues)}</span>
		{/if}
	</h3>
	{#if gap}
		<p class="max-w-[58ch] px-detail-cell-x pb-detail-cell-y text-14 text-text-2" data-issues-gap>
			{gap}
		</p>
	{:else if issues && issues.items.length > 0}
		<IssueRows rows={issues.items} software={detail.id} />
		{#if reviewer && toReview}
			<div class="border-t border-rule px-detail-cell-x pt-4 pb-detail-cell-y">
				<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the issue -->
				<a
					href="{resolve('/findings')}{issuesQuery(
						{ review: statusAt(toReview) === 'untriaged' ? 'not-reviewed' : 'all' },
						toReview.id,
						detail.id
					)}"
					class="inline-flex min-h-button-height items-center rounded-sm border-b border-chip-hover bg-chip px-4 font-medium text-text hover:bg-chip-hover"
					data-review
				>
					<!-- eslint-enable svelte/no-navigation-without-resolve -->
					{review.open}
				</a>
			</div>
		{/if}
	{:else if issues}
		<p class="px-detail-cell-x pb-detail-cell-y text-14 text-text-2">{software.noIssuesListed}</p>
	{/if}
</section>
{#if trend.length > 1}
	<section aria-labelledby="software-trend" class="{cell} border-b border-rule" data-trend>
		<h3 id="software-trend" class={heading}>{software.trendTitle}</h3>
		<p class="mt-1 text-14 text-text-2">
			{software.trend(detail.name, trend[0], trend[trend.length - 1])}
		</p>
		<div class="mt-3 max-w-80">
			<Sparkline
				values={trend}
				label={software.trend(detail.name, trend[0], trend[trend.length - 1])}
			/>
		</div>
	</section>
{/if}
<section aria-labelledby="software-trail" class="pb-detail-cell-y" data-latest-trail>
	<h3 id="software-trail" class="{heading} px-detail-cell-x pt-detail-cell-y">
		{software.latestTrail}
	</h3>
	<p class="px-detail-cell-x pb-3 text-13 text-text-3">{trail.neverEdited}</p>
	{#if latest && latest.length > 0}
		<TrailRows entries={latest} {now} />
	{:else if latest}
		<p class="px-detail-cell-x text-14 text-text-2">{trail.noEntries}</p>
	{/if}
</section>
