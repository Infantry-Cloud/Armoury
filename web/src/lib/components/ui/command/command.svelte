<!-- shadcn-svelte Command root in Armoury tokens: canvas and text, no radius of its own (the dialog has it). -->
<script lang="ts">
	import { Command as CommandPrimitive } from 'bits-ui';
	import { cn } from '$lib/components/ui/cn.js';

	let {
		ref = $bindable(null),
		value = $bindable(''),
		class: className,
		...restProps
	}: CommandPrimitive.RootProps = $props();
</script>

<CommandPrimitive.Root
	bind:value
	bind:ref
	data-slot="command"
	class={cn('flex min-h-0 flex-1 flex-col bg-canvas text-text', className)}
	{...restProps}
/>
