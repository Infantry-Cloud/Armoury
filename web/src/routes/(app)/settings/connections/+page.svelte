<!-- Settings → Connections: the registries and package feeds with their status; an admin adds, edits and deletes them. -->
<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import InlineError from '$lib/design/InlineError.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import Pager from '$lib/design/Pager.svelte';
	import { keepPage } from '$lib/design/pager';
	import { errorMessage } from '$lib/envelope';
	import {
		AUTH_TYPES,
		CONNECTION_KINDS,
		DISCOVERY_MODES,
		connections as words,
		settings
	} from '$lib/messages/catalogue';
	import { postureKey } from '$lib/posture/posture';
	import Panel from '../Panel.svelte';
	import Clusters from './Clusters.svelte';
	import ConnectionForm from './ConnectionForm.svelte';
	import {
		CONNECTIONS_PAGE,
		canManage,
		connectionsKey,
		connectionsPageKey,
		deleteConnection,
		isFeed,
		loadConnections,
		refreshInterval,
		statusRows
	} from './connections';

	let { data } = $props();

	const queryClient = useQueryClient();
	const admin = $derived(canManage(data.user?.role));
	let cursor = $state<string | undefined>();
	const list = createQuery(() => ({
		queryKey: connectionsPageKey(cursor),
		queryFn: () => loadConnections(globalThis.fetch, cursor),
		placeholderData: keepPage(connectionsPageKey().slice(0, -1)),
		refetchInterval: (query) => refreshInterval(query.state.data?.items)
	}));

	/** `new` while adding, a connection ID while editing it, else null. */
	let editing = $state<string | null>(null);
	let confirming = $state<string | null>(null);
	const remove = createMutation(() => ({
		mutationFn: deleteConnection,
		onSuccess: async () => {
			confirming = null;
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: connectionsKey }),
				queryClient.invalidateQueries({ queryKey: postureKey })
			]);
		}
	}));

	const quiet = 'rounded-sm border border-input px-3 py-1.5 text-14 font-medium';
</script>

<Panel title={settings.connections}>
	<p class="text-14 text-text-2">{admin ? words.summary : words.readOnly}</p>
	{#if admin}
		{#if editing === 'new'}
			<ConnectionForm onDone={() => (editing = null)} />
		{:else}
			<button
				type="button"
				class="w-fit rounded-sm bg-primary px-4 py-2 font-medium text-primary-foreground hover:bg-lime-hover"
				onclick={() => (editing = 'new')}
			>
				{words.add}
			</button>
		{/if}
	{/if}
	<Loaded query={list}>
		{#snippet skeleton()}
			{#each [0, 1] as block (block)}
				<Skeleton class="mt-6 h-5 w-72 max-w-full" />
				{#each [0, 1, 2] as row (row)}
					<div class="mt-3 grid grid-cols-1 gap-x-6 sm:grid-cols-[128px_1fr]">
						<Skeleton class="h-5 w-24" />
						<Skeleton class="h-5 w-56 max-w-full" />
					</div>
				{/each}
			{/each}
		{/snippet}
		{#snippet children(loaded)}
			{@const items = loaded.items}
			{#if items.length === 0}
				<p class="text-text-2">{words.none}</p>
			{/if}
			<ul class="flex flex-col gap-8">
				{#each items as connection (connection.id)}
					<li class="flex flex-col gap-3" aria-label={connection.url}>
						<div class="flex flex-col gap-0.5">
							<h3 class="text-17 font-semibold break-all">{connection.url}</h3>
							<p class="text-12 text-text-2">
								{#if isFeed(connection.kind)}
									{CONNECTION_KINDS[connection.kind]} · {AUTH_TYPES[connection.auth_type]} ·
									{connection.repositories.join(', ')}
								{:else}
									{AUTH_TYPES[connection.auth_type]} · {DISCOVERY_MODES[connection.discovery_mode]}
								{/if}
							</p>
						</div>
						{#if editing === connection.id}
							<ConnectionForm {connection} onDone={() => (editing = null)} />
						{:else}
							<dl class="grid grid-cols-1 gap-x-6 gap-y-2 sm:grid-cols-[128px_1fr]">
								{#each statusRows(connection) as [term, value, detail] (term)}
									<dt class="text-text-2">{term}</dt>
									<dd class="min-w-0 break-words">
										{value}
										{#if detail}
											<span class="mt-0.5 block font-mono text-12 break-all text-text-3">
												{detail}
											</span>
										{/if}
									</dd>
								{/each}
							</dl>
							{#if admin}
								{#if confirming === connection.id}
									<div class="flex flex-wrap items-center gap-3">
										<p class="text-14">{words.confirmDelete}</p>
										<button
											type="button"
											class={quiet}
											disabled={remove.isPending}
											onclick={() => remove.mutate(connection.id)}
										>
											{words.delete}
										</button>
										<button type="button" class={quiet} onclick={() => (confirming = null)}>
											{words.keep}
										</button>
									</div>
									{#if remove.isError}
										<InlineError
											message={errorMessage(remove.error)}
											onRetry={() => remove.mutate(connection.id)}
										/>
									{/if}
								{:else}
									<div class="flex gap-3">
										<button type="button" class={quiet} onclick={() => (editing = connection.id)}>
											{words.edit}
										</button>
										<button
											type="button"
											class={quiet}
											onclick={() => {
												// A failed delete of another row must not show under this one.
												remove.reset();
												confirming = connection.id;
											}}
										>
											{words.delete}
										</button>
									</div>
								{/if}
							{/if}
						{/if}
					</li>
				{/each}
			</ul>
			<Pager
				total={loaded.page.total}
				shown={items.length}
				pageSize={CONNECTIONS_PAGE}
				next={loaded.page.next_cursor}
				bind:cursor
			/>
		{/snippet}
	</Loaded>
	<Clusters {admin} />
</Panel>
