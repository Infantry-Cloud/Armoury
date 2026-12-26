<!-- The review panel (EXPERIENCE Review flow, UX-DR16, UX-DR39, UX-DR41): where the decision applies (Story 5.8), two questions, "Why?", Save and next and Decide later. The page shows it for an analyst or admin only and makes a new one for each issue. -->
<script lang="ts">
	import { createMutation, createQuery } from '@tanstack/svelte-query';
	import { onDestroy, tick, untrack } from 'svelte';
	import { registerActions } from '$lib/command/registry';
	import InlineError from '$lib/design/InlineError.svelte';
	import StatusChip from '$lib/design/StatusChip.svelte';
	import { errorMessage } from '$lib/envelope';
	import { keys } from '$lib/messages/catalogue';
	import { review } from '$lib/messages/review';
	import type { FindingGroup } from './issues';
	import { placesQuery } from './places';
	import {
		answeredStatus,
		fixHint,
		needsReason,
		NotSaved,
		PLAN_STATUS,
		saveDecision,
		type Answer,
		type DecisionStatus,
		type Impact,
		type Plan,
		type ReviewWalk,
		type Scope
	} from './review';
	import ReviewScope from './ReviewScope.svelte';

	let {
		issue,
		username,
		from,
		walk,
		history = $bindable(false)
	}: {
		issue: FindingGroup;
		username: string;
		/** The ID of the software that Review was opened from: the choice of Only this software. */
		from?: string;
		walk: ReviewWalk;
		/** History hides the panel: no key saves answers that the person does not see. */
		history?: boolean;
	} = $props();

	let impact = $state<Impact>();
	let plan = $state<Plan>();
	let why = $state('');
	let scope = $state<Scope>('all_places');
	let software = $state(untrack(() => from ?? ''));
	const places = createQuery(() => placesQuery(issue, scope === 'artifact'));
	const place = $derived(places.data?.find(({ artifact_id }) => artifact_id === software));
	/** The decision of the chosen scope, which this one replaces. */
	const before = $derived(scope === 'artifact' ? place?.decision : issue.decision);
	/** The scope that is chosen: a place by its ID; none before a known place is chosen. */
	const chosen = $derived(scope === 'artifact' ? place?.artifact_id : scope);
	let begun = $state(false);
	/** The decision of each scope when the person first saw it while answering; a later one is a change to review. */
	let seen = $state<Record<string, string | null>>({});
	/** The places are read, so what the person sees of the software can be from before their last save. */
	const reading = $derived(
		scope === 'artifact' && places.isFetching && !(chosen && chosen in seen)
	);
	$effect.pre(() => {
		if (begun && chosen && !reading && !(chosen in seen)) seen[chosen] = before?.id ?? null;
	});
	/** Save and next was used without the software, or without the reason that the status needs. */
	let asked = $state(false);
	const status = $derived(answeredStatus(impact, plan));
	const missing = $derived(asked && needsReason(status) && why.trim() === '');
	const noSoftware = $derived(asked && !chosen);

	let questions = $state<HTMLFieldSetElement>();
	let softwareField = $state<HTMLSelectElement>();
	let reasonField = $state<HTMLTextAreaElement>();
	let saveButton = $state<HTMLButtonElement>();

	const save = createMutation(() => ({
		mutationFn: (answer: Answer) => saveDecision(globalThis.fetch, issue, username, answer),
		onSuccess: (now: FindingGroup) => {
			// At the end of the list the panel stays, and a second ⌘↵ must not record the same again.
			impact = plan = undefined;
			why = '';
			scope = 'all_places';
			seen = {};
			begun = asked = false;
			walk.saved(now);
		},
		onError: (error: Error, { software }: Answer) => {
			const changed = error instanceof NotSaved && error.now ? error : undefined;
			// The person now sees the other decision, so the next save supersedes it knowingly.
			if (changed) seen[software ?? 'all_places'] = changed.decision?.id ?? null;
			walk.failed(changed?.now);
		}
	}));
	const failure = $derived(save.error);
	const changed = $derived(failure instanceof NotSaved && failure.now !== undefined);

	function edited() {
		if (begun) return;
		begun = true;
		walk.begin();
	}

	function choose(next: Scope) {
		if (save.isPending || next === scope) return;
		scope = next;
		asked = false;
		edited();
	}

	function submit() {
		if (history || !status || reading || save.isPending) return;
		const noReason = needsReason(status) && why.trim() === '';
		if (!chosen || noReason) {
			asked = true;
			(chosen ? reasonField : softwareField)?.focus();
			return;
		}
		walk.saving();
		save.mutate({
			status,
			why,
			software: place && scope === 'artifact' ? place.artifact_id : undefined,
			seen: seen[chosen] ?? null
		});
	}

	function retry() {
		// Try again goes away while the save runs, so the focus moves to what stays.
		saveButton?.focus();
		submit();
	}

	onDestroy(
		registerActions([
			{
				id: 'review.save-next',
				label: keys.saveNext,
				group: 'actions',
				role: 'analyst',
				run: submit
			},
			{
				id: 'review.open',
				label: review.open,
				group: 'actions',
				role: 'analyst',
				// After the palette, when it ran this, has returned the focus.
				run() {
					history = false;
					walk.show();
					setTimeout(async () => {
						await tick();
						questions?.querySelector('input')?.focus();
					}, 0);
				}
			}
		])
	);

	const legend = 'pb-3 text-15 font-semibold text-text';
	const plans: { plan: Plan; label: string; hint: string }[] = $derived([
		{ plan: 'fix', label: review.fix, hint: fixHint(issue) },
		{ plan: 'reduce', label: review.reduce, hint: review.reduceHint },
		{ plan: 'accept', label: review.accept, hint: review.acceptHint }
	]);
	const row =
		'flex cursor-pointer items-start gap-3 rounded-sm border border-rule px-3.5 py-3 hover:bg-row-hover has-checked:border-[1.5px] has-checked:border-forest-ink';
	const ring =
		'mt-0.5 size-4.5 shrink-0 cursor-pointer appearance-none rounded-full border border-text-3 bg-canvas checked:border-5 checked:border-forest-ink';
