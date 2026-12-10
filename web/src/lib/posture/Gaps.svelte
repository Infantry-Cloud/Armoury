<!-- The coverage-gap rows of a posture answer, each linked to its cause (Home's band and Software). -->
<script lang="ts">
	import GapRow from '$lib/design/GapRow.svelte';
	import {
		GAP_LINK_LABELS,
		gapHeading,
		gapLink,
		gapSentence,
		type GapLink,
		type Posture
	} from './posture';

	/** `here`: the page's own cause, whose rows carry no link. */
	let { posture, here }: { posture: Posture; here?: GapLink } = $props();

	// App-root paths, as in Sidebar.svelte and the Settings panel list.
	const HREFS: Record<GapLink, string> = {
		connections: '/settings/connections',
		sources: '/settings/sources',
		software: '/software'
	};
</script>

{#each posture.gaps as gap, index (`${gap.kind}-${gap.source?.connection_id ?? gap.cluster?.cluster_id ?? index}`)}
	<GapRow
		heading={gapHeading(gap)}
		count={gap.count}
		sentence={gapSentence(gap, posture.as_of)}
		href={gapLink(gap) === here ? undefined : HREFS[gapLink(gap)]}
		linkLabel={GAP_LINK_LABELS[gapLink(gap)]}
		terms={gap.media_types ?? []}
	/>
{/each}
