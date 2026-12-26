<!-- Review decisions (VEX) (EXPERIENCE Findings, Story 5.6): how many findings the file covers, the format and Download; the same block for the fleet and for one piece of software. Every role sees it. -->
<script lang="ts">
	import { createMutation } from '@tanstack/svelte-query';
	import { tick } from 'svelte';
	import { useRegistry } from '$lib/command/registry';
	import InlineError from '$lib/design/InlineError.svelte';
	import Segmented from '$lib/design/Segmented.svelte';
	import { vexExport as words } from '$lib/messages/review';
	import { FORMATS, loadVex, saveFile, vexFilename, type VexFormat, type VexSoftware } from './vex';

	let {
		decided,
		software,
		show
	}: {
		/** The findings with a decision in the file's scope, as the server counts them. */
		decided: number;
		software?: VexSoftware;
		/** Brings the block into view where another part of the page hides it. */
		show?: () => Promise<void>;
	} = $props();

	const uid = $props.id();
	const registry = useRegistry();
	let format = $state<VexFormat>(FORMATS[0]);
	let block = $state<HTMLElement>();
	let button = $state<HTMLButtonElement>();

	const download = createMutation(() => ({
		mutationFn: (chosen: VexFormat) => loadVex(globalThis.fetch, chosen, software),
		onSuccess: (file: Blob, chosen: VexFormat) => saveFile(file, vexFilename(chosen, software))
	}));

	/** The palette can start a download while the block is hidden, and what becomes of it must be seen. */
	async function reveal() {
		if (block && !block.checkVisibility()) await show?.();
		await tick();
		block?.scrollIntoView({ block: 'nearest' });
	}
	// NOTE: a failure only scrolls: it can come late, and closing what the reader does by then would lose it.
	$effect(() => {
		if (download.error) block?.scrollIntoView({ block: 'nearest' });
	});

	function start() {
		if (!download.isPending) download.mutate(format);
	}

	function retry() {
		// Try again goes away while the download runs, so the focus moves to what stays.
		button?.focus();
		start();
	}

	function choose(next: VexFormat) {
		format = next;
		if (!download.isPending) download.reset();
	}

	$effect(() => {
		if (!registry || decided === 0) return;
		return registry.register(
			FORMATS.map((option) => ({
				id: `vex.${option}`,
				label: words.action(words.formats[option], software?.title),
				group: 'actions',
				run() {
					if (download.isPending) return;
					choose(option);
					start();
					void reveal();
				}
			}))
		);
	});
</script>

<section
	bind:this={block}
	aria-labelledby="vex-{uid}"
	aria-busy={download.isPending}
	class="flex flex-col gap-3"
	data-vex-export
>
	<h2 id="vex-{uid}" class="text-17 font-semibold text-text">{words.title}</h2>
	{#if decided === 0}
		<p class="text-14 text-text-2">{words.none}</p>
	{:else}
		<p class="text-14 text-text-2">{words.summary(decided)}</p>
		<div class="flex flex-wrap items-center gap-3">
			<Segmented
				label={words.format}
				options={FORMATS.map((option) => ({
					label: words.formats[option],
					pressed: option === format,
					choose: () => choose(option)
				}))}
			/>
			<button
				type="button"
				bind:this={button}
				onclick={start}
				class="inline-flex min-h-button-height items-center rounded-sm border-b border-chip-hover bg-chip px-4 font-medium text-text hover:bg-chip-hover"
			>
				{download.isPending ? words.downloading : words.download}
			</button>
		</div>
		{#if download.error}
			<InlineError message={download.error.message} onRetry={retry} />
		{/if}
	{/if}
</section>
