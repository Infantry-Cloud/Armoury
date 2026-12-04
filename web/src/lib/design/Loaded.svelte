<!-- The cold-load and error pattern of every surface: a layout-shaped Skeleton, the envelope message, or the data. -->
<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';
	import type { CreateQueryResult } from '@tanstack/svelte-query';
	import { errorMessage } from '$lib/envelope';
	import InlineError from './InlineError.svelte';

	let {
		query,
		skeleton,
		children
	}: { query: CreateQueryResult<T, Error>; skeleton: Snippet; children: Snippet<[T]> } = $props();
</script>

<!-- A failed background refetch keeps the loaded data on screen; the query cache logs the failure. -->
{#if query.isPending}
	<div aria-busy="true">{@render skeleton()}</div>
{:else if query.data === undefined}
	<InlineError
		message={errorMessage(query.error)}
		onRetry={() => query.refetch({ cancelRefetch: false })}
	/>
{:else}
	{@render children(query.data as T)}
{/if}
