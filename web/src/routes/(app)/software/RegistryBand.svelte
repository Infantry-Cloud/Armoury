<!-- The error band of one unreachable connection (UX-DR29): since when, what it affects, what still works and the likely cause; Try again (analyst and up; lime in the first band only) and grey Open connection settings. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { createMutation, useQueryClient } from '@tanstack/svelte-query';
	import ErrorBand from '$lib/design/ErrorBand.svelte';
	import InlineError from '$lib/design/InlineError.svelte';
	import { errorMessage } from '$lib/envelope';
	import { CONNECTION_FAILURES, failures } from '$lib/messages/catalogue';
	import { software } from '$lib/messages/software';
	import { host } from '$lib/posture/posture';
	import { bandConnectionsKey, retryConnection, type Connection } from '$lib/software/software';

	let {
		connection,
		canRetry,
		lime = true,
		timeZone
	}: {
		connection: Connection;
		canRetry: boolean;
		/** The view's one lime action; the other bands' Try again is grey. */
		lime?: boolean;
		timeZone?: string;
	} = $props();

	const queryClient = useQueryClient();
	const retry = createMutation(() => ({
		mutationFn: retryConnection,
		onSuccess: () => queryClient.invalidateQueries({ queryKey: bandConnectionsKey })
	}));

	const when = (at: string) =>
		new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium', timeStyle: 'short', timeZone }).format(
			new Date(at)
		);
	const lines = $derived([
		connection.last_success_at
			? software.lastReached(when(connection.last_success_at))
			: software.neverReached(when(connection.created_at)),
		software.affects(connection.images_found),
		...(connection.last_error
			? [`${software.likelyCause} ${CONNECTION_FAILURES[connection.last_error.code]}`]
			: [])
	]);
	// Not `disabled` (roles rule); a click while a retry starts does nothing.
	const start = () => {
		if (!retry.isPending) retry.mutate(connection.id);
	};
	const button = 'inline-flex h-button-height-sm items-center rounded-sm px-3 text-14 font-medium';
	const grey = 'border-b border-chip-hover bg-chip text-text hover:bg-chip-hover';
</script>

<ErrorBand title={software.cantReach(host(connection.url))} {lines}>
	{#snippet actions()}
		{#if canRetry}
			<button
				type="button"
				class="{button} {lime ? 'bg-primary text-primary-foreground hover:bg-lime-hover' : grey}"
				onclick={start}
			>
				{failures.tryAgain}
			</button>
		{/if}
		<a href={resolve('/settings/connections')} class="{button} {grey}">
			{software.openSettings}
		</a>
		{#if retry.isError}
			<InlineError message={errorMessage(retry.error)} onRetry={start} />
		{/if}
	{/snippet}
</ErrorBand>
