<!-- The review-status chip (DESIGN.md status-chip, UX-DR9): the word with its drawn icon, neutral grey in every status; Mixed when places have their own status (UX-DR38). -->
<script lang="ts">
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import Check from '@lucide/svelte/icons/check';
	import Circle from '@lucide/svelte/icons/circle';
	import Contrast from '@lucide/svelte/icons/contrast';
	import Flag from '@lucide/svelte/icons/flag';
	import Layers from '@lucide/svelte/icons/layers';
	import { mixedStatus, REVIEW_STATUSES, type ReviewStatus } from '$lib/messages/catalogue';

	let {
		status,
		mixed = 0,
		places = 0,
		selected = false
	}: {
		status: ReviewStatus;
		/** The places of a finding that differ from `status`, of its `places`. */
		mixed?: number;
		places?: number;
		selected?: boolean;
	} = $props();

	const ICONS = {
		untriaged: Circle,
		not_affected: Check,
		fix_planned: ArrowRight,
		mitigated: Contrast,
		accepted: Flag
	} as const;
	const Icon = $derived(mixed > 0 ? Layers : ICONS[status]);
</script>

<span
	class={[
		'inline-flex shrink-0 items-center gap-1.5 rounded-sm px-2 py-0.5 text-13',
		selected ? 'bg-sel-chip text-sage-hi' : 'bg-chip text-text-2'
	]}
	data-status-chip
>
	<Icon class="size-3" aria-hidden="true" />{#if mixed > 0}
		<span aria-hidden="true">{mixedStatus.label(mixed, places)}</span>
		<span class="sr-only">{mixedStatus.name(mixed, places)}</span>
	{:else}{REVIEW_STATUSES[status]}{/if}
</span>
