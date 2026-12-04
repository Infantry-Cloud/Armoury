<!-- Issues: an empty surface until posture data arrives (no badge until then). -->
<script lang="ts">
	import Surface from '$lib/design/Surface.svelte';
	import { shell, surfaces } from '$lib/messages/catalogue';
</script>

<Surface title={shell.issues} summary={surfaces.nothingYet} />
