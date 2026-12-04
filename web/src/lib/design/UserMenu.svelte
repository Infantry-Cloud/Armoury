<!-- User menu (DESIGN.md user-menu): avatar, name and role (the avatar alone in the icon rail); opens Personal settings and Sign out. -->
<script lang="ts">
	import ChevronsUpDown from '@lucide/svelte/icons/chevrons-up-down';
	import * as DropdownMenu from '$lib/components/ui/dropdown-menu';
	import type { User } from '$lib/auth/session';
	import { shell } from '$lib/messages/catalogue';
	import { initials, roleLabel } from './user';

	let {
		user,
		personalHref,
		onSignOut,
		compact = false
	}: { user: User; personalHref: string; onSignOut: () => void; compact?: boolean } = $props();
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger
		class={[
			'flex items-center gap-3 rounded-sm text-left hover:bg-ink-2',
			compact ? 'p-1' : 'w-full px-2 py-2'
		]}
	>
		<span
			aria-hidden="true"
			class="grid size-10 shrink-0 place-items-center rounded-full bg-linear-135 from-forest-3 to-forest text-14 font-semibold text-on-forest"
		>
			{initials(user.username)}
		</span>
		<!-- The rail keeps the name and role as the accessible name. -->
		<span class={compact ? 'sr-only' : 'flex min-w-0 flex-1 flex-col'}>
			<span class="truncate text-15 font-medium text-on-ink">{user.username}</span>
			<span class="text-13 text-side-muted">{roleLabel(user.role)}</span>
		</span>
		{#if !compact}
			<ChevronsUpDown class="size-4 shrink-0 text-side-muted" />
		{/if}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content side={compact ? 'right' : 'top'} class={compact ? 'w-56' : undefined}>
		<DropdownMenu.Label>
			<span class="block truncate font-medium text-text">{user.username}</span>
			<span class="block">{roleLabel(user.role)}</span>
		</DropdownMenu.Label>
		<DropdownMenu.Separator />
		<DropdownMenu.Item>
			{#snippet child({ props })}
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- an app-root path, as in Sidebar.svelte -->
				<a href={personalHref} {...props}>{shell.personalSettings}</a>
			{/snippet}
		</DropdownMenu.Item>
		<DropdownMenu.Item onSelect={onSignOut}>{shell.signOut}</DropdownMenu.Item>
	</DropdownMenu.Content>
</DropdownMenu.Root>
