<!-- Software: an empty surface until the software inventory arrives. -->
<script lang="ts">
	import Surface from '$lib/design/Surface.svelte';
	import { shell, surfaces } from '$lib/messages/catalogue';
</script>

<Surface title={shell.software} summary={surfaces.nothingYet} />
