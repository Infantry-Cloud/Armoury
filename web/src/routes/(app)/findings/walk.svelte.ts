// The walk through the Findings list (EXPERIENCE Findings → The walk, Story 5.4): the page shown, the selected issue, `J` and `K`, and the rows that a review holds in place until the page is done.
import { afterNavigate, beforeNavigate, goto, replaceState } from '$app/navigation';
import { resolve } from '$app/paths';
import { page as shownPage } from '$app/state';
import { createQuery, useQueryClient } from '@tanstack/svelte-query';
import { onDestroy, tick, untrack } from 'svelte';
import { keepPage, nextPage, previousPage, type Trail } from '$lib/design/pager';
import { issuesKey, issuesQuery, loadIssues, PAGE_SIZE, type Filters } from '$lib/issues/filters';
import {
	abortable,
	findingKey,
	loadFinding,
	type FindingDetail,
	type FindingGroup,
	type FindingList
} from '$lib/issues/issues';
import { readAnew, showIssue, type ReviewWalk } from '$lib/issues/review';
import { isNotFound } from '$lib/software/software';
import { createSaveGate } from './save-gate';

/** `software`: where the reader opened the review of `issue`; a move to another issue has none. */
type Target = { filters: Filters; issue: string | null; software?: string };
// The page of the list named `of`: another filter starts at page 1 without a request for a mixed page.
// `land`: the page turned, or (`beyond`) is read again after its last row, and a row of it is selected when it is here.
type Place = Trail & {
	of: string;
	land?: 'first' | 'last' | 'beyond';
	/** The page of the selected issue until then: a reader who goes on there stays there. */
	from?: Trail;
	/** `beyond`: when the page was read again. */
	readAt?: number;
	/** The review goes on to that row, so its title takes the focus. */
	advance?: boolean;
};
/** The page named `of` when its review began. */
type Held = { of: string; rows: FindingGroup[]; total: number; next?: string };

type Options = {
	/** What the URL names. */
	url: () => Target;
	enabled: () => boolean;
	pollInterval: () => number | false;
	/** Brings the selected row into view. */
	reveal: () => void;
	/** Shows the top of the detail and focuses its title. */
	arrive: () => void;
};

