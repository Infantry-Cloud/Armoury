<!-- The agent install block (UX-DR28, UX-DR42): the trust text and the exact rules, then the helm one-liner in a code block with Copy. -->
<script lang="ts">
	import CodeBlock from '$lib/design/CodeBlock.svelte';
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
	<CodeBlock value={command} label={words.commandBlock} copyLabel={words.copy} />
	{#if !known}
		<p class="text-12 text-text-2">{words.noAddress}</p>
	{:else if inClusterOnly(address)}
		<p class="text-12 text-text-2">{words.inClusterOnly}</p>
	{/if}
</div>
