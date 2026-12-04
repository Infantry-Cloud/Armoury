<!-- A Settings panel that a later story fills: its heading and "Nothing here yet." -->
<script lang="ts">
	import Panel from '../Panel.svelte';

	let { data } = $props();
</script>

<Panel title={data.label} />
