<!-- The cluster agents in Settings → Connections: the agent's rules and each cluster's state, to every role; an admin adds one, issues a new token (in the install one-liner) and revokes. -->
<script lang="ts">
	import Clock from '@lucide/svelte/icons/clock';
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import AgentRules from '$lib/clusters/AgentRules.svelte';
	import { agentAddressKey, loadAgentAddress } from '$lib/clusters/install';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import InlineError from '$lib/design/InlineError.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import { errorMessage } from '$lib/envelope';
	import { clusters as words } from '$lib/messages/catalogue';
	import EnrollmentToken from './EnrollmentToken.svelte';
	import {
		type Cluster,
		type ClusterEnrollment,
		CLUSTERS_REFRESH_MS,
		clusterQuiet,
		clusterState,
		clusterTransport,
		clustersKey,
		createCluster,
		loadClusters,
		newClusterToken,
		revokeCluster
	} from './clusters';

	let { admin }: { admin: boolean } = $props();

	const queryClient = useQueryClient();
	const list = createQuery(() => ({
		queryKey: clustersKey,
		queryFn: () => loadClusters(globalThis.fetch),
		// The connection state follows the clock, so an open page reads it again at each heartbeat.
		refetchInterval: CLUSTERS_REFRESH_MS
	}));

	// Only an admin sees a token, so only an admin needs the address of the one-liner.
	const address = createQuery(() => ({
		queryKey: agentAddressKey,
		queryFn: () => loadAgentAddress(globalThis.fetch),
		enabled: admin
	}));

	let adding = $state(false);
	let name = $state('');
	let confirming = $state<string | null>(null);
	/** The token of the last create or new token; it lives in this page only. */
	let issued = $state<ClusterEnrollment | null>(null);

	const refresh = () => queryClient.invalidateQueries({ queryKey: clustersKey });
	const showToken = async (enrollment: ClusterEnrollment) => {
		issued = enrollment;
		await refresh();
	};
	const add = createMutation(() => ({
		mutationFn: createCluster,
		onSuccess: async (enrollment: ClusterEnrollment) => {
			adding = false;
			name = '';
			await showToken(enrollment);
		}
	}));
	const token = createMutation(() => ({ mutationFn: newClusterToken, onSuccess: showToken }));
	const revoke = createMutation(() => ({
		mutationFn: revokeCluster,
		onSuccess: async (revoked: Cluster) => {
			confirming = null;
			// Only the revoked cluster's token goes; another cluster's token may not be copied yet.
			if (issued?.cluster.id === revoked.id) issued = null;
			await refresh();
		}
	}));

	const quiet = 'rounded-sm border border-input px-3 py-1.5 text-14 font-medium';
</script>

<section aria-labelledby="clusters-title" class="flex flex-col gap-4">
	<h3 id="clusters-title" class="text-20 font-semibold">{words.title}</h3>
	<p class="text-14 text-text-2">{admin ? words.summary : words.readOnly}</p>
	<!-- Before any token, to every role; the token block below never repeats them. -->
	<AgentRules />
	{#if admin}
		{#if adding}
			<form
				class="flex flex-col gap-2"
				onsubmit={(event) => {
					event.preventDefault();
					add.mutate(name);
				}}
			>
				<label for="cluster-name" class="text-14 font-medium">{words.name}</label>
				<input
					id="cluster-name"
					class="w-72 max-w-full rounded-sm border border-input px-3 py-1.5"
					maxlength="63"
					required
					aria-describedby="cluster-name-hint"
					bind:value={name}
				/>
				<p id="cluster-name-hint" class="text-12 text-text-2">{words.nameHint}</p>
				<div class="flex gap-3">
					<button type="submit" class={quiet} disabled={add.isPending}>{words.save}</button>
					<button
						type="button"
						class={quiet}
						onclick={() => {
							adding = false;
							name = '';
							add.reset();
						}}
					>
						{words.cancel}
					</button>
				</div>
				{#if add.isError}
					<p class="text-14 text-destructive" role="alert">{errorMessage(add.error)}</p>
				{/if}
			</form>
		{:else}
			<button type="button" class="w-fit {quiet}" onclick={() => (adding = true)}>
				{words.add}
			</button>
		{/if}
	{/if}
	{#if issued}
		<EnrollmentToken
			token={issued.token}
			expiresAt={issued.expires_at}
			address={address.data ?? ''}
			cluster={issued.cluster.name}
		/>
	{/if}
	<Loaded query={list}>
		{#snippet skeleton()}
			{#each [0, 1] as row (row)}
				<Skeleton class="h-5 w-72 max-w-full" />
			{/each}
		{/snippet}
		{#snippet children(loaded)}
			{#if loaded.items.length === 0}
				<p class="text-text-2">{words.none}</p>
			{/if}
			<ul class="flex flex-col gap-4">
				{#each loaded.items as cluster (cluster.id)}
					<li class="flex flex-col gap-2" aria-label={cluster.name}>
						<div class="flex flex-col gap-0.5">
							<h4 class="text-17 font-semibold break-all">{cluster.name}</h4>
							<!-- A quiet agent reads amber with a clock, and its words say stale or disconnected (never colour alone). -->
							<p
								class={[
									'inline-flex items-center gap-1.5 text-14',
									clusterQuiet(cluster) ? 'text-amber' : 'text-text-2'
								]}
							>
								{#if clusterQuiet(cluster)}
									<Clock class="size-3.5 shrink-0" aria-hidden="true" />
								{/if}
								{clusterState(cluster)}
							</p>
							{#if clusterTransport(cluster)}
								<p class="text-14 text-text-2">{clusterTransport(cluster)}</p>
							{/if}
						</div>
						{#if admin}
							{#if confirming === cluster.id}
								<div class="flex flex-wrap items-center gap-3">
									<p class="text-14">{words.confirmRevoke}</p>
									<button
										type="button"
										class={quiet}
										disabled={revoke.isPending}
										onclick={() => revoke.mutate(cluster.id)}
									>
										{words.revoke}
									</button>
									<button type="button" class={quiet} onclick={() => (confirming = null)}>
										{words.keep}
									</button>
								</div>
								{#if revoke.isError}
									<InlineError
										message={errorMessage(revoke.error)}
										onRetry={() => revoke.mutate(cluster.id)}
									/>
								{/if}
							{:else}
								<div class="flex gap-3">
									<button
										type="button"
										class={quiet}
										disabled={token.isPending}
										onclick={() => token.mutate(cluster.id)}
									>
										{words.newToken}
									</button>
									{#if cluster.state !== 'revoked'}
										<button
											type="button"
											class={quiet}
											onclick={() => {
												// A failed revocation of another row must not show under this one.
												revoke.reset();
												confirming = cluster.id;
											}}
										>
											{words.revoke}
										</button>
									{/if}
								</div>
							{/if}
						{/if}
					</li>
				{/each}
			</ul>
			{#if token.isError}
				<p class="text-14 text-destructive" role="alert">{errorMessage(token.error)}</p>
			{/if}
		{/snippet}
	</Loaded>
</section>
