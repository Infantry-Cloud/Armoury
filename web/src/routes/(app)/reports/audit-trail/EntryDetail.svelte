<!-- The open entry of Reports → Audit trail: what, about what, who, when, its versions, number and IDs, the links between an entry and its corrections, and what was recorded as text. -->
<script lang="ts">
	import type { CreateQueryResult } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import CodeBlock from '$lib/design/CodeBlock.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import StatusChip from '$lib/design/StatusChip.svelte';
	import { number } from '$lib/messages/home';
	import { trail } from '$lib/messages/trail';
	import { isNotFound } from '$lib/software/software';
	import { trailHref, type TrailFilters } from '$lib/trail/filters';
	import {
		onlyWords,
		subjectWords,
		typeWords,
		versionWords,
		zonedTimeWords,
		type AuditEntryDetail
	} from '$lib/trail/trail';

	let {
		query,
		filters
	}: { query: CreateQueryResult<AuditEntryDetail, Error>; filters: TrailFilters } = $props();

	const link = 'font-medium text-forest-ink underline-offset-2 hover:underline';
	const cell = 'flex flex-col gap-4 border-b border-rule px-detail-cell-x py-detail-cell-y';
</script>

{#snippet skeleton()}
	<div class={cell}>
		<Skeleton class="h-6 w-64 max-w-full" />
		<Skeleton class="h-32 w-full" />
	</div>
{/snippet}

{#if isNotFound(query.error) && !query.data}
	<p class={[cell, 'text-15 text-text-2']} data-entry-gone>{trail.gone}</p>
{:else}
	<Loaded {query} {skeleton}>
		{#snippet children({ entry, content, content_digest })}
			{@const subject = subjectWords(entry)}
			{@const versions = versionWords(entry)}
			{@const only = onlyWords(entry)}
			<!-- eslint-disable svelte/no-navigation-without-resolve -- `trailHref` resolves the path -->
			<section aria-labelledby="entry-title" class={cell} data-entry-detail>
				<h2 id="entry-title" class="text-24 font-semibold text-text">
					{typeWords(entry.entry_type)}
				</h2>
				<dl
					class="grid grid-cols-1 gap-x-4 gap-y-3 text-15 sm:grid-cols-[8rem_minmax(0,1fr)] [&_dd]:wrap-anywhere [&_dd]:text-text [&_dt]:text-text-2"
				>
					<dt>{trail.subject}</dt>
					<dd class="flex flex-col items-start gap-1">
						{#if subject}<span>{subject}</span>{/if}
						<span class="font-mono text-12 text-text-2">{entry.subject}</span>
						{#if filters.subject !== entry.subject}
							<a href={trailHref({ subject: entry.subject }, entry.id)} class={[link, 'text-14']}>
								{trail.onlySubject}
							</a>
						{/if}
					</dd>
					<dt>{trail.who}</dt>
					<dd>{entry.actor}</dd>
					<dt>{trail.when}</dt>
					<dd><time datetime={entry.recorded_at}>{zonedTimeWords(entry.recorded_at)}</time></dd>
					{#if versions}
						<dt>{trail.versions}</dt>
						<dd>{versions}</dd>
					{/if}
					{#if entry.decision}
						<dt>{trail.decision}</dt>
						<dd class="flex flex-col items-start gap-1.5">
							<StatusChip status={entry.decision.status} />
							{#if only}<p class="text-14 break-words" data-only>{only}</p>{/if}
							{#if entry.decision.reason}
								<p class="max-w-[58ch] text-14 whitespace-pre-wrap">{entry.decision.reason}</p>
							{/if}
						</dd>
					{/if}
					{#if entry.superseded_by.length > 0}
						<dt>{trail.replacedBy}</dt>
						<dd class="flex flex-col items-start gap-1" data-newer>
							{#each entry.superseded_by as newer, at (at)}
								<a href={trailHref(filters, newer)} class={link}>
									{trail.openNewer(at + 1, entry.superseded_by.length)}
								</a>
							{/each}
						</dd>
					{/if}
					{#if entry.supersedes}
						<dt>{trail.replacesTerm}</dt>
						<dd data-earlier>
							<a href={trailHref(filters, entry.supersedes)} class={link}>{trail.openEarlier}</a>
						</dd>
					{/if}
					<dt>{trail.number}</dt>
					<dd>{number(entry.seq)}</dd>
					<dt>{trail.recordedAs}</dt>
					<dd class="font-mono text-14">{entry.entry_type}</dd>
					<dt>{trail.entryId}</dt>
					<dd class="font-mono text-14">{entry.id}</dd>
				</dl>
				{#if content !== undefined}
					<div class="flex flex-col gap-2" data-content>
						<h3 class="text-15 font-semibold text-text">{trail.recorded}</h3>
						<CodeBlock value={content} label={trail.recorded} copyLabel={trail.copyRecorded} />
					</div>
				{/if}
				{#if content_digest}
					<p class="text-14 text-text-2" data-digest>
						{trail.keptOutside}
						<span class="font-mono text-12 wrap-anywhere">{content_digest}</span>
					</p>
				{/if}
			</section>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{/snippet}
	</Loaded>
{/if}
