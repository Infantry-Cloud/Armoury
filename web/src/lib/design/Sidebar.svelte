<!-- The black sidebar (DESIGN.md sidebar, nav-item, sidebar-search): wordmark, search, nav and the user menu. -->
<script lang="ts">
	import Search from '@lucide/svelte/icons/search';
	import type { User } from '$lib/auth/session';
	import InlineError from './InlineError.svelte';
	import UserMenu from './UserMenu.svelte';
	import { MAIN_NAV, SECONDARY_NAV, isActive, type NavItem } from './nav';

	let {
		pathname,
		user,
		signOutError = '',
		onSignOut
	}: { pathname: string; user: User; signOutError?: string; onSignOut: () => void } = $props();
</script>

{#snippet item({ label, href, icon: Icon }: NavItem)}
	{@const active = isActive(href, pathname)}
	<!-- ponytail: lib/design never imports $app/*, so app-root paths are used as is; resolve them here if a base path is ever set. -->
	<!-- eslint-disable svelte/no-navigation-without-resolve -->
	<a
		{href}
		aria-current={active ? 'page' : undefined}
		class={[
			'flex h-nav-item-height items-center gap-3.5 pr-6 pl-7 text-15',
			active ? 'bg-lime font-semibold text-ink' : 'text-side-text hover:bg-ink-2 hover:text-on-ink'
		]}
	>
		<Icon class="size-5 shrink-0" />
		{label}
	</a>
	<!-- eslint-enable svelte/no-navigation-without-resolve -->
{/snippet}

<!-- NOTE: the focus ring is lime on ink (DESIGN.md Interaction). -->
<div
	class="sticky top-0 flex h-screen w-sidebar-width shrink-0 flex-col overflow-y-auto bg-ink text-side-text [&_*:focus-visible]:outline-lime"
>
	<div class="flex items-center gap-2.5 px-7 pt-7.5 pb-6 text-on-ink">
		<svg width="28" height="28" viewBox="0 0 24 24" aria-hidden="true">
			<path class="fill-lime" d="M12 2.2 4 5.2v6.3c0 5 3.4 8.8 8 10.3 4.6-1.5 8-5.3 8-10.3V5.2z" />
			<path
				class="fill-none stroke-ink"
				stroke-width="1.6"
				stroke-linecap="round"
				d="M8.2 15.6c0-4.4 3-7.3 7.6-7.3 0 4.5-3 7.4-7.3 7.4M8.2 15.6c1.3-2.2 3-3.8 5-4.8"
			/>
		</svg>
		<span class="wordmark">armoury<span class="font-medium text-side-muted">.</span></span>
	</div>
	<!-- ponytail: inert until Story 1.8 wires the ⌘K palette to it. -->
	<button
		type="button"
		class="mx-5 mb-4 flex items-center gap-2.5 rounded-sm border border-ink-line bg-ink-2 py-2 pr-2 pl-3 text-left text-14 text-side-muted hover:text-side-text"
	>
		<Search class="size-4 shrink-0" />
		<span class="flex-1">Search or jump to…</span>
		<kbd class="rounded-sm border border-ink-line px-1.5 font-mono text-12">⌘K</kbd>
	</button>
	<nav aria-label="Main" class="flex flex-col">
		{#each MAIN_NAV as entry (entry.href)}
			{@render item(entry)}
		{/each}
		<hr class="mx-7 my-3 border-ink-line" />
		{#each SECONDARY_NAV as entry (entry.href)}
			{@render item(entry)}
		{/each}
	</nav>
	<div class="mt-auto flex flex-col gap-3 px-5 pt-6 pb-6">
		{#if signOutError}
			<InlineError message={signOutError} />
		{/if}
		<UserMenu {user} personalHref="/settings/personal" {onSignOut} />
	</div>
</div>
