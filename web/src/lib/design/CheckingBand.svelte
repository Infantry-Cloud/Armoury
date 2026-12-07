<!-- Checking band (DESIGN.md checking-band): while software waits its turn, determinate progress and an estimate in words; never a spinner or a modal. -->
<script lang="ts">
	import { home } from '$lib/messages/home';

	let {
		checked,
		total,
		waiting,
		percent,
		estimate
	}: {
		checked: number;
		total: number;
		waiting: number;
		/** Rounded down, as the words say it. */
		percent: number;
		/** The estimate in words; absent when the server has none. */
		estimate?: string;
	} = $props();

	const progress = $derived(home.progress(checked, total, percent));
</script>

<!-- theme.css stops the bar's transition under reduced motion. -->
<div class="bg-paper px-list-gutter py-5" data-checking-band>
	<p class="text-15 font-semibold text-text">
		{home.checking(waiting)}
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
