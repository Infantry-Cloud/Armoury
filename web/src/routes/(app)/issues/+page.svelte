<!-- Issues: an empty surface until the Issues list arrives (Epic 5). -->
<script lang="ts">
	import Surface from '$lib/design/Surface.svelte';
	import { shell, surfaces } from '$lib/messages/catalogue';
</script>

<Surface title={shell.issues} summary={surfaces.nothingYet} />
