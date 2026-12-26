<!-- The segmented control (DESIGN.md segmented-control): one of a few options, pressed at once; the forest pill marks the active one. -->
<script lang="ts">
	import { number } from '$lib/messages/home';

	type Option = { label: string; count?: number; pressed: boolean; choose: () => void };
	let {
		label,
		labelledby,
		options
	}: {
		options: Option[];
	} & (
		| { label: string; labelledby?: undefined }
		| { label?: undefined; /** The ID of a visible label. */ labelledby: string }
	) = $props();
</script>

<div
	role="group"
	aria-label={label}
	aria-labelledby={labelledby}
	class="inline-flex w-fit max-w-full flex-wrap gap-1 rounded-md border border-rule bg-canvas p-0.75"
>
	{#each options as option (option.label)}
		<button
			type="button"
			aria-pressed={option.pressed}
			class={[
				'min-h-button-height-sm rounded-sm px-4 text-14 font-medium -outline-offset-2',
				option.pressed
					? 'bg-forest text-on-forest focus-visible:outline-lime dark:inset-ring dark:inset-ring-forest-2'
					: 'text-text-2 hover:bg-row-hover'
			]}
			onclick={option.choose}
		>
			{option.label}
			{#if option.count !== undefined}
				<span class={['font-normal', option.pressed ? 'text-sage' : 'text-text-3']}>
					{number(option.count)}
				</span>
			{/if}
		</button>
	{/each}
</div>
