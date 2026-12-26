<!-- The selected issue (FR12, UX-DR9): Overview on Home, Review and History on Findings (Stories 5.4 and 5.5). The tab bar and what its end holds, the title, the record's first sentence with its source, severity, the Actively exploited pill with its KEV tag, the facts, what vendors say (Story 5.7, Review only), what the page adds (a Review link, the review panel) and the technical details, which also ask why the issue has its place in the order (Story 5.1). -->
<script lang="ts">
	import Activity from '@lucide/svelte/icons/activity';
	import Scale from '@lucide/svelte/icons/scale';
	import { resolve } from '$app/paths';
	import { createQuery } from '@tanstack/svelte-query';
	import { tick, type Snippet } from 'svelte';
	import SeverityMarker from '$lib/design/SeverityMarker.svelte';
	import StatusChip from '$lib/design/StatusChip.svelte';
	import TechnicalDetails from '$lib/design/TechnicalDetails.svelte';
	import { ageWords, pieces } from '$lib/messages/home';
	import { GROUP_WORDS, issueList, issues, SOURCE_TERMS, SOURCE_WORDS } from '$lib/messages/issues';
	import { reviewFacts, reviewScope } from '$lib/messages/review';
	import { history as historyWords } from '$lib/messages/trail';
	import type { EnrichmentLoaded } from '$lib/posture/posture';
	import IssueHistory from './IssueHistory.svelte';
	import { findingKey, fixWords, loadFinding, settled, type FindingGroup } from './issues';
	import OwnDecisions from './OwnDecisions.svelte';
	import { exposureQuery, whatToDo } from './review';
	import VendorClaims from './VendorClaims.svelte';

	let {
		issue,
		loaded,
		tab = 'overview',
		history = $bindable(false),
		end,
		children
	}: {
		issue: FindingGroup;
		loaded: EnrichmentLoaded;
		/** The first tab and its facts: Overview on Home, Review on Findings, where History follows it. */
		tab?: 'overview' | 'review';
		/** History shows in place of the first tab, whose answers stay. */
		history?: boolean;
		/** The end of the tab bar: the position and its keys on Findings. */
		end?: Snippet;
		/** Between the facts and the technical details; absent for an auditor. */
		children?: Snippet;
	} = $props();

	// ponytail: no poll, as each read ranks the whole fleet (DW-109); a new selection, a changed row or
	// window focus asks again after 10 s, so between them the position can be behind the list.
	const finding = createQuery(() => ({
		queryKey: findingKey(issue),
		queryFn: ({ signal }) => loadFinding(settled(signal), issue.id),
		// A deep link to an issue off the page has just read the same answer.
		staleTime: 10_000
	}));
	const title = $derived(`${issue.package.name} ${issue.package.version}`);
	// As in the Software detail, the age counts from when the answer was read.
	const checked = $derived(
		finding.data?.checked_at
			? ageWords(Math.max(0, (finding.dataUpdatedAt - Date.parse(finding.data.checked_at)) / 1_000))
			: undefined
	);

	const tabs = $derived([
		{
			id: 'issue-tab',
			panel: 'issue-panel',
			label: tab === 'review' ? issueList.review : issues.overview,
			history: false
		},
		...(tab === 'review'
			? [
					{
						id: 'issue-history-tab',
						panel: 'issue-history',
						label: historyWords.tab,
						history: true
					}
				]
			: [])
	]);
	let bar = $state<HTMLElement>();
	/** The keys of a tab list: the arrows go round, Home and End go to the ends; the focus follows. */
	async function move(event: KeyboardEvent) {
		// Alt and an arrow, or Command and one, are Back and Forward of the browser.
		if (event.altKey || event.ctrlKey || event.metaKey) return;
		const at = tabs.findIndex((item) => item.history === history);
		const to = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: -1 }[event.key];
		if (to === undefined || tabs.length === 1) return;
		event.preventDefault();
		history = tabs.at(to % tabs.length)?.history ?? false;
		await tick();
		bar?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
	}
</script>

