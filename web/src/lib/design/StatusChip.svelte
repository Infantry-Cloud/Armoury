<!-- The review-status chip (DESIGN.md status-chip, UX-DR9): the word with its drawn icon, neutral grey in every status. -->
<script lang="ts">
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import Check from '@lucide/svelte/icons/check';
	import Circle from '@lucide/svelte/icons/circle';
	import Contrast from '@lucide/svelte/icons/contrast';
	import Flag from '@lucide/svelte/icons/flag';
	import { REVIEW_STATUSES, type ReviewStatus } from '$lib/messages/catalogue';

	let { status, selected = false }: { status: ReviewStatus; selected?: boolean } = $props();

	const ICONS = {
		untriaged: Circle,
		not_affected: Check,
		fix_planned: ArrowRight,
		mitigated: Contrast,
		accepted: Flag
	} as const;
	const Icon = $derived(ICONS[status]);
</script>

<span
	class={[
		'inline-flex shrink-0 items-center gap-1.5 rounded-sm px-2 py-0.5 text-13',
		selected ? 'bg-sel-chip text-sage-hi' : 'bg-chip text-text-2'
	]}
	data-status-chip
>
	<Icon class="size-3" aria-hidden="true" />{REVIEW_STATUSES[status]}
</span>
