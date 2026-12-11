<!-- The technical-details block (DESIGN.md technical-details, FR12): the vulnerability ID and its aliases, KEV, each CVSS and the raw EPSS value, each with its source and retrieval time; no claim before a snapshot. -->
<script lang="ts">
	import type { FindingGroup } from '$lib/issues/issues';
	import { technical } from '$lib/messages/issues';
	import type { EnrichmentLoaded } from '$lib/posture/posture';

	type Cvss = NonNullable<NonNullable<FindingGroup['details']>['cvss']>[number];

	let { issue, loaded }: { issue: FindingGroup; loaded: EnrichmentLoaded } = $props();

	const details = $derived(issue.details);
	const aliases = $derived(
		(details?.aliases ?? []).filter((alias) => alias !== issue.vulnerability_id)
	);
	const line = (parts: (string | undefined)[]) => parts.filter(Boolean).join(' · ');
	const kev = $derived(
		details?.kev
			? line([
					technical.kevListed(details.kev.added),
					technical.source(technical.kev, details.kev.version, details.kev.retrieved_at)
				])
			: loaded.kev
				? technical.notListed
				: technical.noKevYet
	);
	const epss = $derived(
		details?.epss
			? line([
					String(details.epss.value),
					details.epss.vulnerability_id,
					technical.source(technical.epss, details.epss.version, details.epss.retrieved_at)
				])
			: loaded.epss
				? technical.noScore
				: technical.noEpssYet
	);
	const cvssLine = (cvss: Cvss) =>
		line([
			String(cvss.base_score),
			cvss.vector,
			cvss.record,
			cvss.source ? technical.scoredBy(cvss.source) : undefined,
			technical.grypeSource(cvss.retrieved_at)
		]);
</script>

<section
	aria-labelledby="technical-details-{issue.id}"
	class="border-t border-rule pt-3"
	data-technical-details
>
	<h3 id="technical-details-{issue.id}" class="text-13 font-semibold text-text">
		{technical.heading}
	</h3>
	<dl
		class="mt-1 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 font-mono text-12 break-words text-text-2"
	>
		<dt>{technical.vulnerability}</dt>
		<dd>{issue.vulnerability_id}</dd>
		{#if aliases.length > 0}
			<dt>{technical.aliases}</dt>
			<dd>{aliases.join(', ')}</dd>
		{/if}
		<dt>{technical.kev}</dt>
		<dd data-kev>{kev}</dd>
		{#if details?.cvss && details.cvss.length > 0}
			{#each details.cvss as cvss, index (index)}
				<dt>{technical.cvss} {cvss.version}</dt>
				<dd data-cvss>{cvssLine(cvss)}</dd>
			{/each}
		{:else}
			<dt>{technical.cvss}</dt>
			<dd data-cvss>{details?.cvss ? technical.noneInRecord : technical.notRecordedYet}</dd>
		{/if}
		<dt>{technical.epss}</dt>
		<dd data-epss>{epss}</dd>
	</dl>
</section>
