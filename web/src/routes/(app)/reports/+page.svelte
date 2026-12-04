<!-- Reports: an empty surface until audit reports arrive. -->
<script lang="ts">
	import Surface from '$lib/design/Surface.svelte';
	import { shell, surfaces } from '$lib/messages/catalogue';
</script>

<Surface title={shell.reports} summary={surfaces.nothingYet} />
