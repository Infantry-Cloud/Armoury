<!-- Settings (UX-DR28): the panel list in the list column, the open panel in the detail column. -->
<script lang="ts">
	import { afterNavigate } from '$app/navigation';
	import Surface from '$lib/design/Surface.svelte';
	import { settings, shell, surfaces } from '$lib/messages/catalogue';
	import { PANELS } from './panels';

	let { data, children } = $props();

	const currentLabel = $derived(PANELS.find((panel) => panel.slug === data.panel)?.label);
	// A link to the panel already open still shows it again in the stacked layout.
	let navigation = $state(0);
	afterNavigate(() => (navigation += 1));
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
								'block px-list-gutter py-row-y-summary text-15 font-semibold',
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
