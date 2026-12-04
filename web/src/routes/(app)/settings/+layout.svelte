<!-- Settings (UX-DR28): the panel list in the list column, the open panel in the detail column. -->
<script lang="ts">
	import Surface from '$lib/design/Surface.svelte';
	import { PANELS } from './panels';

	let { data, children } = $props();
</script>

<Surface title="Settings" summary="How Armoury is set up, and your own preferences.">
	{#snippet list()}
		<nav aria-label="Settings panels">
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