export function createWalk({ url, enabled, pollInterval, reveal, arrive }: Options) {
	const queryClient = useQueryClient();
	// Where the last action goes, before the URL follows: a navigation reads the session, so a quick next action would start from the old place.
	let ahead = $state.raw<Target>();
	const filters = $derived((ahead ?? url()).filters);
	// The issue that the reader began to answer when the URL named none.
	let pinned = $state<string>();
	afterNavigate(() => (pinned = undefined));
	const named = $derived(ahead ? ahead.issue : (pinned ?? url().issue));
	const listOf = $derived(JSON.stringify(issuesKey(filters)));

	let place = $state.raw<Place>({ of: '', visited: [] });
	const trail = $derived<Place>(place.of === listOf ? place : { of: listOf, visited: [] });
	const pageOf = $derived(JSON.stringify(issuesKey(filters, trail.cursor)));

	const found = createQuery(() => ({
		queryKey: issuesKey(filters, trail.cursor),
		queryFn: ({ signal }) => loadIssues(abortable(signal), filters, trail.cursor),
		enabled: enabled(),
		placeholderData: keepPage(issuesKey(filters).slice(0, -1)),
		refetchInterval: pollInterval()
	}));

	let held = $state.raw<Held>();
	// While the next page loads, the rows of the reviewed one stay.
	const kept = $derived(held && (held.of === pageOf || trail.land) ? held : undefined);
	const listed = $derived(found.data?.items ?? []);
	const rows = $derived(
		kept ? kept.rows.map((row) => listed.find(({ id }) => id === row.id) ?? row) : listed
	);
	$effect(() => {
		if (held && !kept) held = undefined;
	});

	// A link can name an issue that is not on this page: its detail comes by ID, and a 404 falls back to the first row.
	const row = $derived(rows.find((row) => row.id === named));
	const away = $derived(
		named !== null && !row && found.data !== undefined && !trail.land ? named : undefined
	);
	const byId = createQuery<FindingDetail>(() => ({
		queryKey: ['findings', 'detail', away ?? ''],
		queryFn: async ({ signal }) => {
			const detail = await loadFinding(abortable(signal), away ?? '');
			queryClient.setQueryData(findingKey(detail.issue), detail);
			return detail;
		},
		enabled: away !== undefined,
		// The issue was on the last page: its detail stays while it is read again.
		placeholderData: () =>
			queryClient
				.getQueriesData<FindingDetail>({ queryKey: ['findings', 'detail', away ?? ''] })
				.find(([, detail]) => detail?.issue.id === away)?.[1]
	}));
	const gone = $derived(away !== undefined && isNotFound(byId.error));
	const issue = $derived(
		row ?? (away === undefined || gone ? rows[0] : (byId.data?.issue ?? undefined))
	);
	const index = $derived(rows.findIndex((row) => row.id === issue?.id));

	const gate = createSaveGate();

	/** Gives up a landing, so that no row is selected over what the reader does now. */
	function stay() {
		if (trail.land) place = { cursor: undefined, visited: [], ...trail.from, of: listOf };
	}

	/** Shows `target` at once; the URL follows. `replace` adds no history entry. */
	async function go(target: Target, replace = false) {
		if (gate.waits(() => void go(target, replace))) return;
		if (target.filters !== filters) stay();
		ahead = target;
		const query = issuesQuery(target.filters, target.issue ?? undefined, target.software);
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query
		await goto(`${resolve('/findings')}${query}`, {
			replaceState: replace,
			keepFocus: true,
			noScroll: true
		});
		if (ahead === target) ahead = undefined;
	}

	beforeNavigate(({ type }) => {
		if (type !== 'goto') stay();
	});

	async function select(id: string, advance = false) {
		// No history entry for each key press: Back leaves the walk, not one row of it.
		void go({ filters, issue: id }, true);
		await tick();
		reveal();
		if (advance) arrive();
	}

	/** Shows another page of the list and selects its first or last row. */
	const turn = (to: Trail, land: 'first' | 'last', advance = false) =>
		(place = { ...to, of: listOf, land, advance, from: { ...trail } });

	/** The page that the pager waits to show; it sets the cursor and the visited pages one after the other. */
	let paging: Trail | undefined;
	/** The pager's own turn, which selects nothing. */
	function page(change: Partial<Trail>) {
		const { cursor, visited } = { ...(paging ?? trail), ...change };
		const show = () => {
			paging = undefined;
			place = { cursor, visited, of: listOf };
		};
		if (gate.waits(show)) paging = { cursor, visited };
		else show();
	}

	/** Selects the issue `by` places on; past an end of the page it turns the page, past an end of the list it does nothing. */
	function step(by: 1 | -1, advance = false) {
		if (gate.waits(() => step(by, advance))) return;
		if (!found.data || found.isPlaceholderData || trail.land) return;
		// The detail is of an issue that is not on this page: `J` starts at the first row.
		if (index < 0 && by === -1) return;
		const row = rows[index + by];
		if (row) return void select(row.id, advance);
		if (by === -1) {
			if (trail.visited.length > 0) turn(previousPage(trail), 'last');
		} else if (kept) void readAgain(advance);
		else onward(found.data, advance);
	}

	/** Goes to the page after `page`, the one shown; at the end of the list the panel stays. */
	function onward({ page, items }: FindingList, advance: boolean) {
		const more = trail.visited.length * PAGE_SIZE + items.length < page.total;
		if (page.next_cursor && more) turn(nextPage(trail, page.next_cursor), 'first', advance);
		else if (advance) arrive();
	}

	/** Reads the reviewed page again: its reviewed rows go and the next issues come. */
	async function readAgain(advance: boolean) {
		const { cursor, visited } = trail;
		const from = { cursor, visited };
		const landing: Place = { ...from, of: listOf, land: 'beyond', advance, from };
		place = landing;
		const { dataUpdatedAt } = await found.refetch({ cancelRefetch: false });
		// Another move since then made another place.
		if (place === landing) place = { ...landing, readAt: dataUpdatedAt };
	}

	$effect(() => {
		const { land, readAt, advance = false } = trail;
		const answer = found.data;
		if (!land || !answer || found.isPlaceholderData) return;
		// The answer reaches the page a moment after `refetch` ends.
		if (land === 'beyond' && (readAt === undefined || found.dataUpdatedAt < readAt)) return;
		untrack(() => {
			const { items } = answer;
			const isNew = ({ id }: FindingGroup) => !held?.rows.some((row) => row.id === id);
			const landed = { first: items[0], last: items.at(-1), beyond: items.find(isNew) };
			const row = landed[land];
			place = { cursor: trail.cursor, visited: trail.visited, of: listOf };
			if (row) {
				held = undefined;
				void select(row.id, advance);
			} else if (land === 'beyond') onward(answer, advance);
		});
	});

	// The list shrank, so this page is past its end: back to the first one.
	$effect(() => {
		const past =
			trail.visited.length > 0 &&
			!kept &&
			!found.isPlaceholderData &&
			found.data?.items.length === 0;
		if (past) untrack(() => (place = { of: listOf, visited: [] }));
	});

	/** Keeps the page's rows where they are until its review is done. */
	function hold() {
		if (kept || !found.data || found.isPlaceholderData) return;
		const { total, next_cursor: next } = found.data.page;
		held = { of: pageOf, rows, total, next };
	}

	/** Shows `now` in place of its row; the counts and the rows are read again. */
	function replace(now: FindingGroup) {
		hold();
		if (held) held = { ...held, rows: held.rows.map((row) => (row.id === now.id ? now : row)) };
		showIssue(queryClient, now);
	}

	function begin() {
		stay();
		hold();
		name();
	}

	/** Names the shown issue, so that no poll puts another first row under the answers. */
	function name() {
		if (!issue || named === issue.id) return;
		if (ahead) return void go({ filters, issue: issue.id }, true);
		pinned = issue.id;
		// NOTE: no navigation: it reads the session, and in an outage that leaves the page and the answers.
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- the path is resolve('/findings') with the filter query
		replaceState(`${resolve('/findings')}${issuesQuery(filters, issue.id)}`, shownPage.state);
	}

	/** The pager's Next on a reviewed page: its cursor would pass the issues that came in place of the reviewed rows. */
	function forward() {
		if (gate.waits(forward) || trail.land) return;
		void readAgain(false);
	}

	let opened = $state(0);
	// Signing out does not wait for a save, so one can end after the page is gone.
	let alive = true;
	onDestroy(() => (alive = false));

	const review: ReviewWalk = {
		begin,
		saving() {
			begin();
			paging = undefined;
			gate.start();
		},
		saved(now) {
			const move = gate.end();
			if (!alive) return;
			replace(now);
			if (move) move();
			// A move that began before the save has gone on already.
			else if (issue?.id === now.id) step(1, true);
		},
		failed(now) {
			gate.end();
			paging = undefined;
			// The issue can be gone, or stored though its answer was lost.
			if (now) replace(now);
			else readAnew(queryClient);
		},
		later: () => step(1, true),
		show() {
			name();
			opened += 1;
		}
	};

	return {
		found,
		byId,
		review,
		go,
		step,
		page,
		get filters() {
			return filters;
		},
		get named() {
			return named;
		},
		get trail(): Trail {
			return trail;
		},
		get rows() {
			return rows;
		},
		/** Goes up when the detail must show below 1024px, also after Back to the list. */
		get opened() {
			return opened;
		},
		/** What the pager shows: the page as its review began, else the last answer. */
		pager({ items, page }: FindingList) {
			if (held?.of !== pageOf)
				return { total: page.total, shown: items.length, next: page.next_cursor };
			return { total: held.total, shown: held.rows.length, next: held.next, onNext: forward };
		},
		/** The IDs of the rows that the last answer still lists. */
		get matching() {
			return listed.map((row) => row.id);
		},
		get issue() {
			return issue;
		},
		/** The software that the review of the shown issue was opened from. */
		get software() {
			const { issue: from, software } = ahead ?? url();
			return from === issue?.id ? software : undefined;
		},
		/** The named issue is not on the page: its detail is read by ID. */
		get away() {
			return away !== undefined;
		},
		get gone() {
			return gone;
		},
		/** The place of the issue in the list as it was when the review of the page began. */
		get position() {
			if (index < 0 || !found.data || found.isPlaceholderData) return undefined;
			const at = trail.visited.length * PAGE_SIZE + index + 1;
			return { at, total: kept?.total ?? found.data.page.total };
		}
	};
}