</script>

{#snippet words(label: string, hint: string | undefined, result: DecisionStatus | undefined)}
	<span class="flex min-w-0 flex-1 flex-wrap items-start justify-between gap-x-3 gap-y-1.5">
		<span class="flex min-w-0 flex-1 basis-40 flex-col gap-0.5">
			<span class="text-15 font-semibold text-text">{label}</span>
			{#if hint}<span class="text-14 break-words text-text-2">{hint}</span>{/if}
		</span>
		{#if result}<StatusChip status={result} />{/if}
	</span>
{/snippet}

<form
	class="flex flex-col gap-5 border-t border-rule pt-4"
	aria-busy={save.isPending}
	oninput={edited}
	onclickcapture={(event) => {
		// The answers that are sent stay; a disabled field would lose the focus.
		if (save.isPending) event.preventDefault();
	}}
	onsubmit={(event) => {
		event.preventDefault();
		submit();
	}}
	novalidate
	data-review-panel
>
	<ReviewScope
		{issue}
		places={places.data}
		{scope}
		bind:software
		now={before ?? (chosen ? issue.decision : undefined)}
		missing={noSoftware}
		busy={save.isPending}
		{choose}
		bind:field={softwareField}
	/>
	{#if scope === 'artifact' && places.isError && !places.data}
		<InlineError
			message={errorMessage(places.error)}
			onRetry={() => places.refetch({ cancelRefetch: false })}
		/>
	{/if}
	<fieldset bind:this={questions} class="min-w-0">
		<legend class={legend}>{review.impact}</legend>
		<div class="flex flex-col gap-2">
			<label class={row}>
				<input type="radio" name="impact-{issue.id}" value="no" bind:group={impact} class={ring} />
				{@render words(review.no, review.noHint, 'not_affected')}
			</label>
			<label class={row}>
				<input type="radio" name="impact-{issue.id}" value="yes" bind:group={impact} class={ring} />
				{@render words(review.yes, undefined, undefined)}
			</label>
		</div>
	</fieldset>
	{#if impact === 'yes'}
		<fieldset class="min-w-0 border-l border-rule pl-3 sm:ml-2 sm:pl-5">
			<legend class={['float-left w-full', legend]}>{review.plan}</legend>
			<div class="clear-both flex flex-col gap-2">
				{#each plans as option (option.plan)}
					<label class={row}>
						<input
							type="radio"
							name="plan-{issue.id}"
							value={option.plan}
							bind:group={plan}
							class={ring}
						/>
						{@render words(option.label, option.hint, PLAN_STATUS[option.plan])}
					</label>
				{/each}
			</div>
		</fieldset>
	{/if}
	<div class="flex flex-col gap-2">
		<label for="why-{issue.id}" class="text-15 font-semibold text-text">
			{review.why} <span class="font-normal text-text-2">{review.whyNote}</span>
		</label>
		<textarea
			id="why-{issue.id}"
			bind:this={reasonField}
			bind:value={why}
			readonly={save.isPending}
			rows="3"
			aria-required={needsReason(status)}
			aria-invalid={missing}
			aria-describedby={missing ? `why-missing-${issue.id}` : undefined}
			class="min-h-16.5 w-full rounded-sm border border-field-border bg-paper px-3 py-2 text-15 text-text hover:border-text-3"
		></textarea>
		{#if missing}
			<p id="why-missing-{issue.id}" class="text-14 text-clay" data-why-missing>
				{review.whyMissing}
			</p>
		{/if}
	</div>
	{#if failure}
		<InlineError
			message={failure instanceof NotSaved ? failure.message : errorMessage(failure)}
			onRetry={changed ? undefined : retry}
		/>
	{/if}
	<div class="flex flex-col gap-2">
		<div class="flex flex-wrap items-center gap-3">
			<button
				type="submit"
				bind:this={saveButton}
				disabled={!status || reading}
				class="inline-flex min-h-button-height items-center gap-2 rounded-sm bg-primary px-4 font-medium text-primary-foreground hover:bg-lime-hover disabled:opacity-45"
			>
				{save.isPending ? review.saving : keys.saveNext}
				<span class="font-mono text-13" aria-hidden="true">
					{keys.caps.command}{keys.caps.enter}
				</span>
			</button>
			<button
				type="button"
				onclick={walk.later}
				class="inline-flex min-h-button-height items-center rounded-sm border-b border-chip-hover bg-chip px-4 font-medium text-text hover:bg-chip-hover"
			>
				{review.decideLater}
			</button>
		</div>
		<p class="text-13 text-text-3">{review.saved}</p>
	</div>
</form>
