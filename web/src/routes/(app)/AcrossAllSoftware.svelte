<!-- Home's "Across all software" band: the Checked gauge, the uniformity claim under it (O18) and the coverage-gap rows. -->
<script lang="ts">
	import { home } from '$lib/messages/home';
	import Gaps from '$lib/posture/Gaps.svelte';
	import { claim, percent, type Posture } from '$lib/posture/posture';

	let { posture }: { posture: Posture } = $props();

	const coverage = $derived(posture.provenance.coverage);
	const checked = $derived(percent(coverage.scanned, coverage.in_scope));
	const uniformity = $derived(claim(posture));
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
	<Gaps {posture} />
</section>
