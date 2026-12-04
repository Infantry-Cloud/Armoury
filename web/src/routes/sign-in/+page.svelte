<!-- Sign-in page: the bootstrap admin signs in with a username and password; SSO when OIDC is on. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { signIn, signInErrorMessage } from '$lib/auth/session';

	let { data } = $props();

	let username = $state('');
	let password = $state('');
	// An OIDC callback sends the browser back with `?error=<code>`; only known codes have a message.
	let error = $state(signInErrorMessage(page.url.searchParams.get('error')) ?? '');
	let busy = $state(false);
	// NOTE: the session cookie is Secure, so a browser drops it on a plain-http origin other than localhost.
	const insecure = !window.isSecureContext;

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		// Cleared first, so that a repeated failure is announced again.
		error = '';
		busy = true;
		const result = await signIn(username, password);
		busy = false;
		if ('error' in result) {
			error = result.error;
			password = '';
			return;
		}
		await goto(resolve('/'), { invalidateAll: true });
	}
</script>

<svelte:head>
	<title>Sign in · Armoury</title>
</svelte:head>

<main class="mx-auto flex w-full max-w-sm flex-col gap-6 p-6 pt-24">
	<h1 class="text-30 font-semibold">Armoury</h1>
	{#if insecure}
		<p role="alert" class="text-14 text-destructive">
			This page is not served over HTTPS, so your browser will not keep the sign-in. Open Armoury
			over HTTPS or through a port-forward on localhost.
		</p>
	{/if}
	<form class="flex flex-col gap-4" onsubmit={submit}>
		<div class="flex flex-col gap-1">
			<label for="username" class="text-14 font-medium">Username</label>
			<input
				id="username"
				name="username"
				autocomplete="username"
				required
				maxlength="256"
				class="rounded-sm border border-input bg-background px-3 py-2 text-14"
				bind:value={username}
			/>
		</div>
		<div class="flex flex-col gap-1">
			<label for="password" class="text-14 font-medium">Password</label>
			<input
				id="password"
				name="password"
				type="password"
				autocomplete="current-password"
				required
				maxlength="1024"
				class="rounded-sm border border-input bg-background px-3 py-2 text-14"
				bind:value={password}
			/>
		</div>
		{#if error}
			<p role="alert" class="text-14 text-destructive">{error}</p>
		{/if}
		<button
			type="submit"
			disabled={busy}
			class="rounded-sm bg-primary px-4 py-2 font-medium text-primary-foreground disabled:opacity-45"
		>
			Sign in
		</button>
	</form>
	{#if data.oidc}
		<!-- rel=external: a full navigation, because the API answers with a redirect to the IdP. -->
		<a
			href="/api/v1/auth/oidc/authorize"
			rel="external"
			class="rounded-sm border border-input px-4 py-2 text-center font-medium"
		>
			Sign in with SSO
		</a>
	{/if}
</main>
