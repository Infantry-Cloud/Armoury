<!-- shadcn-svelte Dialog content in Armoury tokens: canvas, rounded-lg and the one product shadow (DESIGN.md command-palette); no close button and no motion. -->
<script lang="ts">
	import { Dialog as DialogPrimitive } from 'bits-ui';
	import type { Snippet } from 'svelte';
	import { cn, type WithoutChildrenOrChild } from '$lib/components/ui/cn.js';
	import DialogOverlay from './dialog-overlay.svelte';

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithoutChildrenOrChild<DialogPrimitive.ContentProps> & { children: Snippet } = $props();
</script>

<DialogPrimitive.Portal>
	<DialogOverlay />
	<DialogPrimitive.Content
		bind:ref
		data-slot="dialog-content"
		class={cn(
			'fixed top-[12vh] left-1/2 z-50 flex max-h-[76vh] w-165 max-w-[calc(100%-2rem)] -translate-x-1/2 flex-col overflow-hidden rounded-lg bg-canvas text-text shadow-[0_30px_70px_-20px_var(--shadow-far),0_4px_12px_var(--shadow-near)] outline-none',
			className
		)}
		{...restProps}
	>
		{@render children()}
	</DialogPrimitive.Content>
</DialogPrimitive.Portal>
