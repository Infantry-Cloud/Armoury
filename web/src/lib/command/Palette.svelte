<!-- The ⌘K palette (UX-DR6, DESIGN.md command-palette): search, Switch theme… and Keyboard shortcuts in the one 660px dialog. -->
<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import { createMutation, useQueryClient } from '@tanstack/svelte-query';
	import { tick } from 'svelte';
	import * as Command from '$lib/components/ui/command';
	import * as Dialog from '$lib/components/ui/dialog';
	import InlineError from '$lib/design/InlineError.svelte';
	import Kbd from '$lib/design/Kbd.svelte';
	import LiveRegion from '$lib/design/LiveRegion.svelte';
	import { ApiError, errorMessage } from '$lib/envelope';
	import { failures, palette, personal, shell } from '$lib/messages/catalogue';
	import {
		loadPreferences,
		preferencesKey,
		savePreferences,
		type Preferences,
		type Theme
	} from '$lib/theme/preferences';
	import KeyboardMap from './KeyboardMap.svelte';
	import type { Action, Group, PalettePage } from './registry';
	import { resultCount, search } from './search';

	let {
		open = $bindable(false),
		page = $bindable('search'),
		actions,
		username,
		theme,
		returnTo
	}: {
		open?: boolean;
		page?: PalettePage;
		actions: Action[];
		username: string;
		/** The stored theme, marked current on the theme page. */
		theme?: Theme;
		/** The element that held focus before the palette opened. */
		returnTo: HTMLElement | null;
	} = $props();

	const GROUP_LABELS: Record<Group, string> = {
		issues: shell.issues,
		software: shell.software,
		exposure: shell.exposure,
		actions: palette.actions
	};
	const COMMON = ['go.issues', 'go.software', 'go.exposure', 'palette.theme'];
	const THEMES: { value: Theme; label: string }[] = [
		{ value: 'light', label: personal.light },
		{ value: 'dark', label: personal.dark }
	];

	let query = $state('');
	let input = $state<HTMLInputElement | null>(null);
	const searching = $derived(page === 'search' && query.trim() !== '');
	const results = $derived(search(actions, query));
	const count = $derived(resultCount(results));
	const common = $derived(COMMON.flatMap((id) => actions.find((action) => action.id === id) ?? []));
	const announcement = $derived(
		searching ? (count > 0 ? palette.results(count) : palette.noMatch) : ''
	);

	const queryClient = useQueryClient();
	const key = $derived(preferencesKey(username));
	// The same scope as Settings → Personal: each PUT replaces both fields, so saves run in order.
	const SAVE_KEY = ['palette', 'theme'];
	const save = createMutation(() => ({
		mutationKey: SAVE_KEY,
		scope: { id: 'preferences' },
		mutationFn: async (next: Theme) => {
			const stored = await queryClient.ensureQueryData({
				queryKey: key,
				queryFn: () => loadPreferences(globalThis.fetch)
			});
			if (!stored) throw new ApiError(401, failures.sessionEnded, 'GET /api/v1/me/preferences');
			return savePreferences({ ...stored, theme: next });
		},
		onSuccess: (saved: Preferences) => queryClient.setQueryData(key, saved)
	}));

	// Counts the closes, so a save that ends after Esc does not close a palette opened again since.
	let closes = 0;
	function saveTheme(next: Theme) {
		const at = closes;
		save.mutate(next, {
			onSuccess: () => {
				if (at === closes) open = false;
			}
		});
	}

	// NOTE: `save.isPending` lags a timer tick behind `mutate`, so an Esc right after a choice reads the cache instead.
	const saving = () => queryClient.isMutating({ mutationKey: SAVE_KEY }) > 0;

	/** Leaving the theme page drops its settled error; a save in flight keeps its result for the next visit. */
	function leaveTheme() {
		if (page === 'theme' && !saving()) save.reset();
	}

	// A click on a page action leaves focus on the row, so the input takes it back and typing searches.
	$effect(() => {
		if (open && page) void tick().then(() => input?.focus());
	});

	/** Runs an action after closing; an action that opens a palette page opens it again at once. */
	function select(action: Action) {
		leaveTheme();
		query = '';
		open = false;
		action.run();
	}

	/** Every close (Esc, the scrim, ⌘K, a run action) clears the palette and returns focus. */
	function closed(event: Event) {
		event.preventDefault();
		query = '';
		closes += 1;
		if (!saving()) save.reset();
		returnTo?.focus();
	}
