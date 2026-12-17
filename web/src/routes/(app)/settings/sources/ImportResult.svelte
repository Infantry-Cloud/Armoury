<!-- The outcome of a bundle import on Settings → Sources: the API reason of a refusal, or each component and its version. -->
<script lang="ts">
	import { errorMessage } from '$lib/envelope';
	import { componentLine, sources as words } from '$lib/messages/sources';
	import type { FeedBundleImport } from './sources';

	let { imported, error }: { imported?: FeedBundleImport; error?: unknown } = $props();

	const outcome = (value: string) => (value === 'activated' ? words.activated : words.unchanged);
</script>

{#if error}
	<p class="text-14 text-destructive" role="alert">{errorMessage(error)}</p>
{/if}
{#if imported}
	<div class="flex flex-col gap-2" role="status">
		<p class="text-14 font-medium">{words.imported}</p>
		<ul class="flex flex-col gap-1 text-14">
			{#each imported.components as component (component.name)}
				<li>{componentLine(component.name, component.version, outcome(component.outcome))}</li>
			{/each}
		</ul>
	</div>
{/if}
