<!-- An unknown Settings panel: a 404 inside the shell, under the panel list. -->
<script lang="ts">
	import { settings } from '$lib/messages/catalogue';
	import Panel from './Panel.svelte';
</script>

<Panel title={settings.notFound}>
	<p class="text-text-2">{settings.noSuchPanel}</p>
</Panel>
