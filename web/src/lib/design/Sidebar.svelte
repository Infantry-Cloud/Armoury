<!-- The black sidebar (DESIGN.md sidebar, nav-item, sidebar-search); below 1280px the 72px icon rail (UX-DR35). -->
<script lang="ts">
	import Search from '@lucide/svelte/icons/search';
	import { MediaQuery } from 'svelte/reactivity';
	import * as Tooltip from '$lib/components/ui/tooltip';
	import type { User } from '$lib/auth/session';
	import { brand, shell } from '$lib/messages/catalogue';
	import { number } from '$lib/messages/home';
	import { issues } from '$lib/messages/issues';
	import InlineError from './InlineError.svelte';
	import Kbd from './Kbd.svelte';
	import UserMenu from './UserMenu.svelte';
	import { MAIN_NAV, SECONDARY_NAV, isActive, type NavItem } from './nav';

	let {
		pathname,
		user,
		signOutError = '',
		keyHints = false,
		needsAttention,
		onSignOut,
		onSearch
	}: {
		pathname: string;
		user: User;
		signOutError?: string;
		/** The `g` window is open: each item shows its letter. */
		keyHints?: boolean;
		/** The Findings badge; none at 0 or while unknown. */
		needsAttention?: number;
		onSignOut: () => void;
		onSearch?: () => void;
	} = $props();

	// 80rem is 1280px at the default text size; in rem, 200% text reaches the rail as well. Server-rendered tests get the full sidebar.
	const rail = new MediaQuery('(width < 80rem)', false);
	const badgeCount = (item: NavItem) =>
		item.badge && needsAttention !== undefined && needsAttention > 0 ? needsAttention : undefined;
	// NOTE: `!` because the sidebar's own lime ring rule wins over a plain class, and lime on lime does not show.
	const linkClass = (active: boolean) =>
		active
			? 'bg-lime font-semibold text-ink focus-visible:outline-ink!'
			: 'text-side-text hover:bg-ink-2 hover:text-on-ink';
</script>

