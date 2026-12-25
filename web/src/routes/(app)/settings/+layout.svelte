<!-- Settings (UX-DR28): the panel list in the list column, the open panel in the detail column; J and K move through the panels. -->
<script lang="ts">
	import { afterNavigate, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { onDestroy } from 'svelte';
	import { registerActions } from '$lib/command/registry';
	import Surface from '$lib/design/Surface.svelte';
	import { keys, settings, shell, surfaces } from '$lib/messages/catalogue';
	import { PANELS, stepPanel } from './panels';

	let { data, children } = $props();

	const currentLabel = $derived(PANELS.find((panel) => panel.slug === data.panel)?.label);
	// A link to the panel already open still shows it again in the stacked layout.
	let navigation = $state(0);
	afterNavigate(() => (navigation += 1));

	/** Opens the panel `by` places on from the open one; nothing at either end. */
	function step(by: 1 | -1) {
		const next = stepPanel(data.panel, by);
		if (next) void goto(resolve(`/settings/${next.slug}`));
	}
	onDestroy(
		registerActions([
			{ id: 'list.next', label: keys.nextPanel, group: 'actions', run: () => step(1) },
			{ id: 'list.previous', label: keys.previousPanel, group: 'actions', run: () => step(-1) }
		])
	);
</script>

<Surface
	title={shell.settings}
	summary={surfaces.settingsSummary}
	open={data.open}
	current={currentLabel}
	{navigation}
>
	{#snippet list()}
		<nav aria-label={settings.panels}>
			<ul>
				{#each PANELS as panel (panel.slug)}
					{@const current = panel.slug === data.panel}
					<li>
						<!-- eslint-disable svelte/no-navigation-without-resolve -- an app-root path, as in Sidebar.svelte -->
						<a
							href="/settings/{panel.slug}"
							aria-current={current ? 'page' : undefined}
							class={[
								'block px-list-gutter py-row-y-summary text-15 font-semibold -outline-offset-2',
								current
									? 'bg-forest text-on-forest focus-visible:outline-lime'
									: 'text-text hover:bg-row-hover'
							]}
						>
							{panel.label}
						</a>
						<!-- eslint-enable svelte/no-navigation-without-resolve -->
					</li>
				{/each}
			</ul>
		</nav>
	{/snippet}
	{@render children()}
</Surface>