</script>

{#snippet matched(label: string, range: [number, number] | null)}
	{#if range}
		<!-- prettier-ignore -->
		<span>{label.slice(0, range[0])}<span class="underline underline-offset-3">{label.slice(range[0], range[1])}</span>{label.slice(range[1])}</span>
	{:else}
		<span>{label}</span>
	{/if}
{/snippet}

{#snippet item(action: Action, range: [number, number] | null)}
	<Command.Item value={action.id} onSelect={() => select(action)}>
		{@render matched(action.label, range)}
	</Command.Item>
{/snippet}

<Dialog.Root bind:open>
	<Dialog.Content onCloseAutoFocus={closed}>
		<Dialog.Title class="sr-only">{palette.title}</Dialog.Title>
		<Command.Root shouldFilter={false} vimBindings={false} label={palette.title}>
			<Command.Input
				bind:ref={input}
				bind:value={query}
				placeholder={shell.search}
				oninput={() => {
					leaveTheme();
					page = 'search';
				}}
			>
				{#snippet end()}
					<Kbd aria-hidden="true" class="shrink-0">{palette.escape}</Kbd>
				{/snippet}
			</Command.Input>
			<LiveRegion message={announcement} />
			{#if page === 'shortcuts'}
				<!-- The input's aria-controls needs the (empty) list in the page. -->
				<Command.List class="hidden" aria-label={palette.shortcuts} />
				<!-- Focusable, so the keyboard can scroll the map at 200% text. -->
				<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
				<div
					role="region"
					aria-label={palette.shortcuts}
					tabindex="0"
					class="min-h-0 flex-1 overflow-y-auto px-5 py-4"
				>
					<KeyboardMap />
				</div>
			{:else if page === 'theme'}
				<Command.List aria-label={personal.theme}>
					<Command.Group heading={personal.theme} value="theme">
						{#each THEMES as option (option.value)}
							<Command.Item value="theme.{option.value}" onSelect={() => saveTheme(option.value)}>
								<span class="flex-1">{option.label}</span>
								{#if option.value === theme}
									<Check class="size-4 shrink-0" />
									<span class="text-13">{palette.current}</span>
								{/if}
							</Command.Item>
						{/each}
					</Command.Group>
				</Command.List>
			{:else if searching && count === 0}
				<p class="px-5 pt-4 text-15 text-text-2">{palette.noMatch}</p>
				<Command.List aria-label={palette.commonActions}>
					<Command.Group heading={palette.commonActions} count={common.length} value="common">
						{#each common as action (action.id)}
							{@render item(action, null)}
						{/each}
					</Command.Group>
				</Command.List>
			{:else}
				<Command.List aria-label={palette.title}>
					{#each results as { group, items } (group)}
						<Command.Group heading={GROUP_LABELS[group]} count={items.length} value={group}>
							{#each items as { id, action, range } (id)}
								{@render item(action, searching ? range : null)}
							{/each}
						</Command.Group>
					{/each}
				</Command.List>
			{/if}
		</Command.Root>
		{#if page === 'theme' && save.isError && save.variables}
			{@const retry = save.variables}
			<div class="px-5 pb-4">
				<InlineError message={errorMessage(save.error)} onRetry={() => saveTheme(retry)} />
			</div>
		{/if}
		<div
			class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-t border-rule bg-paper px-5 py-2.5 text-13 text-text-2"
		>
			<span>{page === 'shortcuts' ? palette.footerClose : palette.footerKeys}</span>
			<span>{page === 'shortcuts' ? palette.footerTurnOff : palette.footerFinds}</span>
		</div>
	</Dialog.Content>
</Dialog.Root>
