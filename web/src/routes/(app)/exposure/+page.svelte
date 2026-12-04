<!-- Exposure: an empty surface until the exposure map arrives. -->
<script lang="ts">
	import Surface from '$lib/design/Surface.svelte';
	import { shell, surfaces } from '$lib/messages/catalogue';
</script>

<Surface title={shell.exposure} summary={surfaces.nothingYet} />
