<!-- shadcn-svelte Command input in Armoury tokens: the 17px input row with its search icon (DESIGN.md command-palette). -->
<script lang="ts">
	import { Command as CommandPrimitive } from 'bits-ui';
	import SearchIcon from '@lucide/svelte/icons/search';
	import type { Snippet } from 'svelte';
	import { cn } from '$lib/components/ui/cn.js';

	let {
		ref = $bindable(null),
		value = $bindable(''),
		class: className,
		end,
		...restProps
	}: CommandPrimitive.InputProps & { end?: Snippet } = $props();
</script>

<div data-slot="command-input-wrapper" class="flex items-center gap-3 border-b border-rule px-5">
	<SearchIcon class="size-5 shrink-0 text-text-3" />
	<CommandPrimitive.Input
		bind:ref
		bind:value
		data-slot="command-input"
		class={cn(
			'h-14 min-w-0 flex-1 bg-transparent text-17 text-text outline-none placeholder:text-text-3',
			className
		)}
		{...restProps}
	/>
	{@render end?.()}
</div>
