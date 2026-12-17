<!-- Settings → Sources: an admin imports an offline feed bundle and sees each component's outcome; other roles read who can. -->
<script lang="ts">
	import { createMutation, useQueryClient } from '@tanstack/svelte-query';
	import { errorMessage } from '$lib/envelope';
	import { settings } from '$lib/messages/catalogue';
	import { componentLine, sources as words } from '$lib/messages/sources';
	import { postureKey } from '$lib/posture/posture';
	import Panel from '../Panel.svelte';
	import { canManage } from '../connections/connections';
	import { type FeedBundleImport, importBundle } from './sources';

	let { data } = $props();

	const admin = $derived(canManage(data.user?.role));
	const queryClient = useQueryClient();
	let files = $state<FileList | undefined>();
	const upload = createMutation(() => ({
		mutationFn: (file: File) => importBundle(file, globalThis.fetch),
		// The posture names the new feeds and the bundle age, or each feed stale with the reason.
		onSettled: () => queryClient.invalidateQueries({ queryKey: postureKey })
	}));
	const imported = $derived<FeedBundleImport | undefined>(upload.data);
	const outcome = (value: string) => (value === 'activated' ? words.activated : words.unchanged);

	const quiet = 'rounded-sm border border-input px-3 py-1.5 text-14 font-medium';
</script>

<Panel title={settings.sources}>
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
				{#if upload.isError}
					<p class="text-14 text-destructive" role="alert">{errorMessage(upload.error)}</p>
				{/if}
			</form>
			{#if imported}
				<div class="flex flex-col gap-2" role="status">
					<p class="text-14 font-medium">{words.imported}</p>
					<ul class="flex flex-col gap-1 text-14">
						{#each imported.components as component (component.name)}
							<li>
								{componentLine(component.name, component.version, outcome(component.outcome))}
							</li>
						{/each}
					</ul>
				</div>
			{/if}
		{/if}
	</section>
</Panel>
