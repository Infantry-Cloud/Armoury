<!-- The signed-in shell: the sidebar beside every surface; the only component that reads the route and navigates. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { useQueryClient } from '@tanstack/svelte-query';
	import { signOut } from '$lib/auth/session';
	import { shell } from '$lib/messages/catalogue';
	import { setAnnouncer } from '$lib/design/announcer';
	import LiveRegion from '$lib/design/LiveRegion.svelte';
	import Sidebar from '$lib/design/Sidebar.svelte';

	let { data, children } = $props();

	const queryClient = useQueryClient();
	let signOutError = $state('');
	let announcement = $state('');
	setAnnouncer({ announce: (message) => (announcement = message) });

	async function leave() {
		signOutError = '';
		try {
			await signOut();
		} catch (error) {
			console.error('sign-out failed', error);
			signOutError = shell.signOutFailed;
			return;
		}
		// The next user of this browser must not see this user's cached answers.
		queryClient.clear();
		await goto(resolve('/sign-in'), { invalidateAll: true });
	}
</script>

{#if data.user}
	<div class="flex min-h-screen">
		<Sidebar pathname={page.url.pathname} user={data.user} {signOutError} onSignOut={leave} />
		<main class="flex min-w-0 flex-1">
			{@render children()}
		</main>
	</div>
	<LiveRegion message={announcement} />
{/if}
