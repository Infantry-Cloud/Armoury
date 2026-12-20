<!-- The Signed value of Software Info (FR32, O7): plain words for each state, never a severity colour; a check's signer, time, policy and cosign version (and a failure's reason) in its technical details. -->
<script lang="ts">
	import { ageWords } from '$lib/messages/home';
	import { SIGNATURE_WORDS, signatureDetails as words } from '$lib/messages/software';
	import type { ArtifactDetail } from '$lib/software/software';

	let { signature, now }: { signature: ArtifactDetail['signature']; now: number } = $props();

	const checked = $derived(
		signature.checked_at
			? ageWords(Math.max(0, (now - Date.parse(signature.checked_at)) / 1_000))
			: undefined
	);
	const lines = $derived(
		[
			signature.signer && words.signer(signature.signer),
			signature.reason && words.reason(signature.reason),
			checked && words.checked(checked),
			signature.policy_version !== undefined && words.policy(signature.policy_version),
			signature.cosign_version && words.cosign(signature.cosign_version)
		].filter((line): line is string => Boolean(line))
	);
</script>

<span
	class={signature.state === 'verified' ? 'text-text' : 'text-text-2'}
	data-signature-state={signature.state}
>
	{SIGNATURE_WORDS[signature.state]}
</span>
{#if lines.length > 0}
	<details class="mt-0.5 text-13 text-text-3">
		<summary class="cursor-pointer">{words.summary}</summary>
		{#each lines as line (line)}
			<span class="block font-mono text-12 break-all">{line}</span>
		{/each}
	</details>
{/if}
