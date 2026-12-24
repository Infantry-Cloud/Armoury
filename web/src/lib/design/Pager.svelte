<!-- The list pager (DESIGN.md pager): "1–25 of N · page 1 of M" with Previous and Next; it keeps the visited cursors, so Previous needs no offset. Never infinite scroll. -->
<script lang="ts" module>
	/**
	 * A paged query's `placeholderData`: the page shown stays while the next page of the same list
	 * (`list`, its key without the cursor) loads, so the Pager is not remounted and keeps its trail.
	 */
	export const keepPage =
		(list: readonly unknown[]) =>
		<T,>(previous: T | undefined, query?: { queryKey: readonly unknown[] }): T | undefined =>
			query && list.every((part, at) => query.queryKey[at] === part) ? previous : undefined;

	/** The page shown and the cursors of the pages before it, oldest first; the first page has none. */
	export type Trail = { cursor?: string; visited: (string | undefined)[] };
	export const nextPage = ({ cursor, visited }: Trail, next: string): Trail => ({
		cursor: next,
		visited: [...visited, cursor]
	});
	export const previousPage = ({ visited }: Trail): Trail => ({
		cursor: visited.at(-1),
		visited: visited.slice(0, -1)
	});
</script>

<script lang="ts">
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { pager } from '$lib/messages/software';

	let {
		total,
		shown,
		pageSize,
		next,
		cursor = $bindable(),
		visited = $bindable([])
	}: {
		total: number;
		/** The rows on this page. */
		shown: number;
		pageSize: number;
		/** The page's `next_cursor`; absent on the last page. */
		next?: string;
		/** The cursor of the page shown; undefined for the first. */
		cursor?: string;
		/** The cursors of the pages before this one; bound only where a key turns the page too. */
		visited?: (string | undefined)[];
	} = $props();

	// A list that starts again from its first page (a new selection) forgets its trail.
	$effect(() => {
		if (cursor === undefined && visited.length > 0) visited = [];
	});

	const page = $derived(visited.length + 1);
	const pages = $derived(Math.max(1, Math.ceil(total / pageSize)));
	const from = $derived(total === 0 ? 0 : (page - 1) * pageSize + 1);
	const to = $derived(Math.min(total, (page - 1) * pageSize + shown));

	function forward() {
		if (next) ({ cursor, visited } = nextPage({ cursor, visited }, next));
	}

	function back() {
		({ cursor, visited } = previousPage({ cursor, visited }));
	}

	const button =
		'inline-flex size-pager-button items-center justify-center rounded-sm border border-rule bg-canvas text-text-2 hover:border-scroll-thumb';
</script>

{#if total > 0}
	<nav
		aria-label={pager.label}
		class="flex items-center gap-3 border-t border-rule px-list-gutter py-3 text-14 text-text-2"
		data-pager
	>
		<p class="flex-1 tabular-nums" aria-live="polite">
			{pager.position(from, to, total, page, pages)}
		</p>
		<!-- Absent, not disabled, where there is no page to go to. -->
		{#if page > 1}
			<button type="button" class={button} aria-label={pager.previous} onclick={back}>
				<ChevronLeft class="size-4" aria-hidden="true" />
			</button>
		{/if}
		<!-- A full last page still gets a cursor, which would open an empty page. -->
		{#if next && page < pages}
			<button type="button" class={button} aria-label={pager.next} onclick={forward}>
				<ChevronRight class="size-4" aria-hidden="true" />
			</button>
		{/if}
	</nav>
{/if}
