<!-- The selected issue on Home (FR12, UX-DR9): a tab bar with Overview only, the title, the record's first sentence with its source, severity, the Actively exploited pill with its KEV tag, the facts and the technical details, which also ask why the issue has its place in the order (Story 5.1). -->
<script lang="ts">
	import Activity from '@lucide/svelte/icons/activity';
	import Circle from '@lucide/svelte/icons/circle';
	import Scale from '@lucide/svelte/icons/scale';
	import { createQuery } from '@tanstack/svelte-query';
	import SeverityMarker from '$lib/design/SeverityMarker.svelte';
	import TechnicalDetails from '$lib/design/TechnicalDetails.svelte';
	import { findingKey, fixWords, loadFinding, type FindingGroup } from '$lib/issues/issues';
	import { REVIEW_STATUSES } from '$lib/messages/catalogue';
	import { pieces } from '$lib/messages/home';
	import { GROUP_WORDS, issues, SOURCE_TERMS, SOURCE_WORDS } from '$lib/messages/issues';
	import type { EnrichmentLoaded } from '$lib/posture/posture';

	let { issue, loaded }: { issue: FindingGroup; loaded: EnrichmentLoaded } = $props();

	// ponytail: no poll, as each read ranks the whole fleet (DW-109); a new selection, a changed row or
	// window focus asks again, so between them the position can be behind the list.
	const finding = createQuery(() => ({
		queryKey: findingKey(issue),
		queryFn: () => loadFinding(globalThis.fetch, issue.id)
	}));
	const title = $derived(`${issue.package.name} ${issue.package.version}`);
</script>

<!-- NOTE: Exposure arrives with Story 6.3; How to fix and Details wait for UX (EXPERIENCE Open item 14). -->
<section aria-label={title} data-issue-overview>
	<div role="tablist" aria-label={issues.tabs} class="flex h-tab-height border-b border-rule">
		<button
			type="button"
			role="tab"
			id="issue-tab-overview"
			aria-selected="true"
			aria-controls="issue-panel-overview"
			class="bg-forest px-6.5 text-15 font-semibold text-on-forest focus-visible:outline-lime"
		>
			{issues.overview}
		</button>
	</div>
	<div
		role="tabpanel"
		id="issue-panel-overview"
		aria-labelledby="issue-tab-overview"
		class="flex flex-col gap-4 px-detail-cell-x py-detail-cell-y"
	>
		<h2 class="text-24 font-semibold text-text">
			{issue.package.name} <span class="font-normal text-text-3">{issue.package.version}</span>
		</h2>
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
			<dt class="text-text-2">{issues.foundIn}</dt>
			<dd class="text-text">{pieces(issue.places)}</dd>
			<dt class="text-text-2">{issues.theFix}</dt>
			<dd class="text-text">{fixWords(issue.fix)}</dd>
			<dt class="text-text-2">{issues.reviewStatus}</dt>
			<dd>
				<span
					class="inline-flex items-center gap-1.5 rounded-sm bg-chip px-2 py-0.5 text-13 text-text-2"
					data-status-chip
				>
					<Circle class="size-3.5" aria-hidden="true" />{REVIEW_STATUSES[issue.triage_status]}
				</span>
			</dd>
		</dl>
		<TechnicalDetails
			{issue}
			{loaded}
			order={finding.data?.order}
			orderFailed={finding.isError && !finding.data}
		/>
	</div>
</section>
