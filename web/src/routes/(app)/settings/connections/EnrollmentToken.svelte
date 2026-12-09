<!-- The enrolment token inside the agent install one-liner; it shows one time, in the answer that created it. -->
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
</script>

<div class="flex flex-col gap-2 rounded-sm border border-input p-4">
	<p class="text-14 font-semibold">{cluster ? tokenFor(cluster) : words.tokenTitle}</p>
	<p class="text-14">{words.tokenOnce}</p>
	<AgentInstall {address} {token} />
	<p class="text-12 text-text-2">{tokenValidUntil(shownTime(expiresAt))}</p>
</div>
