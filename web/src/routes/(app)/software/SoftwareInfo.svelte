<!-- The Info cell of Software Overview (UX-DR25): name, fingerprint, where and how often it runs, built, last checked with how we know, data quality, signed, type and source; grey Check again. -->
<script lang="ts">
	import type { CreateMutationResult } from '@tanstack/svelte-query';
	import type { Snippet } from 'svelte';
	import CopyButton from '$lib/design/CopyButton.svelte';
	import { ageWords, number } from '$lib/messages/home';
	import { STEP_WORDS, TYPE_WORDS, software } from '$lib/messages/software';
	import { runsInWords } from '$lib/software/deployment';
	import { builtWords, howWeKnow, sourceWords, type ArtifactDetail } from '$lib/software/software';
	import CheckAgain from './CheckAgain.svelte';
	import Signed from './Signed.svelte';

	let {
		detail,
		now,
		reported = false,
		check
	}: {
		detail: ArtifactDetail;
		now: number;
		/** Any cluster agent has reported: without `deployment` the software cannot run. */
		reported?: boolean;
		/** Absent below analyst: Check again is not offered (O4). */
		check?: CreateMutationResult<void, Error, string>;
	} = $props();

	// An image without `deployment` has a cached answer from before any report, so it stays unknown.
	const cannotRun = $derived(reported && detail.type !== 'image');

	const lastChecked = $derived(
		detail.last_checked_at
			? ageWords(Math.max(0, (now - Date.parse(detail.last_checked_at)) / 1_000))
			: software.never
	);
	const how = $derived(howWeKnow(detail, now));
</script>

{#snippet row(term: string, value: Snippet)}
	<dt class="text-text-2">{term}</dt>
	<dd class="min-w-0 text-text">{@render value()}</dd>
{/snippet}

<section aria-labelledby="software-info" class="flex flex-col gap-4" data-software-info>
	<h3 id="software-info" class="text-17 font-semibold text-text">{software.info}</h3>
	<dl
		class="grid grid-cols-1 gap-x-4 gap-y-3 text-15 break-words sm:grid-cols-[8rem_minmax(0,1fr)]"
	>
		{#snippet name()}{detail.name}{/snippet}
		{@render row(software.name, name)}
		{#snippet fingerprint()}
			<span class="flex flex-wrap items-center gap-2">
				<span class="font-mono text-13 break-all">{detail.digest}</span>
				<CopyButton value={detail.digest} label={software.copyFingerprint} />
			</span>
		{/snippet}
		{@render row(software.fingerprint, fingerprint)}
		{#snippet unknown()}<span class="text-text-3">{software.unknown}</span>{/snippet}
		{#snippet runsIn()}{detail.deployment
				? runsInWords(detail.deployment)
				: software.notDeployed}{/snippet}
		{#snippet copies()}{number(detail.deployment?.copies ?? 0)}{/snippet}
		{@render row(software.runsIn, detail.deployment || cannotRun ? runsIn : unknown)}
		{@render row(software.copies, detail.deployment || cannotRun ? copies : unknown)}
		{#snippet built()}{builtWords(detail.built_at, now)}{/snippet}
		{@render row(software.built, built)}
		{#snippet checked()}
			{lastChecked}
			{#if how}<span class="mt-0.5 block text-13 text-text-3" data-how-we-know>{how}</span>{/if}
		{/snippet}
		{@render row(software.lastChecked, checked)}
		{#snippet quality()}<span class="text-text-3">{software.notMeasuredYet}</span>{/snippet}
		{@render row(software.dataQuality, quality)}
		{#snippet signed()}<Signed signature={detail.signature} {now} />{/snippet}
		{@render row(software.signed, signed)}
		{#snippet type()}{TYPE_WORDS[detail.type]}{/snippet}
		{@render row(software.type, type)}
		{#snippet source()}{sourceWords(detail.source)}{/snippet}
		{@render row(software.source, source)}
	</dl>
	{#if detail.step}
		<p role="status" class="text-14 text-text-2" data-step>{STEP_WORDS[detail.step]}</p>
	{/if}
	{#if check}
		<CheckAgain id={detail.id} {check} />
	{/if}
</section>
