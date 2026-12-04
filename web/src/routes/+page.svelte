<!-- Home page placeholder until the application shell (Story 1.6): the signed-in user and Sign out. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { signOut } from '$lib/auth/session';

	let { data } = $props();
	let error = $state('');

	async function leave() {
		error = '';
		try {
			await signOut();
		} catch {
			error = 'Sign-out did not work. Try again.';
			return;
		}
		await goto(resolve('/sign-in'), { invalidateAll: true });
	}
</script>

<!-- Without a title here, the tab keeps the sign-in page's title after a client-side navigation. -->
<svelte:head>
	<title>Armoury</title>
</svelte:head>

<main class="flex flex-col gap-4 p-6">
	<h1 class="text-2xl font-semibold">Armoury</h1>
	{#if data.user}
		<p>Signed in as <span class="font-medium">{data.user.username}</span> ({data.user.role})</p>
		<button
			type="button"
			class="w-fit rounded-md border border-input px-4 py-2 font-medium"
			onclick={leave}
		>
			Sign out
		</button>
		{#if error}
			<p role="alert" class="text-sm text-destructive">{error}</p>
		{/if}
	{/if}
</main>
