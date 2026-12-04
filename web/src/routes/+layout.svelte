<!-- Root layout: loads the global stylesheet, applies the user's theme and renders the page. -->
<script lang="ts">
	import './layout.css';
	import { applyTheme } from '$lib/theme/preferences';

	let { data, children } = $props();

	// ponytail: before the first answer the page is Light, so a dark user sees a short light flash on a cold load. Upgrade path: an inline paint hint in app.html.
	// Signed out is Light; a failed read (null) keeps the theme already on the page.
	$effect(() => {
		if (!data.user) applyTheme('light');
		else if (data.preferences) applyTheme(data.preferences.theme);
	});
</script>

{@render children()}
