<!-- The empty Home's second setup action (UX-DR29): the agent's rules, a cluster named in place, then its agent install one-liner. -->
<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { tick } from 'svelte';
	import AgentRules from '$lib/clusters/AgentRules.svelte';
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

	type Focusable = { focus: () => void };
	let start = $state<HTMLButtonElement>();
	let nameField = $state<HTMLInputElement>();
	let tokenBlock = $state<Focusable>();

	/** Each step removes the focused control, so the focus follows to what replaced it, not to the body. */
	async function moveFocus(target: () => Focusable | undefined) {
		await tick();
		target()?.focus();
	}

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
			void moveFocus(() => tokenBlock);
			await queryClient.invalidateQueries({ queryKey: clustersKey });
		}
	}));

	const quiet = 'rounded-sm border border-input px-3 py-1.5 text-14 font-medium';
</script>

{#if naming}
	<!-- Before any token; the token block below never repeats them. -->
	<AgentRules />
{/if}
{#if issued}
	<EnrollmentToken
		bind:this={tokenBlock}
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
			bind:this={nameField}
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
					void moveFocus(() => start);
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
	<button
		bind:this={start}
		type="button"
		class="w-fit {quiet}"
		onclick={() => {
			naming = true;
			void moveFocus(() => nameField);
		}}
	>
		{agentInstall.start}
	</button>
{/if}
