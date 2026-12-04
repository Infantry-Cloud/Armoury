<!-- shadcn-svelte Dialog overlay in Armoury tokens: the DESIGN.md scrim, no blur and no motion. -->
<script lang="ts">
	import { Dialog as DialogPrimitive } from 'bits-ui';
	import { cn } from '$lib/components/ui/cn.js';

	let {
		ref = $bindable(null),
		class: className,
		...restProps
	}: DialogPrimitive.OverlayProps = $props();
</script>

<DialogPrimitive.Overlay
	bind:ref
	data-slot="dialog-overlay"
	class={cn('fixed inset-0 z-50 bg-scrim', className)}
	{...restProps}
/>
