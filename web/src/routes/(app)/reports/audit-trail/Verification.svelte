<!-- The chain verification and the latest signed checkpoint (O16, Stories 2.1 and 4.11): "Chain intact" only for an intact answer, never while it runs or after it failed; a broken chain names its first broken entry; the offline command names the two real files. -->
<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import type { CreateQueryResult } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import CodeBlock from '$lib/design/CodeBlock.svelte';
	import ErrorBand from '$lib/design/ErrorBand.svelte';
	import InlineError from '$lib/design/InlineError.svelte';
	import { errorMessage } from '$lib/envelope';
	import { trail } from '$lib/messages/trail';
	import { isNotFound } from '$lib/software/software';
	import { trailHref, type TrailFilters } from '$lib/trail/filters';
	import {
		agoWords,
		headline,
		offlineCommand,
		zonedTimeWords,
		type AuditEntryDetail,
		type Verification as Report
	} from '$lib/trail/trail';

	let {
		verification,
		first,
		filters
	}: {
		verification: CreateQueryResult<Report, Error>;
		/** The first broken entry, read while the chain is broken. */
		first: CreateQueryResult<AuditEntryDetail, Error>;
		filters: TrailFilters;
	} = $props();

	const report = $derived(verification.data);
	const broken = $derived(report?.first_broken);
	const checkpoint = $derived(report?.latest_checkpoint);
	const offline = $derived(checkpoint && offlineCommand(checkpoint.object_key));

	const TICK_MS = 30_000;
	let now = $state(Date.now());
	$effect(() => {
		const tick = setInterval(() => (now = Date.now()), TICK_MS);
		return () => clearInterval(tick);
	});

	const cell = 'flex flex-col gap-3 border-b border-rule px-detail-cell-x py-detail-cell-y';
	const heading = 'text-17 font-semibold text-text';
</script>

{#snippet firstBroken()}
	{#if broken}
		{#if isNotFound(first.error) && !first.data}
			<p class="text-14 text-text" data-first-broken>{trail.missing(broken.seq)}</p>
		{:else}
			<p class="text-14 wrap-anywhere text-text" data-first-broken>
				{first.data
					? trail.entryIs(broken.seq, headline(first.data.entry))
					: trail.entry(broken.seq)}
				<!-- eslint-disable svelte/no-navigation-without-resolve -- `trailHref` resolves the path -->
				<a
					href={trailHref(filters, broken.id)}
					class="font-medium text-forest-ink underline underline-offset-2"
				>
					<!-- eslint-enable svelte/no-navigation-without-resolve -->
					{trail.openEntry(broken.seq)}
				</a>
			</p>
		{/if}
	{/if}
{/snippet}
{#snippet reason()}
	{#if broken}
		<p class="font-mono text-12 wrap-anywhere text-text-2" data-reason>{broken.reason}</p>
	{/if}
{/snippet}

<section aria-labelledby="verification-title" data-verification>
	<div class="flex flex-col gap-3 px-detail-cell-x pt-detail-cell-y pb-4">
		<h2 id="verification-title" class={heading}>{trail.verification}</h2>
		{#if verification.isFetching}
			<p class="text-15 text-text-2" aria-busy="true">{trail.verifying}</p>
		{:else if verification.isError}
			<InlineError
				message={errorMessage(verification.error)}
				onRetry={() => verification.refetch({ cancelRefetch: false })}
			/>
		{:else if report?.status === 'intact' && !broken}
			<p class="flex items-center gap-3 text-15 text-text" data-intact>
				<span
					class="inline-flex size-8.5 shrink-0 items-center justify-center rounded-full bg-forest-wash text-forest-ink"
				>
					<Check class="size-4" aria-hidden="true" />
				</span>
				{trail.intact(report.entries, agoWords(verification.dataUpdatedAt, now))}
			</p>
		{/if}
	</div>
	{#if !verification.isError && report && (report.status !== 'intact' || broken)}
		<ErrorBand
			title={trail.broken}
			first={firstBroken}
			lines={[...trail.brokenMeans]}
			actions={reason}
		/>
	{/if}
</section>
<section aria-labelledby="checkpoint-title" class={['border-t', cell]} data-checkpoint>
	<h2 id="checkpoint-title" class={heading}>{trail.checkpoint}</h2>
	{#if checkpoint && report && offline}
		<dl class="grid grid-cols-1 gap-x-4 gap-y-3 text-15 sm:grid-cols-[8rem_minmax(0,1fr)]">
			<dt class="text-text-2">{trail.made}</dt>
			<dd class="text-text">
				<time datetime={checkpoint.made_at}>{zonedTimeWords(checkpoint.made_at)}</time>
			</dd>
			<dt class="text-text-2">{trail.covers}</dt>
			<dd class="flex flex-col gap-1 text-text">
				<span>{trail.coversUpTo(checkpoint.head_seq)}</span>
				<span class="text-14 text-text-2" data-uncovered>
					{trail.uncovered(report.uncovered_entries)}
				</span>
			</dd>
		</dl>
		<p class="max-w-[58ch] text-14 text-text-2">
			{trail.offline}
			{trail.copyFrom(offline.folder)}
			<!-- eslint-disable svelte/no-navigation-without-resolve -- `trailHref` resolves the path -->
			<a
				href={trailHref({ type: 'signing.public_key_added' })}
				class="font-medium text-forest-ink underline underline-offset-2"
			>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
				{trail.signingKeys}
			</a>
		</p>
		<CodeBlock value={offline.command} label={trail.command} copyLabel={trail.copyCommand} />
	{:else if report}
		<p class="text-15 text-text-2">{broken ? trail.noneVerifies : trail.noCheckpoint}</p>
	{:else if verification.isFetching}
		<Skeleton class="h-12 w-full" />
	{/if}
</section>
