<!-- Checking band (DESIGN.md checking-band): while software waits its turn or new vulnerability data is applied, determinate progress and an estimate in words; never a spinner or a modal. -->
<script lang="ts">
	import { home } from '$lib/messages/home';

	let {
		checked,
		total,
		waiting,
		percent,
		estimate,
		rechecking
	}: {
		checked: number;
		total: number;
		waiting: number;
		/** Story 4.2: the software a re-evaluation still rechecks; absent when none runs. */
		rechecking?: number;
		/** Rounded down, as the words say it. */
		percent: number;
		/** The estimate in words; absent when the server has none. */
		estimate?: string;
	} = $props();

	const progress = $derived(home.progress(checked, total, percent));
	// Software waiting its turn comes first; a re-check alone gets its own words.
	const heading = $derived(
		waiting === 0 && rechecking !== undefined ? home.rechecking(rechecking) : home.checking(waiting)
	);
</script>

<!-- theme.css stops the bar's transition under reduced motion. -->
<div class="bg-paper px-list-gutter py-5" data-checking-band>
	<p class="text-15 font-semibold text-text">
		{heading}
		{#if estimate}
			<span class="font-normal text-text-2">{estimate}</span>
		{/if}
	</p>
	<div
		role="progressbar"
		aria-label={home.checkingProgress}
		aria-valuemin={0}
		aria-valuemax={total}
		aria-valuenow={checked}
		aria-valuetext={progress}
		class="mt-3 h-2 w-full overflow-hidden rounded-full bg-forest-wash"
	>
		<div
			class="h-full rounded-full bg-forest-ink transition-[width] duration-500"
			style:width="{percent}%"
		></div>
	</div>
	<!-- Polite status on the progress line only, so each poll reads the new numbers, not the band. -->
	<p role="status" aria-live="polite" class="mt-2 text-14 text-text-2">{progress}</p>
	<p class="mt-1 text-14 text-text-2">{home.keepWorking}</p>
</div>
