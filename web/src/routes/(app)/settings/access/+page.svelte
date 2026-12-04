<!-- Settings → Access: the read-only auth configuration and who holds each role; Helm values change it. -->
<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import { access, addressLimit, settings, usernameLimit } from '$lib/messages/catalogue';
	import Panel from '../Panel.svelte';
	import { duration, loadAuthConfig, roleRows } from './config';

	const config = createQuery(() => ({
		queryKey: ['auth-config'],
		queryFn: () => loadAuthConfig(globalThis.fetch)
	}));
</script>

{#snippet rows(entries: [term: string, value: string][])}
	<dl class="grid grid-cols-1 gap-x-6 gap-y-2 sm:grid-cols-[128px_1fr]">
		{#each entries as [term, value] (term)}
			<dt class="text-text-2">{term}</dt>
			<dd class="min-w-0 break-words">{value}</dd>
		{/each}
	</dl>
{/snippet}

<Panel title={settings.access}>
	<p class="text-14 text-text-2">{access.readOnly}</p>
	<Loaded query={config}>
		{#snippet skeleton()}
			{#each [0, 1, 2] as block (block)}
				<Skeleton class="mt-6 h-5 w-40" />
				{#each [0, 1, 2] as row (row)}
					<div class="mt-3 grid grid-cols-1 gap-x-6 sm:grid-cols-[128px_1fr]">
						<Skeleton class="h-5 w-24" />
						<Skeleton class="h-5 w-56 max-w-full" />
					</div>
				{/each}
			{/each}
		{/snippet}
		{#snippet children(data)}
			{@const limits = data.sign_in_limits}
			<div class="flex flex-col gap-8">
				<div class="flex flex-col gap-3">
					<h3 class="text-17 font-semibold">{access.usersAndRoles}</h3>
					<dl class="grid grid-cols-1 gap-x-6 gap-y-2 sm:grid-cols-[128px_1fr]">
						{#each roleRows(data) as row (row.role)}
							<dt class="text-text-2">{row.role}</dt>
							<dd class="flex min-w-0 flex-col break-words">
								{#each row.who as who (who)}<span>{who}</span>{/each}
							</dd>
						{/each}
					</dl>
				</div>
				<div class="flex flex-col gap-3">
					<h3 class="text-17 font-semibold">{access.sessions}</h3>
					{@render rows([
						[access.bootstrapAdmin, data.bootstrap_admin.username],
						[access.idleTimeout, duration(data.session.idle_timeout_seconds)],
						[access.longestSession, duration(data.session.max_lifetime_seconds)]
					])}
				</div>
				<div class="flex flex-col gap-3">
					<h3 class="text-17 font-semibold">{access.signInLimits}</h3>
					{@render rows([
						[
							access.perUsername,
							usernameLimit(
								limits.username_failures,
								duration(limits.username_window_seconds),
								duration(limits.username_block_seconds)
							)
						],
						[
							access.perAddress,
							addressLimit(limits.address_attempts, duration(limits.address_window_seconds))
						]
					])}
				</div>
				<div class="flex flex-col gap-3">
					<h3 class="text-17 font-semibold">{access.sso}</h3>
					{#if data.oidc}
						{@render rows([
							[access.issuer, data.oidc.issuer],
							[access.clientId, data.oidc.client_id],
							[access.redirectUrl, data.oidc.redirect_url],
							[access.scopes, data.oidc.scopes.join(' ')],
							[access.usernameClaim, data.oidc.username_claim],
							[access.roleClaim, data.oidc.role_claim]
						])}
					{:else}
						{@render rows([[access.status, access.off]])}
					{/if}
				</div>
			</div>
		{/snippet}
	</Loaded>
</Panel>