<!-- NOTE: Exposure arrives with Story 6.3; How to fix and Details wait for UX (EXPERIENCE Open item 14). -->
<section aria-label={title} data-issue-overview>
	<!-- On a narrow screen the end wraps under the tabs. -->
	<div class="flex flex-wrap border-b border-rule">
		<div bind:this={bar} role="tablist" aria-label={issues.tabs} class="flex min-h-tab-height">
			{#each tabs as item (item.id)}
				{@const current = item.history === history}
				<button
					type="button"
					role="tab"
					id={item.id}
					aria-selected={current}
					aria-controls={item.panel}
					tabindex={current ? 0 : -1}
					class={[
						'px-6.5 text-15 font-semibold -outline-offset-2',
						current
							? 'bg-forest text-on-forest focus-visible:outline-lime dark:inset-ring dark:inset-ring-forest-2'
							: 'text-text-2 hover:bg-row-hover'
					]}
					onclick={() => (history = item.history)}
					onkeydown={move}
				>
					{item.label}
				</button>
			{/each}
		</div>
		{@render end?.()}
	</div>
	<!-- Focused after Save and next, so `J` and `K` work on (Story 5.4). -->
	<h2 tabindex="-1" class="mx-detail-cell-x mt-detail-cell-y text-24 font-semibold text-text">
		{issue.package.name} <span class="font-normal text-text-3">{issue.package.version}</span>
	</h2>
	{#if history}
		<div role="tabpanel" id="issue-history" aria-labelledby="issue-history-tab">
			<IssueHistory id={issue.id} />
		</div>
	{/if}
	<!-- Hidden, not removed: the answers that are not saved stay while the reader looks at History. -->
	<div
		role="tabpanel"
		id="issue-panel"
		aria-labelledby="issue-tab"
		hidden={history}
		class="flex flex-col gap-4 px-detail-cell-x pt-4 pb-detail-cell-y"
	>
		{#if issue.sentence}
			<div class="flex max-w-[58ch] flex-col gap-1" data-sentence>
				<p class="text-15 text-text-2">{issue.sentence.text}</p>
				<p class="text-12 text-text-3">
					{SOURCE_WORDS[issue.sentence.source]} · {SOURCE_TERMS[issue.sentence.source]} · {issues.retrieved(
						issue.sentence.retrieved_at
					)}
				</p>
			</div>
		{/if}
		<div class="flex flex-wrap items-center gap-3 text-14">
			{#if issue.group === 'licence'}
				<span class="inline-flex items-center gap-1.5 text-text-2">
					<Scale class="size-4" aria-hidden="true" />{GROUP_WORDS.licence}
				</span>
			{:else}
				<SeverityMarker level={issue.group} />
			{/if}
			{#if issue.kev}
				<span
					class="inline-flex items-center gap-1.5 rounded-pill bg-clay-wash px-2.5 py-0.5 font-medium text-clay"
				>
					<Activity class="size-3.5" aria-hidden="true" />{issues.exploited}
				</span>
				<span
					class="rounded-xs bg-chip px-1.5 py-0.5 font-mono text-12 leading-none text-text-2"
					data-kev-tag
				>
					{issues.kevTag}
				</span>
			{/if}
		</div>
		<dl
			class="grid grid-cols-1 gap-x-4 gap-y-3 text-15 break-words sm:grid-cols-[8rem_minmax(0,1fr)]"
		>
			<dt class="text-text-2">{issues.vulnerability}</dt>
			<dd class="font-mono text-14 text-text">{issue.vulnerability_id}</dd>
			{#if tab === 'review'}
				<dt class="text-text-2">{reviewFacts.exposure}</dt>
				<dd class="flex flex-wrap gap-x-3 text-text">
					{reviewFacts.places(issue.places)}
					<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve('/exposure') with its query -->
					<a
						href="{resolve('/exposure')}{exposureQuery(issue)}"
						class="font-medium text-forest-ink underline underline-offset-2"
					>
						<!-- eslint-enable svelte/no-navigation-without-resolve -->
						{reviewFacts.seeMap}
					</a>
				</dd>
				<dt class="text-text-2">{reviewFacts.whatToDo}</dt>
				<dd class="text-text">{whatToDo(issue)}</dd>
			{:else}
				<dt class="text-text-2">{issues.foundIn}</dt>
				<dd class="text-text">{pieces(issue.places)}</dd>
				<dt class="text-text-2">{issues.theFix}</dt>
				<dd class="text-text">{fixWords(issue.fix)}</dd>
			{/if}
			<dt class="text-text-2">{issues.reviewStatus}</dt>
			<dd class="flex flex-col items-start gap-1.5" data-review-status>
				<StatusChip status={issue.triage_status} mixed={issue.mixed} places={issue.places} />
				{#if tab === 'review'}
					<!-- The finding-wide status is the chip itself while no place differs. -->
					{#if issue.decision || issue.mixed > 0}
						<p class="flex flex-wrap items-center gap-x-3 gap-y-1 text-14 text-text">
							<span class="font-semibold">{reviewScope.all}</span>
							{#if issue.mixed > 0}
								<StatusChip status={issue.triage_status} />
							{/if}
						</p>
					{/if}
					{#if issue.decision}
						<p class="text-14 text-text-2">
							{reviewFacts.decided(issue.decision.author, issue.decision.decided_at)}
						</p>
						{#if issue.decision.justification}
							<p class="max-w-[58ch] text-14 break-words whitespace-pre-wrap text-text">
								{issue.decision.justification}
							</p>
						{/if}
					{/if}
					{#if issue.own_decisions > 0}
						<OwnDecisions {issue} />
					{/if}
				{/if}
			</dd>
		</dl>
		{#if tab === 'review' && finding.data?.vendor_claims?.length}
			<VendorClaims claims={finding.data.vendor_claims} issue={finding.data.issue} />
		{/if}
		{@render children?.()}
		<TechnicalDetails
			{issue}
			{loaded}
			order={finding.data?.order}
			orderFailed={finding.isError && !finding.data}
			{checked}
		/>
	</div>
</section>
