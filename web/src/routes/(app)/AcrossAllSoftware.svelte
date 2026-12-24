<!-- Home's "Across all software" band: the Checked gauge, the uniformity claim under it (O18), Open findings over 30 days and the coverage-gap rows. -->
<script lang="ts">
	import Sparkline from '$lib/design/Sparkline.svelte';
	import { deltaWords, trendDays } from '$lib/issues/issues';
	import { home, number } from '$lib/messages/home';
	import { issues } from '$lib/messages/issues';
	import Gaps from '$lib/posture/Gaps.svelte';
	import { claim, percent, type Posture } from '$lib/posture/posture';

	/** `open` is the findings count; absent until the findings answer, or while nothing is checked. */
	let { posture, open }: { posture: Posture; open?: number } = $props();

	const coverage = $derived(posture.provenance.coverage);
	const checked = $derived(percent(coverage.scanned, coverage.in_scope));
	const uniformity = $derived(claim(posture));
	const trend = $derived(posture.issues_trend);
	const values = $derived(trend.map((point) => point.open));
	const delta = $derived(deltaWords(trend));
	// The ring's circumference at r = 15.9155 is 100, so the dash length is the percent.
	const RADIUS = 15.9155;
</script>

<section aria-label={home.acrossAll} class="bg-paper" data-across-all>
	<h2 class="px-detail-cell-x pt-6 text-17 font-semibold text-text">{home.acrossAll}</h2>
	{#if coverage.in_scope > 0}
		<div class="flex items-center gap-4 px-detail-cell-x py-detail-cell-y" data-checked-gauge>
			<svg
				viewBox="0 0 36 36"
				class="size-14 shrink-0 -rotate-90"
				role="img"
				aria-label={home.checkedPercent(checked)}
			>
				<circle
					cx="18"
					cy="18"
					r={RADIUS}
					fill="none"
					stroke-width="4"
					class="stroke-forest-wash"
				/>
				<circle
					cx="18"
					cy="18"
					r={RADIUS}
					fill="none"
					stroke-width="4"
					stroke-dasharray="{checked} 100"
					class="stroke-forest-ink"
				/>
			</svg>
			<div class="flex flex-col gap-0.5">
				<p class="text-14 text-text-2">{home.checked}</p>
				<p class="text-24 font-semibold text-text">{checked}%</p>
				{#if coverage.waiting > 0}
					<p class="text-14 text-text-2">{home.waitingTurn(coverage.waiting)}</p>
				{/if}
			</div>
		</div>
		{#if uniformity}
			<p class="px-detail-cell-x pb-detail-cell-y text-14 text-text-2" data-claim>{uniformity}</p>
		{/if}
	{/if}
	{#if open !== undefined}
		<div class="flex flex-col gap-2 px-detail-cell-x py-detail-cell-y" data-open-trend>
			<p class="text-14 text-text-2">{issues.openIssues}</p>
			<p class="flex items-center gap-3">
				<span class="text-24 font-semibold text-text">{number(open)}</span>
				{#if delta}
					<span class="rounded-sm bg-forest-wash px-2 py-0.5 text-13 font-medium text-forest-ink">
						{delta}
					</span>
				{/if}
			</p>
			{#if values.length > 1}
				<div class="max-w-80">
					<Sparkline
						{values}
						label={issues.trendLabel(values[0], values[values.length - 1], trendDays(trend))}
					/>
				</div>
			{/if}
		</div>
	{/if}
	<Gaps {posture} />
</section>
