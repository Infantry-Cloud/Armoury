<!-- The signed-in shell: the sidebar beside every surface, the ⌘K palette and the one key handler; it reads the route and makes the base actions. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { Pathname } from '$app/types';
	import { createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { onDestroy } from 'svelte';
	import { signOut } from '$lib/auth/session';
	import { createKeyHandler } from '$lib/command/keymap';
	import Palette from '$lib/command/Palette.svelte';
	import {
		baseActions,
		createRegistry,
		permits,
		setRegistry,
		type Action,
		type PalettePage
	} from '$lib/command/registry';
	import { shell } from '$lib/messages/catalogue';
	import { setAnnouncer } from '$lib/design/announcer';
	import LiveRegion from '$lib/design/LiveRegion.svelte';
	import { provideModalSlot } from '$lib/design/overlay';
	import Sidebar from '$lib/design/Sidebar.svelte';
	import { loadFindings, needsAttentionKey } from '$lib/issues/issues';
	import { loadPreferences, preferencesKey } from '$lib/theme/preferences';

	let { data, children } = $props();

	const queryClient = useQueryClient();
	let signOutError = $state('');
	let announcement = $state('');
	setAnnouncer({ announce: (message) => (announcement = message) });
	provideModalSlot();

	// The same cache entry as the root layout's theme query.
	const preferences = createQuery(() => ({
		queryKey: preferencesKey(data.user?.username ?? ''),
		queryFn: () => loadPreferences(globalThis.fetch),
		enabled: Boolean(data.user)
	}));

	// Home's entry: its poll while checking refreshes the badge; a failed refetch keeps the last count.
	const findings = createQuery(() => ({
		queryKey: needsAttentionKey,
		queryFn: () => loadFindings(globalThis.fetch),
		enabled: Boolean(data.user)
	}));
	const needsAttention = $derived(findings.data?.page.counts.needs_attention);

	let paletteOpen = $state(false);
	let palettePage = $state<PalettePage>('search');
	let returnTo = $state<HTMLElement | null>(null);
	let keyHints = $state(false);

	/** Opens the palette on `next`, remembering where focus was so that a close can return it. */
	function showPalette(next: PalettePage) {
		const focused = document.activeElement;
		// A page action runs after the palette closes, while focus is still in it: keep the first opener.
		const inPalette = focused?.closest('[data-slot="dialog-content"]');
		if (!paletteOpen && !inPalette) returnTo = focused instanceof HTMLElement ? focused : null;
		// Ends the `g` window, so its letters do not stay up behind the palette.
		keys.dispose();
		palettePage = next;
		paletteOpen = true;
	}

	const registry = setRegistry(createRegistry());
	// Actions above the user's role are absent from the palette and their keys do nothing (DW-62).
	const allowed = (action: Action | undefined): action is Action =>
		action !== undefined && permits(data.user?.role, action.role);
	onDestroy(
		registry.register(baseActions((href) => void goto(resolve(href as Pathname)), showPalette))
	);

	const keys = createKeyHandler({
		has: (id) => allowed(registry.get(id)),
		run: (id) => {
			const action = registry.get(id);
			if (allowed(action)) action.run();
		},
		togglePalette: () => (paletteOpen ? (paletteOpen = false) : showPalette('search')),
		paletteOpen: () => paletteOpen,
		// Off until the preferences load, so a user who turned them off never gets one.
		singleKeys: () => preferences.data?.single_key_shortcuts === true,
		onWindow: (open) => (keyHints = open)
	});
	onDestroy(keys.dispose);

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

<svelte:window onkeydown={keys.keydown} />

{#if data.user}
	<div class="flex min-h-screen">
		<Sidebar
			pathname={page.url.pathname}
			user={data.user}
			{signOutError}
			{keyHints}
			{needsAttention}
			onSignOut={leave}
			onSearch={() => showPalette('search')}
		/>
		<!-- Below 1024px a surface's columns stack; Home shows its detail under the list (DW-110). -->
		<main class="flex min-w-0 flex-1 max-lg:flex-col">
			{@render children()}
		</main>
	</div>
	<LiveRegion message={announcement} />
	<Palette
		bind:open={paletteOpen}
		bind:page={palettePage}
		actions={registry.actions().filter(allowed)}
		username={data.user.username}
		role={data.user.role}
		theme={preferences.data?.theme}
		{returnTo}
	/>
{/if}
