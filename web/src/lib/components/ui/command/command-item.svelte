<!-- shadcn-svelte Command item in Armoury tokens: a 15px row; the active row is forest on on-forest; no motion. -->
<script lang="ts">
	import { Command as CommandPrimitive } from 'bits-ui';
	import { cn } from '$lib/components/ui/cn.js';

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: CommandPrimitive.ItemProps = $props();
</script>

<CommandPrimitive.Item
	bind:ref
	data-slot="command-item"
	class={cn(
		'flex cursor-pointer items-center gap-3 rounded-sm px-3 py-2 text-15 text-text outline-none select-none data-selected:bg-forest data-selected:text-on-forest',
		className
	)}
	{...restProps}
>
	{@render children?.()}
</CommandPrimitive.Item>
