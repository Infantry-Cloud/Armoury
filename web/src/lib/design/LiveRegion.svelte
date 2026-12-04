<!-- The one polite live region of the shell (UX-DR34 f): visually hidden, read out when its message changes. -->
<script lang="ts">
	let { message }: { message: string } = $props();
</script>

<div role="status" aria-live="polite" aria-atomic="true" class="sr-only">{message}</div>
