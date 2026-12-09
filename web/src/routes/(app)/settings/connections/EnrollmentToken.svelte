<!-- The enrolment token inside the agent install one-liner; it shows one time, in the answer that created it. Its caller shows the agent's rules above it. -->
<script lang="ts">
	import AgentInstall from '$lib/clusters/AgentInstall.svelte';
	import { clusters as words, tokenFor, tokenValidUntil } from '$lib/messages/catalogue';
	import { shownTime } from './clusters';

	let {
		token,
		expiresAt,
		address,
		cluster
	}: { token: string; expiresAt: string; address: string; cluster?: string } = $props();

	let title = $state<HTMLElement>();

	/** For a caller whose focused control the block replaces: the focus goes to the block's first line. */
	export function focus() {
		title?.focus();
	}
</script>

<div class="flex w-full flex-col gap-2 rounded-sm border border-input p-4">
	<p bind:this={title} tabindex="-1" class="text-14 font-semibold">
		{cluster ? tokenFor(cluster) : words.tokenTitle}
	</p>
	<p class="text-14">{words.tokenOnce}</p>
	<AgentInstall {address} {token} rules={false} />
	<p class="text-12 text-text-2">{tokenValidUntil(shownTime(expiresAt))}</p>
</div>
