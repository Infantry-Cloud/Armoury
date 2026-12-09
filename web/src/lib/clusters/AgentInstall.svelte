<!-- The agent install block (UX-DR28, UX-DR42): the trust text and the exact rules, then the helm one-liner in a code block with Copy. -->
<script lang="ts">
	import CopyButton from '$lib/design/CopyButton.svelte';
	import { agentInstall as words, ruleLine } from '$lib/messages/catalogue';
	import rules from './agent-rbac.json';
	import { oneLiner } from './install';

	type Rule = {
		apiGroups: string[];
		resources: string[];
		verbs: string[];
		resourceNames?: string[];
	};

	let { address, token }: { address: string; token: string } = $props();

	/** An empty address (not loaded, failed or not configured) shows a placeholder, never a blank. */
	const known = $derived(address.trim() !== '');
	const command = $derived(oneLiner(known ? address : words.addressPlaceholder, token));
	/** `apps/replicasets`; a core resource without a group. */
	const resource = (group: string, name: string) => (group ? `${group}/${name}` : name);
	const lines = (rules as Rule[]).flatMap((rule) =>
		rule.apiGroups.flatMap((group) =>
			rule.resources.map((name) => ruleLine(rule.verbs, resource(group, name), rule.resourceNames))
		)
	);
</script>

<div class="flex flex-col gap-2">
	<p class="text-14 font-medium">{words.trust}</p>
	<p class="text-14 text-text-2">{words.rules}</p>
	<ul class="flex flex-col gap-0.5 font-mono text-12">
		{#each lines as line (line)}
			<li>{line}</li>
		{/each}
	</ul>
	<p class="text-14 text-text-2">{words.command}</p>
	<div class="flex items-start gap-3">
		<code class="min-w-0 flex-1 font-mono text-12 break-all">{command}</code>
		<CopyButton value={command} label={words.copy} />
	</div>
	{#if !known}
		<p class="text-12 text-text-2">{words.noAddress}</p>
	{/if}
</div>
