<!-- The empty Home's second setup action (UX-DR29): name a cluster in place, then its agent install one-liner. -->
<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { agentAddressKey, loadAgentAddress } from '$lib/clusters/install';
	import { errorMessage } from '$lib/envelope';
	import { agentInstall, clusters as words } from '$lib/messages/catalogue';
	import EnrollmentToken from './settings/connections/EnrollmentToken.svelte';
	import {
		type ClusterEnrollment,
		clustersKey,
		createCluster
	} from './settings/connections/clusters';

	let naming = $state(false);
	let name = $state('');
	/** The token lives in this view only, like in Settings → Connections. */
	let issued = $state<ClusterEnrollment | null>(null);

	const queryClient = useQueryClient();
	const address = createQuery(() => ({
		queryKey: agentAddressKey,
		queryFn: () => loadAgentAddress(globalThis.fetch),
		enabled: naming
	}));
	const add = createMutation(() => ({
		mutationFn: createCluster,
		onSuccess: async (enrollment: ClusterEnrollment) => {
			issued = enrollment;
			await queryClient.invalidateQueries({ queryKey: clustersKey });
		}
	}));

	const quiet = 'rounded-sm border border-input px-3 py-1.5 text-14 font-medium';
</script>

{#if issued}
	<EnrollmentToken
		token={issued.token}
		expiresAt={issued.expires_at}
		address={address.data ?? ''}
		cluster={issued.cluster.name}
	/>
{:else if naming}
	<form
		class="flex flex-col gap-2"
		onsubmit={(event) => {
			event.preventDefault();
			add.mutate(name);
		}}
	>
		<label for="home-cluster-name" class="text-14 font-medium">{words.name}</label>
		<input
			id="home-cluster-name"
			class="w-72 max-w-full rounded-sm border border-input px-3 py-1.5"
			maxlength="63"
			required
			aria-describedby="home-cluster-name-hint"
			bind:value={name}
		/>
		<p id="home-cluster-name-hint" class="text-12 text-text-2">{words.nameHint}</p>
		<div class="flex gap-3">
			<button type="submit" class={quiet} disabled={add.isPending}>{words.save}</button>
			<button
				type="button"
				class={quiet}
				onclick={() => {
					naming = false;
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
	<button type="button" class="w-fit {quiet}" onclick={() => (naming = true)}>
		{agentInstall.start}
	</button>
{/if}
