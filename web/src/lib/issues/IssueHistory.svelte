<!-- Findings → History (Story 5.5): the decisions that apply to the finding, newest first, also those made under an earlier vulnerability ID; every role reads it. -->
<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { keepPage } from '$lib/design/pager';
	import { history } from '$lib/messages/trail';
	import ItemTrail from '$lib/trail/ItemTrail.svelte';
	import { entriesKey, loadEntries } from '$lib/trail/trail';

	let { id }: { id: string } = $props();

	const subject = $derived(`finding:${id}`);
	let cursor = $state<string | undefined>();
	const entries = createQuery(() => ({
		queryKey: entriesKey({ subject }, cursor),
		queryFn: () => loadEntries(globalThis.fetch, { subject }, cursor),
		placeholderData: keepPage(entriesKey({ subject }).slice(0, -1))
	}));
</script>

<ItemTrail query={entries} {subject} empty={history.none} bind:cursor />
