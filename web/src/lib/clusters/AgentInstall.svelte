<!-- The agent install block (UX-DR28, UX-DR42): the trust text and the exact rules, then the helm one-liner in a code block with Copy. -->
<script lang="ts">
	import CopyButton from '$lib/design/CopyButton.svelte';
	import { agentInstall as words } from '$lib/messages/catalogue';
	import AgentRules from './AgentRules.svelte';
	import { inClusterOnly, oneLiner } from './install';

	/** `rules` is false where the caller already shows them, so a view holds them one time. */
	let {
		address,
		token,
		rules = true
	}: { address: string; token: string; rules?: boolean } = $props();

	/** An empty address (not loaded, failed or not configured) shows a placeholder, never a blank. */
	const known = $derived(address.trim() !== '');
	const command = $derived(oneLiner(known ? address : words.addressPlaceholder, token));
</script>

<div class="flex flex-col gap-2">
	{#if rules}
		<AgentRules />
	{/if}
	<p class="text-14 text-text-2">{words.command}</p>
	<!-- Copy stays outside the scroll container, so it never scrolls away. -->
	<div class="flex items-start gap-3">
		<!-- Focusable, so the keyboard can scroll a long command. -->
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div
			role="region"
			aria-label={words.commandBlock}
			tabindex="0"
			class="min-w-0 flex-1 overflow-x-auto rounded-sm border border-rule bg-paper px-3.5 py-1.5"
		>
			<code class="font-mono text-12 whitespace-nowrap text-text-2">{command}</code>
		</div>
		<CopyButton value={command} label={words.copy} />
	</div>
	{#if !known}
		<p class="text-12 text-text-2">{words.noAddress}</p>
	{:else if inClusterOnly(address)}
		<p class="text-12 text-text-2">{words.inClusterOnly}</p>
	{/if}
</div>
