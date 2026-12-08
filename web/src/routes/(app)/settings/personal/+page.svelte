<!-- Settings → Personal: the Light / Dark theme and the single-key shortcut switch, saved to the server at once, and the keyboard map. -->
<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import KeyboardMap from '$lib/command/KeyboardMap.svelte';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import InlineError from '$lib/design/InlineError.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import { errorMessage } from '$lib/envelope';
	import { failures, personal, settings } from '$lib/messages/catalogue';
	import {
		loadPreferences,
		preferencesKey,
		savePreferences,
		type Preferences
	} from '$lib/theme/preferences';
	import Panel from '../Panel.svelte';

	let { data } = $props();

	const queryClient = useQueryClient();
	const key = $derived(preferencesKey(data.user?.username ?? ''));
	const preferences = createQuery(() => ({
		queryKey: key,
		queryFn: () => loadPreferences(globalThis.fetch),
		enabled: Boolean(data.user)
	}));

	// The user's latest choice until the server stores it; a failed save keeps it on screen.
	let chosen = $state<Preferences | null>(null);
	// One scope: each PUT replaces both fields, so saves run one at a time and in click order.
	const save = createMutation(() => ({
		scope: { id: 'preferences' },
		mutationFn: savePreferences,
		onSuccess: (saved: Preferences, sent: Preferences) => {
			queryClient.setQueryData(key, saved);
			if (chosen === sent) chosen = null;
		}
	}));

	function choose(stored: Preferences, change: Partial<Preferences>) {
		const shown = chosen ?? stored;
		const next = { ...shown, ...change };
		// The pressed option needs no request.
		if (next.theme === shown.theme && next.single_key_shortcuts === shown.single_key_shortcuts) {
			return;
		}
		chosen = next;
		save.mutate(chosen);
	}

	const THEMES = [
		{ label: personal.light, value: { theme: 'light' } },
		{ label: personal.dark, value: { theme: 'dark' } }
	] as const;
	const SHORTCUTS = [
		{ label: personal.on, value: { single_key_shortcuts: true } },
		{ label: personal.off, value: { single_key_shortcuts: false } }
	] as const;
</script>

{#snippet segmented(
	label: string,
	options: readonly { label: string; value: Partial<Preferences> }[],
	stored: Preferences
)}
	{@const shown = chosen ?? stored}
	<div
		role="group"
		aria-label={label}
		class="inline-flex w-fit gap-1 rounded-md border border-rule p-0.75"
	>
		{#each options as option (option.label)}
			{@const pressed = Object.entries(option.value).every(
				([name, value]) => shown[name as keyof Preferences] === value
			)}
			<button
				type="button"
				aria-pressed={pressed}
				class={[
					'h-button-height-sm rounded-sm px-4 text-14 font-medium',
					pressed
						? 'bg-forest text-on-forest focus-visible:outline-lime'
						: 'text-text-2 hover:bg-row-hover'
				]}
				onclick={() => choose(stored, option.value)}
			>
				{option.label}
			</button>
		{/each}
	</div>
{/snippet}

<Panel title={settings.personal}>
	<Loaded query={preferences}>
		{#snippet skeleton()}
			<Skeleton class="h-5 w-24" />
			<Skeleton class="mt-3 h-10 w-44" />
			<Skeleton class="mt-8 h-5 w-40" />
			<Skeleton class="mt-3 h-10 w-36" />
		{/snippet}
		{#snippet children(stored)}
			{#if stored}
				<div class="flex flex-col gap-8">
					<div class="flex flex-col gap-3">
						<h3 class="text-17 font-semibold">{personal.theme}</h3>
						{@render segmented(personal.theme, THEMES, stored)}
					</div>
					<div class="flex flex-col gap-3">
						<h3 class="text-17 font-semibold">{personal.shortcuts}</h3>
						<p class="text-14 text-text-2">{personal.shortcutsHint}</p>
						{@render segmented(personal.shortcuts, SHORTCUTS, stored)}
						<div class="mt-3 max-w-xl">
							<KeyboardMap heading="h4" role={data.user?.role} />
						</div>
					</div>
					{#if save.isError && chosen}
						{@const retry = chosen}
						<InlineError message={errorMessage(save.error)} onRetry={() => save.mutate(retry)} />
					{/if}
				</div>
			{:else}
				<!-- loadPreferences answers null on a 401. -->
				<InlineError message={failures.sessionEnded} />
			{/if}
		{/snippet}
	</Loaded>
</Panel>
