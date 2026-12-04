<!-- Home (UX-DR29 base): nothing is connected yet; setup actions arrive with Stories 2.2 and 3.2. -->
<script lang="ts">
	import Surface from '$lib/design/Surface.svelte';
	import { shell, surfaces } from '$lib/messages/catalogue';
</script>

<Surface title={shell.home} summary={surfaces.homeNoSources} />
