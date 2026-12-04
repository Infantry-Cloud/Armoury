<!-- User menu (DESIGN.md user-menu): avatar, name and role; opens Personal settings and Sign out. -->
<script lang="ts">
	import ChevronsUpDown from '@lucide/svelte/icons/chevrons-up-down';
	import * as DropdownMenu from '$lib/components/ui/dropdown-menu';
	import type { User } from '$lib/auth/session';
	import { initials, roleLabel } from './user';

	let {
		user,
		personalHref,
		onSignOut
	}: { user: User; personalHref: string; onSignOut: () => void } = $props();
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger
		class="flex w-full items-center gap-3 rounded-sm px-2 py-2 text-left hover:bg-ink-2"
	>
		<span
			aria-hidden="true"
			class="grid size-10 shrink-0 place-items-center rounded-full bg-linear-135 from-forest-3 to-forest text-14 font-semibold text-on-forest"
		>
			{initials(user.username)}
		</span>
		<span class="flex min-w-0 flex-1 flex-col">
			<span class="truncate text-15 font-medium text-on-ink">{user.username}</span>
			<span class="text-13 text-side-muted">{roleLabel(user.role)}</span>
		</span>
		<ChevronsUpDown class="size-4 shrink-0 text-side-muted" />
	</DropdownMenu.Trigger>
	<DropdownMenu.Content side="top">
		<DropdownMenu.Label>
			<span class="block truncate font-medium text-text">{user.username}</span>
			<span class="block">{roleLabel(user.role)}</span>
		</DropdownMenu.Label>
		<DropdownMenu.Separator />
		<DropdownMenu.Item>
			{#snippet child({ props })}
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- an app-root path, as in Sidebar.svelte -->
				<a href={personalHref} {...props}>Personal settings</a>
			{/snippet}
		</DropdownMenu.Item>
		<DropdownMenu.Item onSelect={onSignOut}>Sign out</DropdownMenu.Item>
	</DropdownMenu.Content>
</DropdownMenu.Root>
