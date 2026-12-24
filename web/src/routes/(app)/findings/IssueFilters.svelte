<!-- The filters of Findings (EXPERIENCE Findings → Filters): the type with its counts, the Review status menu and the search, which applies as the reader types. -->
<script lang="ts">
	import Search from '@lucide/svelte/icons/search';
	import { onDestroy, untrack } from 'svelte';
	import Kbd from '$lib/design/Kbd.svelte';
	import Segmented from '$lib/design/Segmented.svelte';
	import {
		cleanSearch,
		MAX_SEARCH,
		REVIEWS,
		reviewCount,
		reviewWords,
		type FindingKind,
		type Filters,
		type MatchingCounts,
		type Review
	} from '$lib/issues/filters';
	import { keys } from '$lib/messages/catalogue';
	import { issueList, issues } from '$lib/messages/issues';

	let {
		filters,
		matching,
		needsAttention,
		field = $bindable(),
		apply
	}: {
		filters: Filters;
		/** The counts of the last answer; absent before the first one. */
		matching?: MatchingCounts;
		/** The fleet-wide number that Home and the badge show. */
		needsAttention?: number;
		/** The search field, so that `/` can focus it. */
		field?: HTMLInputElement;
		/** Shows the list with `next`; `typed` while the reader types, so that each pause adds no history entry. */
		apply: (next: Filters, typed?: boolean) => void;
	} = $props();

	const PAUSE_MS = 400;

	// The group belongs to the type it was opened in, so another type shows every group.
	const kinds = $derived(
		([undefined, 'vulnerability', 'licence'] as (FindingKind | undefined)[]).map((kind) => ({
			label: issueList.types[kind ?? 'all'],
			count: matching?.kinds[kind ?? 'all'],
			pressed: filters.kind === kind,
			choose: () => {
				if (kind !== filters.kind) apply({ ...filters, kind, group: undefined });
			}
		}))
	);

	let text = $state(untrack(() => filters.q));
	let applied = untrack(() => filters.q);
	let timer: ReturnType<typeof setTimeout> | undefined;
	onDestroy(() => clearTimeout(timer));
	// Clear search, Back or a link changed the search: the field follows, and a search still waiting is dropped.
	$effect(() => {
		if (filters.q === applied) return;
		clearTimeout(timer);
		applied = text = filters.q;
	});

	function search() {
		clearTimeout(timer);
		const q = cleanSearch(text);
		if (q === filters.q) return;
		applied = q;
		apply({ ...filters, q }, true);
	}
	function typed() {
		clearTimeout(timer);
		timer = setTimeout(search, PAUSE_MS);
	}

	const frame =
		'flex min-h-field-height min-w-0 items-center gap-2 rounded-sm border border-field-border bg-canvas px-3 text-14 text-text-2 hover:border-text-3';
</script>

<div class="flex flex-col gap-3 px-list-gutter" data-issue-filters>
	<Segmented label={issueList.type} options={kinds} />
	<label class={[frame, 'flex-wrap']}>
		<span>{issues.reviewStatus}</span>
		<select
			class="min-w-0 flex-1 self-stretch bg-canvas font-semibold text-text"
			value={filters.review}
			onchange={(event) => {
				apply({ ...filters, review: event.currentTarget.value as Review });
				// While a save runs the change waits, and a failed save drops it (Story 5.4).
				event.currentTarget.value = filters.review;
			}}
		>
			{#each REVIEWS as review (review)}
				<option value={review}>
					{issueList.option(
						reviewWords(review),
						reviewCount(review, filters, matching, needsAttention)
					)}
				</option>
			{/each}
		</select>
	</label>
	<form
		role="search"
		onsubmit={(event) => {
			event.preventDefault();
			search();
		}}
	>
		<label class={frame}>
			<Search class="size-4 shrink-0" aria-hidden="true" />
			<input
				type="search"
				bind:this={field}
				bind:value={text}
				oninput={typed}
				maxlength={MAX_SEARCH}
				placeholder={issueList.find}
				aria-label={issueList.find}
				class="min-w-0 flex-1 self-stretch bg-canvas text-text"
			/>
			<Kbd aria-hidden="true">{keys.caps.search}</Kbd>
		</label>
	</form>
</div>
