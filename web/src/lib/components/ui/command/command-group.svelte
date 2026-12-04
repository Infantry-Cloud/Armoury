<!-- shadcn-svelte Command group in Armoury tokens: a 13px 600 heading with its count (DESIGN.md command-palette). -->
<script lang="ts">
	import { Command as CommandPrimitive } from 'bits-ui';
	import { cn } from '$lib/components/ui/cn.js';

	let {
		ref = $bindable(null),
		class: className,
		children,
		heading,
		count,
		value,
		...restProps
	}: CommandPrimitive.GroupProps & { heading: string; count?: number } = $props();
</script>

<CommandPrimitive.Group
	bind:ref
	data-slot="command-group"
	class={cn('px-2 pb-2', className)}
	value={value ?? heading}
	{...restProps}
>
	<CommandPrimitive.GroupHeading class="px-3 pt-2 pb-1.5 text-13 font-semibold text-text-2">
		{heading}
		{#if count !== undefined}
			<span class="ml-1 font-medium text-text-3">{count}</span>
		{/if}
	</CommandPrimitive.GroupHeading>
	<CommandPrimitive.GroupItems {children} />
</CommandPrimitive.Group>
