<!-- Root layout: loads the global stylesheet and renders the page. -->
<script lang="ts">
	import './layout.css';

	let { children } = $props();
</script>

{@render children()}
