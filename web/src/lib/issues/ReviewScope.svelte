<!-- Where a decision applies (EXPERIENCE Findings → Review scope, Story 5.8): all places or one piece of software, how many places that changes now, and the decision that applies there. -->
<script lang="ts">
	import Segmented from '$lib/design/Segmented.svelte';
	import StatusChip from '$lib/design/StatusChip.svelte';
	import { reviewScope } from '$lib/messages/review';
	import type { FindingGroup } from './issues';
	import { placeNames, type PlaceReview } from './places';
	import type { Decision, Scope } from './review';

	let {
		issue,
		places,
		scope,
		software = $bindable(),
		now,
		missing,
		busy,
		choose,
		field = $bindable()
	}: {
		issue: FindingGroup;
		/** Absent while they load. */
		places?: PlaceReview[];
		scope: Scope;
		/** The ID of the chosen place; empty for none. */
		software: string;
		/** The decision that applies there now: the software's own, else the one for all places. */
		now?: Decision;
		/** Save and next was used without a choice. */
		missing: boolean;
		/** A save runs: what was sent stays. */
		busy: boolean;
		choose: (scope: Scope) => void;
		field?: HTMLSelectElement;
	} = $props();

	const uid = $props.id();
	/** The key that still moves the focus while a save runs. */
	const LEAVES = { Tab: true };
	const names = $derived(placeNames(places ?? []));
	const one = $derived(scope === 'artifact');
	const chosen = $derived(!one || names.has(software));
</script>

<div class="flex flex-col items-start gap-3" data-review-scope>
	<p id="scope-{uid}" class="text-15 font-semibold text-text">{reviewScope.legend}</p>
	<Segmented
		labelledby="scope-{uid}"
		options={[
			{
				label: reviewScope.allPlaces(issue.places),
				pressed: !one,
				choose: () => choose('all_places')
			},
			{ label: reviewScope.one, pressed: one, choose: () => choose('artifact') }
		]}
	/>
	{#if one}
		<div class="flex w-full flex-col gap-2">
			<label
				class="flex min-h-field-height w-full min-w-0 flex-wrap items-center gap-2 rounded-sm border border-field-border bg-canvas px-3 text-14 text-text-2 hover:border-text-3"
			>
				<span>{reviewScope.software}</span>
				<select
					bind:this={field}
					bind:value={() => (names.has(software) ? software : ''), (id) => (software = id)}
					aria-required="true"
					aria-invalid={missing}
					aria-describedby={missing ? `software-missing-${uid}` : undefined}
					onmousedown={(event) => busy && event.preventDefault()}
					onkeydown={(event) => busy && !(event.key in LEAVES) && event.preventDefault()}
					class="min-w-0 flex-1 self-stretch bg-canvas font-semibold text-text"
				>
					<option value="" disabled>{places ? reviewScope.choose : reviewScope.loading}</option>
					{#each names as [id, name] (id)}
						<option value={id}>{name}</option>
					{/each}
				</select>
			</label>
			{#if missing}
				<p id="software-missing-{uid}" class="text-14 text-clay" data-software-missing>
					{reviewScope.missing}
				</p>
			{/if}
		</div>
	{/if}
	<div class="flex flex-col items-start gap-1.5 text-14 text-text-2">
		<p aria-live="polite" data-changes>
			{one
				? reviewScope.changesOne(issue.places)
				: reviewScope.changesAll(issue.places, issue.own_decisions)}
		</p>
		{#if now}
			<div class="flex flex-wrap items-center gap-x-3 gap-y-1.5" data-applies-now>
				<StatusChip status={now.status} />
				<p class="min-w-0">
					{now.scope === 'artifact'
						? reviewScope.oneNow(now.author, now.decided_at, now.status !== issue.triage_status)
						: reviewScope.allNow(now.author, now.decided_at)}
				</p>
			</div>
		{:else if chosen}
			<p data-applies-now>{reviewScope.noneNow}</p>
		{/if}
	</div>
</div>
