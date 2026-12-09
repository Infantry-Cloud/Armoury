<!-- A small grey Copy button (DESIGN.md code-block copy): copies its value and says Copied for 2 s, announced politely (UX-DR42). -->
<script lang="ts">
	import Copy from '@lucide/svelte/icons/copy';
	import { software } from '$lib/messages/software';

	let { value, label }: { value: string; label: string } = $props();

	/** How long the label reads Copied. */
	const SHOWN_MS = 2_000;

	let copied = $state<string | undefined>();

	// Each copy restarts the 2 s; leaving the page clears the pending reset.
	$effect(() => {
		if (copied === undefined) return;
		const reset = setTimeout(() => (copied = undefined), SHOWN_MS);
		return () => clearTimeout(reset);
	});

	async function copy() {
		try {
			await navigator.clipboard.writeText(value);
			copied = undefined;
			copied = value;
		} catch (error) {
			// The value stays on screen to select by hand; nothing else depends on the copy.
			console.error('copying failed', error);
		}
	}
</script>

<button
	type="button"
	class="inline-flex h-button-height-sm shrink-0 items-center gap-1.5 rounded-sm border-b border-chip-hover bg-chip px-3 text-12 font-semibold tracking-[0.07em] text-text uppercase hover:bg-chip-hover"
	aria-label={label}
	onclick={copy}
>
	<Copy class="size-3.5" aria-hidden="true" />
	<span aria-live="polite">{copied === value ? software.copied : software.copy}</span>
</button>
