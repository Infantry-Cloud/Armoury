<!-- A small grey Copy button (DESIGN.md code-block copy): copies its value and says Copied until the value changes. -->
<script lang="ts">
	import Copy from '@lucide/svelte/icons/copy';
	import { software } from '$lib/messages/software';

	let { value, label }: { value: string; label: string } = $props();

	let copied = $state<string | undefined>();

	async function copy() {
		try {
			await navigator.clipboard.writeText(value);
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
