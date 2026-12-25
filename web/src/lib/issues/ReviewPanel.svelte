<!-- The review panel (EXPERIENCE Review flow, UX-DR16, UX-DR39, UX-DR41): two questions, "Why?", Save and next and Decide later. The page shows it for an analyst or admin only and makes a new one for each issue. -->
<script lang="ts">
	import { createMutation } from '@tanstack/svelte-query';
	import { onDestroy, tick } from 'svelte';
	import { registerActions } from '$lib/command/registry';
	import InlineError from '$lib/design/InlineError.svelte';
	import StatusChip from '$lib/design/StatusChip.svelte';
	import { errorMessage } from '$lib/envelope';
	import { keys } from '$lib/messages/catalogue';
	import { review } from '$lib/messages/review';
	import type { FindingGroup } from './issues';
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
		type ReviewWalk
	} from './review';

	let {
		issue,
		username,
		walk,
		history = $bindable(false)
	}: {
		issue: FindingGroup;
		username: string;
		walk: ReviewWalk;
		/** History hides the panel: no key saves answers that the person does not see. */
		history?: boolean;
	} = $props();

	let impact = $state<Impact>();
	let plan = $state<Plan>();
	let why = $state('');
	/** The decision on the issue when the person began to answer; a later one is a change to review. */
	let seen = $state<string | null>();
	/** Save and next was used without the reason that the status needs. */
	let asked = $state(false);
	const status = $derived(answeredStatus(impact, plan));
	const missing = $derived(asked && needsReason(status) && why.trim() === '');

	let questions = $state<HTMLFieldSetElement>();
	let reasonField = $state<HTMLTextAreaElement>();
	let saveButton = $state<HTMLButtonElement>();

	const save = createMutation(() => ({
		mutationFn: (answer: Answer) => saveDecision(globalThis.fetch, issue, username, answer),
		onSuccess: (now: FindingGroup) => {
			// At the end of the list the panel stays, and a second ⌘↵ must not record the same again.
			impact = plan = seen = undefined;
			why = '';
			asked = false;
			walk.saved(now);
		},
		onError: (error: Error) => {
			const now = error instanceof NotSaved ? error.now : undefined;
			// The person now sees the other decision, so the next save supersedes it knowingly.
			if (now) seen = now.decision?.id ?? null;
			walk.failed(now);
		}
	}));
	const failure = $derived(save.error);
	const changed = $derived(failure instanceof NotSaved && failure.now !== undefined);

	function edited() {
		if (seen !== undefined) return;
		seen = issue.decision?.id ?? null;
		walk.begin();
	}

	function submit() {
		if (history || !status || save.isPending) return;
		if (needsReason(status) && why.trim() === '') {
			asked = true;
			reasonField?.focus();
			return;
		}
		walk.saving();
		save.mutate({ status, why, seen: seen ?? null });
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
				disabled={!status}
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
