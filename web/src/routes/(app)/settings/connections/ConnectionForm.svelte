<!-- The add or edit form of one registry or package feed connection: kind, URL, sign-in, discovery mode or package list, credentials, Test connection and Save. -->
<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import InlineError from '$lib/design/InlineError.svelte';
	import { errorMessage } from '$lib/envelope';
	import {
		AUTH_TYPES,
		CONNECTION_KINDS,
		FEED_PACKAGE_HINTS,
		FEED_URL_HINTS,
		DISCOVERY_MODES,
		connections as words
	} from '$lib/messages/catalogue';
	import { postureKey } from '$lib/posture/posture';
	import {
		changedKind,
		connectionBody,
		connectionsKey,
		instanceKey,
		isFeed,
		loadAirGapped,
		saveConnection,
		saveDetail,
		saveError,
		testConnection,
		testDetail,
		testWords,
		type Connection,
		type ConnectionInput,
		type ConnectionKind
	} from './connections';

	let { connection, onDone }: { connection?: Connection; onDone: () => void } = $props();

	const queryClient = useQueryClient();
	// svelte-ignore state_referenced_locally
	const initial = connection;
	// The kind of a saved connection never changes, so an edit shows it without a choice.
	let kind = $state<ConnectionKind>(initial?.kind ?? 'registry');
	const feed = $derived(isFeed(kind));
	const instance = createQuery(() => ({
		queryKey: instanceKey,
		queryFn: () => loadAirGapped(globalThis.fetch)
	}));
	let url = $state(initial?.url ?? '');
	let authType = $state<ConnectionInput['auth_type']>(initial?.auth_type ?? 'basic');
	let mode = $state<ConnectionInput['discovery_mode']>(initial?.discovery_mode ?? 'catalog');
	let repositories = $state(initial?.repositories.join('\n') ?? '');
	let username = $state('');
	let password = $state('');
	let accessKeyId = $state('');
	let secretAccessKey = $state('');
	let serviceAccountKey = $state('');

	const input = (): ConnectionInput =>
		connectionBody({
			kind,
			url,
			authType,
			mode,
			repositories,
			username,
			password,
			accessKeyId,
			secretAccessKey,
			serviceAccountKey
		});

	const test = createMutation(() => ({
		mutationFn: () => testConnection(input(), initial?.id)
	}));
	const save = createMutation(() => ({
		mutationFn: () => saveConnection(input(), initial?.id),
		onSuccess: async () => {
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: connectionsKey }),
				queryClient.invalidateQueries({ queryKey: postureKey })
			]);
			onDone();
		}
	}));

	function changeKind(next: ConnectionKind) {
		kind = next;
		const changed = changedKind(next, url, authType, instance.data);
		url = changed.url;
		authType = changed.authType;
	}

	const authTypes = $derived(
		Object.entries(AUTH_TYPES).filter(([value]) => !feed || ['anonymous', 'basic'].includes(value))
	);
	const urlHint = $derived(kind === 'registry' ? words.urlHint : FEED_URL_HINTS[kind]);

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
		<label for="connection-kind" class={label}>{words.kind}</label>
		<select
			id="connection-kind"
			value={kind}
			disabled={initial !== undefined}
			class={field}
			onchange={(event) => changeKind(event.currentTarget.value as ConnectionKind)}
		>
			{#each Object.entries(CONNECTION_KINDS) as [value, text] (value)}
				<option {value}>{text}</option>
			{/each}
		</select>
	</div>
	<div class="flex flex-col gap-1">
		<label for="connection-url" class={label}>
			{kind === 'pypi' || kind === 'cargo' ? words.indexUrl : words.url}
		</label>
		<input id="connection-url" bind:value={url} required class={field} autocomplete="off" />
		<p class="text-12 text-text-2">{urlHint}</p>
		{#if feed && instance.data === true}
			<p class="text-12 text-text-2">{words.airGappedUrlHint}</p>
		{/if}
	</div>
	<div class="flex flex-col gap-1">
		<label for="connection-auth" class={label}>{words.authType}</label>
		<select id="connection-auth" bind:value={authType} class={field}>
			{#each authTypes as [value, text] (value)}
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
	{#if feed}
		<div class="flex flex-col gap-1">
			<label for="connection-packages" class={label}>{words.packages}</label>
			<textarea id="connection-packages" bind:value={repositories} rows="4" class={field}
			></textarea>
			<p class="text-12 text-text-2">
				{kind === 'registry' ? '' : FEED_PACKAGE_HINTS[kind]}
			</p>
		</div>
	{:else}
		<div class="flex flex-col gap-1">
			<label for="connection-mode" class={label}>{words.discoveryMode}</label>
			<select id="connection-mode" bind:value={mode} class={field}>
				{#each Object.entries(DISCOVERY_MODES) as [value, text] (value)}
					<option {value}>{text}</option>
				{/each}
			</select>
		</div>
	{/if}
	{#if !feed && mode === 'repository_list'}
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
