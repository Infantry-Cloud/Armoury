<!-- Settings → Sources: each feed's status for every role (Story 4.7); an admin imports an offline feed bundle and sees each component's outcome, other roles read who can; last, the vendor statements (Story 5.7). -->
<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import { settings } from '$lib/messages/catalogue';
	import { sources as words } from '$lib/messages/sources';
	import Panel from '../Panel.svelte';
	import { canManage } from '../connections/connections';
	import FeedStatus from './FeedStatus.svelte';
	import ImportResult from './ImportResult.svelte';
	import VendorVex from './VendorVex.svelte';
	import { feedsKey, importMutation, loadFeeds } from './sources';

	let { data } = $props();

	const admin = $derived(canManage(data.user?.role));
	const queryClient = useQueryClient();
	let files = $state<FileList | undefined>();
	const upload = createMutation(() => importMutation(queryClient, globalThis.fetch));
	const feeds = createQuery(() => ({
		queryKey: feedsKey,
		queryFn: () => loadFeeds(globalThis.fetch)
	}));

	const quiet = 'rounded-sm border border-input px-3 py-1.5 text-14 font-medium';
</script>

<Panel title={settings.sources}>
	<section aria-labelledby="status-title" class="flex flex-col gap-4">
		<h3 id="status-title" class="text-20 font-semibold">{words.statusTitle}</h3>
		<p class="text-14 text-text-2">{words.statusSummary}</p>
		<Loaded query={feeds}>
			{#snippet skeleton()}
				<div class="flex flex-col gap-3">
					<Skeleton class="h-5 w-64 max-w-full" />
					<Skeleton class="h-12 w-full" />
				</div>
			{/snippet}
			{#snippet children(list)}
				<FeedStatus {list} />
			{/snippet}
		</Loaded>
	</section>
	<section aria-labelledby="bundle-title" class="flex flex-col gap-4">
		<h3 id="bundle-title" class="text-20 font-semibold">{words.bundleTitle}</h3>
		<p class="text-14 text-text-2">{admin ? words.bundleSummary : words.readOnly}</p>
		{#if admin}
			<form
				class="flex flex-col gap-2"
				aria-busy={upload.isPending}
				onsubmit={(event) => {
					event.preventDefault();
					const file = files?.[0];
					if (file) upload.mutate(file);
				}}
			>
				<label for="bundle-file" class="text-14 font-medium">{words.file}</label>
				<input
					id="bundle-file"
					type="file"
					accept=".tar,application/x-tar"
					required
					class="max-w-full text-14"
					bind:files
				/>
				<button type="submit" class="w-fit {quiet}" disabled={upload.isPending}>
					{upload.isPending ? words.importing : words.import}
				</button>
			</form>
			<ImportResult imported={upload.data} error={upload.error} />
		{/if}
	</section>
	<VendorVex role={data.user?.role} />
</Panel>
