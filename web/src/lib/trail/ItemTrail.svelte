<!-- The trail of one item (Software → Audit trail, Findings → History; Story 5.5): its entries newest first with the pager, and the link to the same entries in Reports. -->
<script lang="ts">
	import type { CreateQueryResult } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import Pager from '$lib/design/Pager.svelte';
	import { trail } from '$lib/messages/trail';
	import { trailHref } from './filters';
	import { PAGE_SIZE, type AuditEntryList } from './trail';
	import TrailRows from './TrailRows.svelte';

	let {
		query,
		subject,
		empty,
		now,
		cursor = $bindable()
	}: {
		query: CreateQueryResult<AuditEntryList, Error>;
		/** The ledger subject, for example `artifact:<id>`. */
		subject: string;
		/** What an empty trail says. */
		empty: string;
		now?: number;
		cursor?: string;
	} = $props();
</script>

<div class="flex flex-wrap items-baseline gap-x-4 gap-y-1 px-detail-cell-x pt-4 pb-3 text-13">
	<p class="text-text-3">{trail.neverEdited}</p>
	<!-- eslint-disable svelte/no-navigation-without-resolve -- `trailHref` resolves the path -->
	<a
		href={trailHref({ subject })}
		class="font-medium text-forest-ink underline underline-offset-2"
		data-trail-link
	>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{trail.seeInReports}
	</a>
</div>
<Loaded {query}>
	{#snippet skeleton()}
		<div class="flex flex-col gap-3 px-detail-cell-x py-detail-cell-y">
			<Skeleton class="h-5 w-56 max-w-full" />
			<Skeleton class="h-12 w-full" />
		</div>
	{/snippet}
	{#snippet children(list)}
		{#if list.items.length === 0}
			<p class="px-detail-cell-x py-detail-cell-y text-14 text-text-2">{empty}</p>
		{/if}
		<TrailRows entries={list.items} {now} />
		<Pager
			total={list.page.total}
			shown={list.items.length}
			pageSize={PAGE_SIZE}
			next={list.page.next_cursor}
			bind:cursor
		/>
	{/snippet}
</Loaded>
