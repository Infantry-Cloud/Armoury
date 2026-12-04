<!-- shadcn-svelte DropdownMenu label: a non-interactive heading row inside the menu. -->
<script lang="ts">
	import { cn, type WithElementRef } from '$lib/components/ui/cn.js';
	import type { HTMLAttributes } from 'svelte/elements';

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithElementRef<HTMLAttributes<HTMLDivElement>> = $props();
</script>

<div
	bind:this={ref}
	data-slot="dropdown-menu-label"
	class={cn('px-2 py-1.5 text-13 text-text-2', className)}
	{...restProps}
>
	{@render children?.()}
</div>
