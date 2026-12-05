<!-- Home (UX-DR29 base): before any registry is connected, an admin gets "Connect a registry"; the summary arrives with Story 2.9. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { createQuery } from '@tanstack/svelte-query';
	import Surface from '$lib/design/Surface.svelte';
	import { connections, shell, surfaces } from '$lib/messages/catalogue';
	import { canManage, connectionsKey, loadConnections } from './settings/connections/connections';

	let { data } = $props();

	const list = createQuery(() => ({
		queryKey: connectionsKey,
		queryFn: () => loadConnections(globalThis.fetch)
	}));
	const connected = $derived((list.data?.length ?? 0) > 0);
	const showConnect = $derived(canManage(data.user?.role) && list.isSuccess && !connected);
	// Nothing is claimed about sources until the list has answered.
	const summary = $derived(
		list.isSuccess ? (connected ? surfaces.homeConnected : surfaces.homeNoSources) : undefined
	);
</script>

<Surface title={shell.home} {summary}>
	{#snippet list()}
		{#if showConnect}
			<div class="px-list-gutter pb-6">
				<a
					href={resolve('/settings/connections')}
					class="inline-flex rounded-sm bg-primary px-4 py-2 font-medium text-primary-foreground hover:bg-lime-hover"
				>
					{connections.connectRegistry}
				</a>
			</div>
		{/if}
	{/snippet}
</Surface>
