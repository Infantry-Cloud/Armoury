<!-- shadcn-svelte Dialog title. -->
<script lang="ts">
	import { Dialog as DialogPrimitive } from 'bits-ui';

	let { ref = $bindable(null), ...restProps }: DialogPrimitive.TitleProps = $props();
</script>

<DialogPrimitive.Title bind:ref data-slot="dialog-title" {...restProps} />
