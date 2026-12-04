<!-- Test harness: puts a seeded QueryClient on the context and renders a page, inside its layout when given. -->
<script lang="ts">
	import { setQueryClientContext, type QueryClient } from '@tanstack/svelte-query';
	import type { Component } from 'svelte';

	type Props = {
		client: QueryClient;
		page: Component<{ data: unknown }>;
		data?: unknown;
		layout?: Component<{ data: unknown; children: () => unknown }>;
		layoutData?: unknown;
	};
	let { client, page: Page, data = {}, layout: Layout, layoutData = {} }: Props = $props();

	// svelte-query's own provider mounts the client in an effect, which never runs under svelte/server.
	// svelte-ignore state_referenced_locally
	setQueryClientContext(client);
</script>

{#if Layout}
	<Layout data={layoutData}>
		<Page {data} />
	</Layout>
{:else}
	<Page {data} />
{/if}
