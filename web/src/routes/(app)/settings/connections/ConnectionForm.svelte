<!-- The add or edit form of one registry connection: URL, sign-in, discovery mode, credentials, Test connection and Save. -->
<script lang="ts">
	import { createMutation, useQueryClient } from '@tanstack/svelte-query';
	import InlineError from '$lib/design/InlineError.svelte';
	import { errorMessage } from '$lib/envelope';
	import { AUTH_TYPES, DISCOVERY_MODES, connections as words } from '$lib/messages/catalogue';
	import {
		connectionsKey,
		saveConnection,
		saveDetail,
		saveError,
		testConnection,
		testDetail,
		testWords,
		type Connection,
		type ConnectionInput
	} from './connections';

	let { connection, onDone }: { connection?: Connection; onDone: () => void } = $props();

	const queryClient = useQueryClient();
	// svelte-ignore state_referenced_locally
	const initial = connection;
	let url = $state(initial?.url ?? '');
	let authType = $state<ConnectionInput['auth_type']>(initial?.auth_type ?? 'basic');
	let mode = $state<ConnectionInput['discovery_mode']>(initial?.discovery_mode ?? 'catalog');
	let repositories = $state(initial?.repositories.join('\n') ?? '');
	let username = $state('');
	let password = $state('');
	let accessKeyId = $state('');
	let secretAccessKey = $state('');
	let serviceAccountKey = $state('');

	/** The body; empty credential fields are left out, so an edit keeps the stored ones. */
	function input(): ConnectionInput {
		const fields: Record<string, string> = {
			username,
			password,
			access_key_id: accessKeyId,
			secret_access_key: secretAccessKey,
			service_account_key: serviceAccountKey
		};
		const credentials = Object.fromEntries(
			Object.entries(fields).filter(([, value]) => value.trim() !== '')
		);
		const listed = repositories
			.split('\n')
			.map((line) => line.trim())
			.filter((line) => line !== '');
		return {
			url: url.trim(),
			auth_type: authType,
			discovery_mode: mode,
			...(mode === 'repository_list' ? { repositories: listed } : {}),
			...(Object.keys(credentials).length > 0 ? { credentials } : {})
		};
	}

	const test = createMutation(() => ({
		mutationFn: () => testConnection(input(), initial?.id)
	}));
	const save = createMutation(() => ({
		mutationFn: () => saveConnection(input(), initial?.id),
		onSuccess: async () => {
			await queryClient.invalidateQueries({ queryKey: connectionsKey });
			onDone();
		}
	}));

	const field = 'rounded-sm border border-input bg-background px-3 py-2 text-14';
	const label = 'text-14 font-medium';
</script>

{#snippet detail(text: string | undefined)}
	{#if text}
		<p class="font-mono text-12 break-all text-text-3">{text}</p>
	{/if}
{/snippet}

<form
	class="flex max-w-xl flex-col gap-4"
	onsubmit={(event) => {
		event.preventDefault();
		save.mutate();
	}}
>
	<div class="flex flex-col gap-1">
		<label for="connection-url" class={label}>{words.url}</label>
		<input id="connection-url" bind:value={url} required class={field} autocomplete="off" />
		<p class="text-12 text-text-2">{words.urlHint}</p>
	</div>
	<div class="flex flex-col gap-1">
		<label for="connection-auth" class={label}>{words.authType}</label>
		<select id="connection-auth" bind:value={authType} class={field}>
			{#each Object.entries(AUTH_TYPES) as [value, text] (value)}
				<option {value}>{text}</option>
			{/each}
		</select>
	</div>
	{#if authType === 'basic'}
		<div class="flex flex-col gap-1">
			<label for="connection-username" class={label}>{words.username}</label>
			<input id="connection-username" bind:value={username} class={field} autocomplete="off" />
		</div>
		<div class="flex flex-col gap-1">
			<label for="connection-password" class={label}>{words.password}</label>
			<input
				id="connection-password"
				type="password"
				bind:value={password}
				class={field}
				autocomplete="off"
			/>
		</div>
	{:else if authType === 'aws'}
		<div class="flex flex-col gap-1">
			<label for="connection-key-id" class={label}>{words.accessKeyId}</label>
			<input id="connection-key-id" bind:value={accessKeyId} class={field} autocomplete="off" />
		</div>
		<div class="flex flex-col gap-1">
			<label for="connection-secret-key" class={label}>{words.secretAccessKey}</label>
			<input
				id="connection-secret-key"
				type="password"
				bind:value={secretAccessKey}
				class={field}
				autocomplete="off"
			/>
		</div>
	{:else if authType === 'google'}
		<div class="flex flex-col gap-1">
			<label for="connection-service-key" class={label}>{words.serviceAccountKey}</label>
			<textarea
				id="connection-service-key"
				bind:value={serviceAccountKey}
				rows="4"
				class={field}
				autocomplete="off"></textarea>
		</div>
	{/if}
	{#if initial && authType !== 'anonymous'}
		<p class="text-12 text-text-2">{words.keepCredentials}</p>
	{/if}
	<div class="flex flex-col gap-1">
		<label for="connection-mode" class={label}>{words.discoveryMode}</label>
		<select id="connection-mode" bind:value={mode} class={field}>
			{#each Object.entries(DISCOVERY_MODES) as [value, text] (value)}
				<option {value}>{text}</option>
			{/each}
		</select>
	</div>
	{#if mode === 'repository_list'}
		<div class="flex flex-col gap-1">
			<label for="connection-repositories" class={label}>{words.repositories}</label>
			<textarea id="connection-repositories" bind:value={repositories} rows="4" class={field}
			></textarea>
			<p class="text-12 text-text-2">{words.repositoriesHint}</p>
		</div>
	{/if}

	{#if test.isSuccess && test.data.ok}
		<p role="status" class="text-14">{testWords(test.data)}</p>
	{:else if test.isSuccess}
		<InlineError message={testWords(test.data)} />
		{@render detail(testDetail(test.data))}
	{:else if test.isError}
		<InlineError message={errorMessage(test.error)} />
	{/if}
	{#if save.isError}
		<InlineError message={saveError(save.error)} />
		{@render detail(saveDetail(save.error))}
	{/if}

	<div class="flex flex-wrap gap-3">
		<button
			type="submit"
			disabled={save.isPending}
			class="rounded-sm bg-primary px-4 py-2 font-medium text-primary-foreground hover:bg-lime-hover disabled:opacity-45"
		>
			{words.save}
		</button>
		<button
			type="button"
			disabled={test.isPending}
			class="rounded-sm border border-input px-4 py-2 font-medium disabled:opacity-45"
			onclick={() => test.mutate()}
		>
			{words.test}
		</button>
		<button type="button" class="rounded-sm px-4 py-2 font-medium text-text-2" onclick={onDone}>
			{words.cancel}
		</button>
	</div>
</form>
