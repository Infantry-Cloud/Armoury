<!-- Settings → Access: the read-only auth configuration and who holds each role; Helm values change it. -->
<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import Panel from '../Panel.svelte';
	import { duration, loadAuthConfig, roleRows } from './config';

	const config = createQuery(() => ({
		queryKey: ['auth-config'],
		queryFn: () => loadAuthConfig(globalThis.fetch)
	}));
</script>

{#snippet rows(entries: [term: string, value: string][])}
	<dl class="grid grid-cols-[128px_1fr] gap-x-6 gap-y-2">
		{#each entries as [term, value] (term)}
			<dt class="text-text-2">{term}</dt>
			<dd class="min-w-0 break-words">{value}</dd>
		{/each}
	</dl>
{/snippet}

<Panel title="Access">
	<p class="text-14 text-text-2">
		Read only. The Helm values set these; change them there and upgrade the release.
	</p>
	<Loaded query={config}>
		{#snippet skeleton()}
			{#each [0, 1, 2] as block (block)}
				<Skeleton class="mt-6 h-5 w-40" />
				{#each [0, 1, 2] as row (row)}
					<div class="mt-3 grid grid-cols-[128px_1fr] gap-x-6">
						<Skeleton class="h-5 w-24" />
						<Skeleton class="h-5 w-56" />
					</div>
				{/each}
			{/each}
		{/snippet}
		{#snippet children(data)}
			{@const limits = data.sign_in_limits}
			<div class="flex flex-col gap-8">
				<div class="flex flex-col gap-3">
					<h3 class="text-17 font-semibold">Users and roles</h3>
					<dl class="grid grid-cols-[128px_1fr] gap-x-6 gap-y-2">
						{#each roleRows(data) as row (row.role)}
							<dt class="text-text-2">{row.role}</dt>
							<dd class="flex min-w-0 flex-col break-words">
								{#each row.who as who (who)}<span>{who}</span>{/each}
							</dd>
						{/each}
					</dl>
				</div>
				<div class="flex flex-col gap-3">
					<h3 class="text-17 font-semibold">Sessions</h3>
					{@render rows([
						['Bootstrap admin', data.bootstrap_admin.username],
						['Idle timeout', duration(data.session.idle_timeout_seconds)],
						['Longest session', duration(data.session.max_lifetime_seconds)]
					])}
				</div>
				<div class="flex flex-col gap-3">
					<h3 class="text-17 font-semibold">Sign-in limits</h3>
					{@render rows([
						[
							'Per username',
							`${limits.username_failures} failed sign-ins in ${duration(limits.username_window_seconds)} block it for ${duration(limits.username_block_seconds)}`
						],
						[
							'Per address',
							`${limits.address_attempts} attempts in ${duration(limits.address_window_seconds)}`
						]
					])}
				</div>
				<div class="flex flex-col gap-3">
					<h3 class="text-17 font-semibold">Single sign-on (OIDC)</h3>
					{#if data.oidc}
						{@render rows([
							['Issuer', data.oidc.issuer],
							['Client ID', data.oidc.client_id],
							['Redirect URL', data.oidc.redirect_url],
							['Scopes', data.oidc.scopes.join(' ')],
							['Username claim', data.oidc.username_claim],
							['Role claim', data.oidc.role_claim]
						])}
					{:else}
						{@render rows([['Status', 'Off']])}
					{/if}
				</div>
			</div>
		{/snippet}
	</Loaded>
</Panel>
