<!-- Grey Check again (FR18, UX-DR41): queues the SBOM and scan of one piece of software again; a failure to start shows the inline error with Try again beside it. -->
<script lang="ts">
	import type { CreateMutationResult } from '@tanstack/svelte-query';
	import InlineError from '$lib/design/InlineError.svelte';
	import { errorMessage } from '$lib/envelope';
	import { software } from '$lib/messages/software';
	import { pendingFor } from '$lib/software/software';

	let { id, check }: { id: string; check: CreateMutationResult<void, Error, string> } = $props();

	// A failure belongs to the software it was for, not to the next one selected.
	const failed = $derived(check.isError && check.variables === id);
	// Not `disabled` (roles rule: absent, not disabled); a click while it starts does nothing.
	const start = () => {
		if (!pendingFor(check, id)) check.mutate(id);
	};
</script>

<div class="flex flex-wrap items-center gap-3" data-check-again>
	<button
		type="button"
		class="inline-flex h-button-height-sm items-center rounded-sm border-b border-chip-hover bg-chip px-3 text-12 font-semibold tracking-[0.07em] text-text uppercase hover:bg-chip-hover"
		onclick={start}
	>
		{software.checkAgain}
	</button>
	{#if failed}
		<InlineError message={errorMessage(check.error)} onRetry={start} />
	{/if}
</div>
