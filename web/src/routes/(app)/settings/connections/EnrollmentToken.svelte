<!-- The enrolment token in a code block with Copy; it shows one time, in the answer that created it. -->
<script lang="ts">
	import CopyButton from '$lib/design/CopyButton.svelte';
	import { clusters as words, tokenFor, tokenValidUntil } from '$lib/messages/catalogue';
	import { shownTime } from './clusters';

	let { token, expiresAt, cluster }: { token: string; expiresAt: string; cluster?: string } =
		$props();
</script>

<div class="flex flex-col gap-2 rounded-sm border border-input p-4">
	<p class="text-14 font-semibold">{cluster ? tokenFor(cluster) : words.tokenTitle}</p>
	<p class="text-14">{words.tokenOnce}</p>
	<div class="flex items-start gap-3">
		<code class="min-w-0 flex-1 font-mono text-12 break-all">{token}</code>
		<CopyButton value={token} label={words.copyToken} />
	</div>
	<p class="text-12 text-text-2">{tokenValidUntil(shownTime(expiresAt))} {words.tokenHint}</p>
</div>
