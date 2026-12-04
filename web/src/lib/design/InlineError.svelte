<!-- Inline error (DESIGN.md inline-error): the failure in words where it happened, with an optional Try again. -->
<script lang="ts">
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import { failures } from '$lib/messages/catalogue';

	let { message, onRetry }: { message: string; onRetry?: () => void } = $props();
</script>

<div role="alert" class="flex items-center gap-3 rounded-sm bg-clay-wash px-3.5 py-2.5 text-14">
	<CircleAlert class="size-4 shrink-0 text-clay" />
	<p class="flex-1 text-text">{message}</p>
	{#if onRetry}
		<button
			type="button"
			class="h-button-height-sm shrink-0 rounded-sm border-b border-chip-hover bg-chip px-3 text-12 font-semibold tracking-[0.07em] text-text uppercase hover:bg-chip-hover"
			onclick={onRetry}
		>
			{failures.tryAgain}
		</button>
	{/if}
</div>
