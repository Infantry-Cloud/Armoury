<!-- What one vendor's document states (Story 5.7): each statement with its vulnerability, status, products and what they match in the fleet now, 25 a page. -->
<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import Pager from '$lib/design/Pager.svelte';
	import { keepPage } from '$lib/design/pager';
	import { VENDOR_STATUS_WORDS } from '$lib/messages/review';
	import { vendorVex as words } from '$lib/messages/sources';
	import { PAGE_SIZE, loadStatements, statementsKey, type VexDocument } from './vendor-vex';

	let { document }: { document: VexDocument } = $props();

	let cursor = $state<string | undefined>();
	const statements = createQuery(() => ({
		queryKey: statementsKey(document.id, cursor),
		queryFn: () => loadStatements(globalThis.fetch, document.id, cursor),
		placeholderData: keepPage(statementsKey(document.id).slice(0, -1))
	}));
</script>

<Loaded query={statements}>
	{#snippet skeleton()}
		<div class="flex flex-col gap-3 py-3 pl-9">
			<Skeleton class="h-5 w-56 max-w-full" />
			<Skeleton class="h-5 w-64 max-w-full" />
		</div>
	{/snippet}
	{#snippet children(list)}
		<ul
			class="flex flex-col gap-4 pt-1 pr-2 pb-4 pl-9 text-14 wrap-anywhere text-text-2"
			aria-label={words.statementsOf(document.vendor)}
		>
			{#each list.items as statement, at (at)}
				<li class="flex flex-col gap-0.5" data-vex-statement>
					<p class="text-text">
						<span class="font-mono">{statement.vulnerability_id}</span>
						· {VENDOR_STATUS_WORDS[statement.status]}
					</p>
					{#each statement.products as product, index (index)}
						<p class="font-mono text-12">{words.product(product.name, product.component)}</p>
					{:else}
						<p>{words.noProduct}</p>
					{/each}
					{#if statement.product_count > statement.products.length}
						<p>{words.moreProducts(statement.product_count - statement.products.length)}</p>
					{/if}
					{#each statement.matches as match (match.rule)}
						<p>{words.match(match.rule, match.software)}</p>
					{:else}
						<p class="font-medium text-text">{words.noMatch}</p>
					{/each}
				</li>
			{/each}
		</ul>
		<Pager
			total={list.page.total}
			shown={list.items.length}
			pageSize={PAGE_SIZE}
			next={list.page.next_cursor}
			bind:cursor
		/>
	{/snippet}
</Loaded>
