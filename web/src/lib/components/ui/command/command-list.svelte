<!-- shadcn-svelte Command list in Armoury tokens: scrolls inside the dialog; its viewport is the input's aria-controls target. -->
<script lang="ts">
	import { Command as CommandPrimitive } from 'bits-ui';
	import { cn } from '$lib/components/ui/cn.js';

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: CommandPrimitive.ListProps = $props();
</script>

<CommandPrimitive.List
	bind:ref
	data-slot="command-list"
	class={cn('min-h-0 flex-1 scroll-py-2 overflow-x-hidden overflow-y-auto py-2', className)}
	{...restProps}
>
	<CommandPrimitive.Viewport>
		{@render children?.()}
	</CommandPrimitive.Viewport>
</CommandPrimitive.List>
