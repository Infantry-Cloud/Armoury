<!-- Reports → Audit trail (UX-DR27, D9, O16; Story 5.5): every ledger entry newest first with its filters and the pager; the open entry, then the verification and the latest checkpoint. It only reads: no entry can be edited or removed. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { createQuery } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import Pager from '$lib/design/Pager.svelte';
	import { keepPage } from '$lib/design/pager';
	import Surface from '$lib/design/Surface.svelte';
	import { shell } from '$lib/messages/catalogue';
	import { number } from '$lib/messages/home';
	import { trail } from '$lib/messages/trail';
	import { isFiltered, trailHref, type TrailFilters } from '$lib/trail/filters';
	import {
		PAGE_SIZE,
		VERIFIED_FOR_MS,
		entriesKey,
		entryKey,
		headline,
		loadEntries,
		loadEntry,
		loadVerification,
		verificationKey
	} from '$lib/trail/trail';
	import EntryDetail from './EntryDetail.svelte';
	import EntryRows from './EntryRows.svelte';
	import TrailFilterFields from './TrailFilterFields.svelte';
	import Verification from './Verification.svelte';

	let { data } = $props();

	const filters = $derived(data.filters);
	const list = $derived(entriesKey(filters).slice(0, -1));
	const listOf = $derived(JSON.stringify(list));
	// The cursor belongs to the list that gave it: other filters start at page 1.
	let place = $state.raw<{ of: string; cursor?: string }>({ of: '' });
	const cursor = $derived(place.of === listOf ? place.cursor : undefined);

	const entries = createQuery(() => ({
		queryKey: entriesKey(filters, cursor),
		queryFn: () => loadEntries(globalThis.fetch, filters, cursor),
		placeholderData: keepPage(list)
	}));
	const id = $derived(data.entry);
	let detail = $state<HTMLElement>();
	// Another entry shows from its top.
	$effect(() => {
		if (id !== null) detail?.scrollTo({ top: 0 });
	});
	const entry = createQuery(() => ({
		queryKey: entryKey(id ?? ''),
		queryFn: () => loadEntry(globalThis.fetch, id ?? ''),
		enabled: id !== null
	}));
	const verification = createQuery(() => ({
		queryKey: verificationKey,
		queryFn: () => loadVerification(globalThis.fetch),
		staleTime: VERIFIED_FOR_MS
	}));
	const broken = $derived(verification.data?.first_broken?.id);
	const firstBroken = createQuery(() => ({
		queryKey: entryKey(broken ?? ''),
		queryFn: () => loadEntry(globalThis.fetch, broken ?? ''),
		enabled: broken !== undefined
	}));
	// The name of the one subject, from any row about it.
	const subjectName = $derived(
		entries.data?.items.find((row) => row.subject === filters.subject)?.subject_name
	);

	/** Shows the list with `next`; the open entry can be outside it, so it closes. */
	const apply = (next: TrailFilters) =>
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- `trailHref` resolves the path
		void goto(trailHref(next), { keepFocus: true, noScroll: true });
</script>

{#snippet rowsSkeleton()}
	<div class="flex flex-col gap-3 px-list-gutter py-6">
		<Skeleton class="h-12 w-full" />
		<Skeleton class="h-12 w-full" />
		<Skeleton class="h-12 w-full" />
	</div>
{/snippet}

<Surface
	title={shell.reports}
	summary={trail.reportsSummary}
	width="w-list-width-reports"
	open={id !== null}
	current={entry.data && headline(entry.data.entry)}
	stacked
>
	{#snippet list()}
		<h2 class="flex items-baseline gap-2 px-list-gutter text-15 font-semibold text-text">
			{trail.title}
			<!-- Read out when it changes with the filters. -->
			<span class="font-normal text-text-3" aria-live="polite" data-total>
				{entries.data ? number(entries.data.page.total) : ''}
			</span>
		</h2>
		<p class="px-list-gutter pt-1 pb-4 text-13 text-text-3">{trail.neverEdited}</p>
		<TrailFilterFields {filters} {subjectName} {apply} />
		{#if isFiltered(filters)}
			<!-- eslint-disable svelte/no-navigation-without-resolve -- `trailHref` resolves the path -->
			<a
				href={trailHref({})}
				class="mx-list-gutter mt-3 w-fit text-13 font-medium text-forest-ink underline-offset-2 hover:underline"
				data-show-all
			>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
				{trail.showAll}
			</a>
		{/if}
		<div class="mt-4">
			<Loaded query={entries} skeleton={rowsSkeleton}>
				{#snippet children(page)}
					{#if page.items.length === 0}
						<p class="border-t border-rule px-list-gutter py-6 text-14 text-text-2" data-no-entries>
							{isFiltered(filters) ? trail.noMatch : trail.noEntries}
						</p>
					{/if}
					<EntryRows rows={page.items} {filters} openId={id} />
					<Pager
						total={page.page.total}
						shown={page.items.length}
						pageSize={PAGE_SIZE}
						next={page.page.next_cursor}
						bind:cursor={() => cursor, (next) => (place = { of: listOf, cursor: next })}
					/>
				{/snippet}
			</Loaded>
		</div>
	{/snippet}
	<!-- Beside a long list, the detail stays in view. -->
	<div bind:this={detail} class="lg:sticky lg:top-0 lg:max-h-screen lg:overflow-y-auto">
		{#if id !== null}
			<EntryDetail query={entry} {filters} />
		{/if}
		<Verification {verification} first={firstBroken} {filters} />
	</div>
</Surface>