<!-- ponytail: lib/design never imports $app/*, so app-root paths are used as is; resolve them here if a base path is ever set. -->
<!-- eslint-disable svelte/no-navigation-without-resolve -->
<!-- The letter is hidden from screen readers: aria-keyshortcuts cannot express a key sequence (spec Decisions). -->
{#snippet letter(key: string, extra = '')}
	{#if keyHints}
		<Kbd tone="ink" aria-hidden="true" data-key-hint class={extra}>{key}</Kbd>
	{/if}
{/snippet}

{#snippet badge(count: number, extra = '')}
	<span
		class={['rounded-pill bg-ink-2 px-2 text-13 font-semibold text-lime', extra]}
		aria-hidden="true"
		data-badge
	>
		{number(count)}
	</span>
{/snippet}

{#snippet item(entry: NavItem)}
	{@const { label, href, icon: Icon, key } = entry}
	{@const active = isActive(href, pathname)}
	{@const count = badgeCount(entry)}
	<a
		{href}
		aria-current={active ? 'page' : undefined}
		aria-label={count ? issues.badge(label, count) : undefined}
		class={[
			'flex h-nav-item-height items-center gap-3.5 pr-6 pl-7 text-15 -outline-offset-2',
			linkClass(active)
		]}
	>
		<Icon class="size-5 shrink-0" />
		<span class="flex-1">{label}</span>
		{#if count}{@render badge(count)}{/if}
		{@render letter(key)}
	</a>
{/snippet}

{#snippet railItem(entry: NavItem)}
	{@const { label, href, icon: Icon, key } = entry}
	{@const active = isActive(href, pathname)}
	{@const count = badgeCount(entry)}
	<Tooltip.Root>
		<Tooltip.Trigger>
			{#snippet child({ props })}
				<!-- The trigger props carry a button `type`, which a link does not take, and a description that repeats the name. -->
				<a
					{...props}
					type={undefined}
					aria-describedby={undefined}
					{href}
					aria-current={active ? 'page' : undefined}
					class={[
						'relative flex h-nav-item-height items-center justify-center -outline-offset-2',
						linkClass(active)
					]}
				>
					<Icon class="size-5 shrink-0" />
					<span class="sr-only">{count ? issues.badge(label, count) : label}</span>
					{#if count}
						{@render badge(
							count,
							'absolute bottom-1 left-1/2 -translate-x-1/2 px-1.5 text-12 leading-4'
						)}
					{/if}
					{@render letter(key, 'absolute top-1 right-1.5')}
				</a>
			{/snippet}
		</Tooltip.Trigger>
		<Tooltip.Content>{label}</Tooltip.Content>
	</Tooltip.Root>
{/snippet}
<!-- eslint-enable svelte/no-navigation-without-resolve -->

{#snippet logo()}
	<svg width="28" height="28" viewBox="0 0 24 24" aria-hidden="true">
		<path class="fill-lime" d="M12 2.2 4 5.2v6.3c0 5 3.4 8.8 8 10.3 4.6-1.5 8-5.3 8-10.3V5.2z" />
		<path
			class="fill-none stroke-ink"
			stroke-width="1.6"
			stroke-linecap="round"
			d="M8.2 15.6c0-4.4 3-7.3 7.6-7.3 0 4.5-3 7.4-7.3 7.4M8.2 15.6c1.3-2.2 3-3.8 5-4.8"
		/>
	</svg>
{/snippet}

<!-- NOTE: the focus ring is lime on ink (DESIGN.md Interaction). -->
{#if rail.current}
	<Tooltip.Provider>
		<div
			class="sticky top-0 flex h-screen w-18 shrink-0 flex-col overflow-y-auto bg-ink text-side-text [&_*:focus-visible]:outline-lime"
		>
			<div class="flex justify-center pt-7.5 pb-6">{@render logo()}</div>
			<Tooltip.Root>
				<Tooltip.Trigger
					aria-haspopup="dialog"
					onclick={onSearch}
					class="mx-auto mb-4 grid size-10 place-items-center rounded-sm border border-ink-line bg-ink-2 text-side-muted hover:text-side-text"
				>
					<Search class="size-4" />
					<span class="sr-only">{shell.search}</span>
				</Tooltip.Trigger>
				<Tooltip.Content>
					{shell.search}
					<kbd class="ml-2 font-mono">{shell.searchKey}</kbd>
				</Tooltip.Content>
			</Tooltip.Root>
			<nav aria-label={shell.mainNav} class="flex flex-col">
				{#each MAIN_NAV as entry (entry.href)}
					{@render railItem(entry)}
				{/each}
				<hr class="mx-4 my-3 border-ink-line" />
				{#each SECONDARY_NAV as entry (entry.href)}
					{@render railItem(entry)}
				{/each}
			</nav>
			<div class="mt-auto flex flex-col items-center pt-6 pb-6">
				{#if signOutError}
					<!-- The rail is too narrow for a sentence, so the alert sits beside it. -->
					<div class="fixed bottom-6 left-20 z-50 w-72 max-w-[calc(100vw-6rem)]">
						<InlineError message={signOutError} />
					</div>
				{/if}
				<UserMenu {user} personalHref="/settings/personal" {onSignOut} compact />
			</div>
		</div>
	</Tooltip.Provider>
{:else}
	<div
		class="sticky top-0 flex h-screen w-sidebar-width shrink-0 flex-col overflow-y-auto bg-ink text-side-text [&_*:focus-visible]:outline-lime"
	>
		<div class="flex items-center gap-2.5 px-7 pt-7.5 pb-6 text-on-ink">
			{@render logo()}
			<span class="wordmark">
				{brand.wordmark}<span class="font-medium text-side-muted">.</span>
			</span>
		</div>
		<button
			type="button"
			aria-haspopup="dialog"
			onclick={onSearch}
			class="mx-5 mb-4 flex items-center gap-2.5 rounded-sm border border-ink-line bg-ink-2 py-2 pr-2 pl-3 text-left text-14 text-side-muted hover:text-side-text"
		>
			<Search class="size-4 shrink-0" />
			<span class="flex-1">{shell.search}</span>
			<kbd class="rounded-sm border border-ink-line px-1.5 font-mono text-12">
				{shell.searchKey}
			</kbd>
		</button>
		<nav aria-label={shell.mainNav} class="flex flex-col">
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
{/if}
