<!-- Sparkline (DESIGN.md Gauges & charts): 56px tall in forest-ink, with the start and end values. -->
<script lang="ts">
	import { number } from '$lib/messages/home';

	let { values, label }: { values: number[]; label: string } = $props();

	const WIDTH = 200;
	const HEIGHT = 56;
	// The line keeps 2px inside the box, so its stroke is never cut at the top or bottom.
	const INSET = 2;

	const points = $derived.by(() => {
		const high = Math.max(...values);
		const low = Math.min(...values);
		const span = high - low || 1;
		const step = values.length > 1 ? WIDTH / (values.length - 1) : 0;
		return values
			.map((value, index) => {
				const y = INSET + ((high - value) / span) * (HEIGHT - 2 * INSET);
				return `${(index * step).toFixed(1)},${(high === low ? HEIGHT / 2 : y).toFixed(1)}`;
			})
			.join(' ');
	});
</script>

<figure class="flex flex-col gap-1" data-sparkline>
	<svg
		viewBox="0 0 {WIDTH} {HEIGHT}"
		preserveAspectRatio="none"
		class="h-14 w-full"
		role="img"
		aria-label={label}
	>
		<polyline
			{points}
			fill="none"
			stroke-width="1.5"
			vector-effect="non-scaling-stroke"
			class="stroke-forest-ink"
		/>
	</svg>
	<figcaption class="flex justify-between text-13 text-text-3" aria-hidden="true">
		<span>{number(values[0])}</span>
		<span>{number(values[values.length - 1])}</span>
	</figcaption>
</figure>
