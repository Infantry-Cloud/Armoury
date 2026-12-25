<!-- What vendors say (VEX) (EXPERIENCE Findings, Story 5.7): each current claim with its source, how many places it covers, its reason and how it was matched. Text only, never a status chip: a chip is a person's decision. -->
<script lang="ts">
	import { JUSTIFICATION_WORDS, vendorClaims as words } from '$lib/messages/review';
	import type { FindingGroup, VendorClaim } from './issues';

	let { claims, issue }: { claims: VendorClaim[]; issue: FindingGroup } = $props();

	const uid = $props.id();
	/** The document, the rule that matched, the vendor's own ID where it is not the key ID, and who imported it: nobody checks the vendor's name. */
	const source = ({ document, rule, vulnerability_id: id }: VendorClaim) =>
		[
			words.document(document.document_id, document.version),
			words.matched(rule),
			...(id === issue.vulnerability_id ? [] : [words.named(id)]),
			words.importedBy(document.imported_by, document.imported_at)
		].join(' · ');
</script>

<section
	aria-labelledby="vendors-{uid}"
	class="flex flex-col gap-3 border-t border-rule pt-4"
	data-vendor-claims
>
	<h3 id="vendors-{uid}" class="text-17 font-semibold text-text">{words.title}</h3>
	<ul class="flex max-w-[58ch] flex-col gap-4">
		{#each claims as claim, at (at)}
			<li class="flex flex-col gap-1 text-14 wrap-anywhere text-text" data-vendor-claim>
				<p class="text-15 font-semibold">
					{words.claim(claim.status, claim.vendor, {
						at: claim.stated_at,
						dated: claim.stated_at !== claim.document.imported_at
					})}
				</p>
				<p class="text-text-2">{words.places(claim.places, issue.places)}</p>
				{#if claim.justification}
					<p>
						{JUSTIFICATION_WORDS[claim.justification]}
						<span class="font-mono text-12 text-text-3">{claim.justification}</span>
					</p>
				{/if}
				{#if claim.text}
					<p class="whitespace-pre-wrap">{claim.text}</p>
				{/if}
				<p class="text-13 text-text-3">{source(claim)}</p>
			</li>
		{/each}
	</ul>
	<p class="text-13 text-text-2">{words.displayOnly}</p>
</section>
