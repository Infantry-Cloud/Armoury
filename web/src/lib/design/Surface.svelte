<!-- A surface (UX-DR37, UX-DR35): the list column with the title and summary, then the detail column; below 1024px one shows at a time, or both stacked. -->
<script lang="ts">
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import { tick, type Snippet } from 'svelte';
	import { pageTitle, shell, surfaceAnnouncement } from '$lib/messages/catalogue';
	import { getAnnouncer } from './announcer';

	let {
		title,
		summary,
		meta,
		open = false,
		current,
		navigation = 0,
		stacked = false,
		width = 'w-list-width',
		list,
		children
	}: {
		title: string;
		/** Absent while the summary is not known yet (its data is loading or failed). */
		summary?: string;
		/** A quieter line under the summary, such as "Last checked 38 min ago". */
		meta?: string;
		/** An item is open in the detail column (a Settings panel); stacked, only the detail shows. */
		open?: boolean;
		/** The open item's label, announced in place of the summary when it changes. */
		current?: string;
		/** Changes on every navigation, so the stacked layout shows the opened item again. */
		navigation?: number;
		/** Below 1024px with nothing open, the detail shows under the list instead of hiding (DW-110). */
		stacked?: boolean;
		/** The width class of the list column (DESIGN.md list-width). */
		width?: 'w-list-width' | 'w-list-width-issues' | 'w-list-width-reports';
		list?: Snippet;
		children?: Snippet;
	} = $props();

	const announcer = getAnnouncer();
	$effect(() => announcer?.announce(surfaceAnnouncement(title, current ?? summary)));

	// Stacked only: Back shows the list again without a navigation, so the URL and the selection stay.
	let listShown = $state(false);
	let listTop = 0;
	let listColumn: HTMLElement | undefined = $state();
	$effect(() => {
		void open;
		void navigation;
		listShown = false;
	});

	/** Following a link from the list opens its item; the list's scroll place is kept for Back. */
	function opening(event: MouseEvent) {
		// A new-tab or modified click does not navigate this tab.
		const modified = event.metaKey || event.ctrlKey || event.shiftKey || event.altKey;
		if (event.defaultPrevented || event.button !== 0 || modified) return;
		if (!(event.target instanceof Element) || !event.target.closest('a[href]')) return;
		listTop = window.scrollY;
		listShown = false;
	}

	// Delegated, so the list's links need no handler of their own; Enter on a link also fires click.
	$effect(() => {
		listColumn?.addEventListener('click', opening);
		return () => listColumn?.removeEventListener('click', opening);
	});

	async function back() {
		listShown = true;
		await tick();
		const target =
			listColumn?.querySelector<HTMLElement>('[aria-current]') ??
			listColumn?.querySelector<HTMLElement>('h1');
		target?.focus({ preventScroll: true });
		window.scrollTo({ top: listTop });
	}
</script>

<svelte:head>
	<title>{pageTitle(title)}</title>
</svelte:head>

<section
	bind:this={listColumn}
	aria-label={title}
	class={[
		'flex shrink-0 flex-col border-r border-rule bg-paper max-lg:w-full max-lg:border-r-0',
		width,
		open && !listShown && 'max-lg:hidden'
	]}
>
	<div class="px-list-gutter pt-9 pb-6">
		<h1 tabindex="-1" class="text-30 font-semibold tracking-[-0.025em] text-text">{title}</h1>
		{#if summary}
			<p class="mt-2 text-15 text-text-2" data-summary>{summary}</p>
		{/if}
		{#if meta}
			<p class="mt-1 text-14 text-text-3" data-meta>{meta}</p>
		{/if}
	</div>
	{@render list?.()}
</section>
<div
	class={[
		'flex min-w-0 flex-1 flex-col bg-canvas',
		list && (!open || listShown) && !(stacked && !open) && 'max-lg:hidden'
	]}
	data-detail
>
	{#if open}
		<div class="px-detail-cell-x pt-6 lg:hidden">
			<button
				type="button"
				class="flex h-button-height-sm items-center gap-2 text-15 font-semibold text-forest-ink"
				onclick={back}
			>
				<ArrowLeft class="size-4" />
				{shell.back}
			</button>
		</div>
	{/if}
	{@render children?.()}
</div>
