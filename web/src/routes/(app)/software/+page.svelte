<!-- Software: the coverage-gap rows until the software list arrives (Story 2.11). -->
<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import Surface from '$lib/design/Surface.svelte';
	import { shell, surfaces } from '$lib/messages/catalogue';
	import Gaps from '$lib/posture/Gaps.svelte';
	import { loadPosture, postureKey } from '$lib/posture/posture';

	const posture = createQuery(() => ({
		queryKey: postureKey,
		queryFn: () => loadPosture(globalThis.fetch)
	}));
</script>

<Surface title={shell.software} summary={surfaces.nothingYet}>
	{#snippet list()}
		<Loaded query={posture}>
			{#snippet skeleton()}
				<div class="px-list-gutter pb-6"><Skeleton class="h-12 w-full" /></div>
			{/snippet}
			{#snippet children(loaded)}
				<Gaps posture={loaded} here="software" />
			{/snippet}
		</Loaded>
	{/snippet}
</Surface>
