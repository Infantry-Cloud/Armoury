<!-- Settings → Policy: the signature policy (Story 4.10, D3) for every role; an admin adds and removes trusted signers, each saved at once; a Helm policy is read-only for everyone. -->
<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import Loaded from '$lib/design/Loaded.svelte';
	import { errorMessage } from '$lib/envelope';
	import { ageWords } from '$lib/messages/home';
	import { settings } from '$lib/messages/catalogue';
	import { policy as words } from '$lib/messages/policy';
	import Panel from '../Panel.svelte';
	import { canManage } from '../connections/connections';
	import {
		type SignaturePolicy,
		type Signer,
		loadPolicy,
		policyKey,
		savePolicy,
		withSigner,
		withoutSigner
	} from './policy';

	let { data } = $props();

	const admin = $derived(canManage(data.user?.role));
	const queryClient = useQueryClient();
	const current = createQuery(() => ({
		queryKey: policyKey,
		queryFn: () => loadPolicy(globalThis.fetch)
	}));
	const save = createMutation(() => ({
		mutationFn: (signers: Signer[]) => {
			const version = current.data?.version ?? 0;
			return savePolicy({ version, signers }, globalThis.fetch);
		},
		onSuccess: (saved: SignaturePolicy) => {
			queryClient.setQueryData(policyKey, saved);
			publicKey = '';
			issuer = '';
			subject = '';
		},
		// Another admin's change makes the version stale: read it again for the next save.
		onError: () => queryClient.invalidateQueries({ queryKey: policyKey })
	}));

	let publicKey = $state('');
	let issuer = $state('');
	let subject = $state('');

	const label = (signer: Signer) =>
		signer.kind === 'key'
			? words.keyLine(signer.fingerprint ?? '')
			: words.keylessLine(signer.subject ?? '', signer.issuer ?? '');
	const changed = (shown: SignaturePolicy) =>
		shown.changed_at
			? ageWords(Math.max(0, (Date.now() - Date.parse(shown.changed_at)) / 1_000))
			: undefined;
	const add = (shown: SignaturePolicy, signer: Signer) =>
		save.mutate(withSigner(shown.signers, signer));
	const removeAt = (shown: SignaturePolicy, index: number) =>
		save.mutate(withoutSigner(shown.signers, index));

	const quiet = 'rounded-sm border border-input px-3 py-1.5 text-14 font-medium';
	const field = 'w-full rounded-sm border border-input bg-transparent px-2 py-1.5 text-14';
</script>

<Panel title={settings.policy}>
	<section aria-labelledby="signature-policy-title" class="flex flex-col gap-4">
		<h3 id="signature-policy-title" class="text-20 font-semibold">{words.title}</h3>
		<p class="text-14 text-text-2">{words.summary}</p>
		<Loaded query={current}>
			{#snippet skeleton()}
				<div class="flex flex-col gap-3">
					<Skeleton class="h-5 w-64 max-w-full" />
					<Skeleton class="h-12 w-full" />
				</div>
			{/snippet}
			{#snippet children(shown)}
				{@const editable = admin && shown.source === 'settings'}
				{#if shown.source === 'helm'}
					<p class="text-14 text-text-2" data-policy-helm>{words.helm}</p>
				{/if}
				{#if shown.signers.length === 0}
					<p class="text-14 text-text-2" data-policy-empty>{words.empty}</p>
				{:else}
					<ul aria-label={words.signersLabel} class="flex flex-col gap-2">
						{#each shown.signers as signer, index (label(signer))}
							<li
								class="flex flex-wrap items-start justify-between gap-2 border-b border-rule pb-2"
							>
								<span class="min-w-0">
									<span class="block text-13 text-text-2">
										{signer.kind === 'key' ? words.keyKind : words.keylessKind}
									</span>
									<span class="block font-mono text-13 break-all">{label(signer)}</span>
								</span>
								{#if editable}
									<button
										type="button"
										class={quiet}
										aria-label={words.removeLabel(label(signer))}
										disabled={save.isPending}
										onclick={() => removeAt(shown, index)}
									>
										{words.remove}
									</button>
								{/if}
							</li>
						{/each}
					</ul>
				{/if}
				{#if shown.version > 0}
					<p class="text-13 text-text-3">
						{words.version(shown.version, changed(shown), shown.changed_by)}
					</p>
				{/if}
				{#if save.error}
					<p class="text-14 text-destructive" role="alert">{errorMessage(save.error)}</p>
				{/if}
				{#if editable}
					<form
						class="flex flex-col gap-2"
						aria-busy={save.isPending}
						onsubmit={(event) => {
							event.preventDefault();
							add(shown, { kind: 'key', public_key: publicKey });
						}}
					>
						<h4 class="text-15 font-semibold">{words.addKey}</h4>
						<label for="policy-key" class="text-14 font-medium">{words.keyField}</label>
						<textarea
							id="policy-key"
							rows="4"
							required
							class="{field} font-mono"
							bind:value={publicKey}></textarea>
						<button type="submit" class="w-fit {quiet}" disabled={save.isPending}>
							{save.isPending ? words.saving : words.add}
						</button>
					</form>
					<form
						class="flex flex-col gap-2"
						aria-busy={save.isPending}
						onsubmit={(event) => {
							event.preventDefault();
							add(shown, { kind: 'keyless', issuer, subject });
						}}
					>
						<h4 class="text-15 font-semibold">{words.addKeyless}</h4>
						<label for="policy-issuer" class="text-14 font-medium">{words.issuerField}</label>
						<input id="policy-issuer" type="url" required class={field} bind:value={issuer} />
						<label for="policy-subject" class="text-14 font-medium">{words.subjectField}</label>
						<input id="policy-subject" required class={field} bind:value={subject} />
						<button type="submit" class="w-fit {quiet}" disabled={save.isPending}>
							{save.isPending ? words.saving : words.add}
						</button>
					</form>
				{:else if shown.source === 'settings'}
					<p class="text-14 text-text-2">{words.readOnly}</p>
				{/if}
			{/snippet}
		</Loaded>
	</section>
</Panel>
