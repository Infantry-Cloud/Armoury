<!-- The technical-details block (DESIGN.md technical-details, FR12): the vulnerability ID, its aliases and what found it (Story 4.13), the severity and its record (Story 5.1), KEV, each CVSS (Grype DB, CNA), the OSV severity and the raw EPSS value, each with its own source and retrieval time, why the issue has its place in the order and when it was checked; no claim before a snapshot. -->
<script lang="ts">
	import type { FindingGroup, FindingOrder } from '$lib/issues/issues';
	import { foundByWords, technical } from '$lib/messages/issues';
	import { reviewFacts } from '$lib/messages/review';
	import type { EnrichmentLoaded } from '$lib/posture/posture';

	type Details = NonNullable<FindingGroup['details']>;
	type Cvss = NonNullable<Details['cvss']>[number];
	type Cna = NonNullable<Details['cna']>;
	type Osv = NonNullable<Details['osv']>;

	type Props = {
		issue: FindingGroup;
		loaded: EnrichmentLoaded;
		/** Absent while it loads. */
		order?: FindingOrder;
		/** The order could not be read. */
		orderFailed?: boolean;
		/** The age of the check of the place that was checked longest ago; absent while it loads. */
		checked?: string;
	};
	let { issue, loaded, order, orderFailed = false, checked }: Props = $props();

	const details = $derived(issue.details);
	const aliases = $derived(
		(details?.aliases ?? []).filter((alias) => alias !== issue.vulnerability_id)
	);
	const line = (parts: (string | undefined)[]) => parts.filter(Boolean).join(' · ');
	const severity = $derived.by(() => {
		const input = order?.inputs.find((input) => input.input === 'severity');
		return input && line([input.words, technical.orderSource(input.source, input.retrieved_at)]);
	});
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
	const cna = $derived(
		details?.cna
			? line([
					details.cna.cve_id,
					details.cna.assigner ? technical.assignedBy(details.cna.assigner) : undefined,
					details.cna.cvss.length === 0 ? technical.noCnaScore : undefined,
					technical.cveListSource(details.cna.retrieved_at)
				])
			: loaded.cveList
				? technical.noCveRecord
				: technical.noCveListYet
	);
	const osv = $derived(
		details?.osv
			? line([details.osv.id, technical.osvSource(details.osv.retrieved_at)])
			: loaded.osv
				? technical.noOsvRecord
				: technical.noOsvYet
	);
	const cnaCvssLine = (record: Cna, cvss: Cna['cvss'][number]) =>
		line([
			String(cvss.base_score),
			cvss.vector,
			record.cve_id,
			record.assigner ? technical.scoredBy(record.assigner) : undefined,
			technical.cveListSource(record.retrieved_at)
		]);
	const severityLine = (record: Osv, severity: Osv['severity'][number]) =>
		line([severity.score, record.id, technical.osvSource(record.retrieved_at)]);
	// Story 4.13: an OSV finding's CVSS comes from its OSV record, not a Grype record.
	const cvssLine = (cvss: Cvss) =>
		line([
			String(cvss.base_score),
			cvss.vector,
			cvss.record,
			cvss.source === 'osv'
				? technical.osvSource(cvss.retrieved_at)
				: line([
						cvss.source ? technical.scoredBy(cvss.source) : undefined,
						technical.grypeSource(cvss.retrieved_at)
					])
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
		{#each issue.sources as source (source)}
			<dt>{technical.foundBy}</dt>
			<dd data-found-by>{foundByWords(source)}</dd>
		{/each}
		{#if severity}
			<dt>{technical.severity}</dt>
			<dd data-severity-source>{severity}</dd>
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
		<dt>{technical.cveRecord}</dt>
		<dd data-cna>{cna}</dd>
		{#if details?.cna}
			{#each details.cna.cvss as cvss, index (index)}
				<dt>{technical.cvss} {cvss.version}</dt>
				<dd data-cna-cvss>{cnaCvssLine(details.cna, cvss)}</dd>
			{/each}
		{/if}
		<dt>{technical.osv}</dt>
		<dd data-osv>{osv}</dd>
		{#if details?.osv}
			{#each details.osv.severity as severity, index (index)}
				<dt>{technical.osvSeverity(severity.type)}</dt>
				<dd data-osv-severity>{severityLine(details.osv, severity)}</dd>
			{/each}
		{/if}
		<dt>{technical.epss}</dt>
		<dd data-epss>{epss}</dd>
		{#if order || orderFailed}
			<dt>{technical.order}</dt>
			<dd data-order>{order?.words ?? technical.orderNotRead}</dd>
		{/if}
	</dl>
	{#if checked}
		<p class="mt-2 text-12 text-text-3" data-checked>{reviewFacts.checked(checked)}</p>
	{/if}
</section>
