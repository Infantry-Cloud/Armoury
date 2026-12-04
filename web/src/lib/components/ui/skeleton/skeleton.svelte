<!-- shadcn-svelte Skeleton in Armoury tokens: a chip block that pulses only when motion is allowed. -->
<script lang="ts">
	import { cn, type WithElementRef, type WithoutChildren } from '$lib/components/ui/cn.js';
	import type { HTMLAttributes } from 'svelte/elements';

	let {
		ref = $bindable(null),
		class: className,
		...restProps
	}: WithoutChildren<WithElementRef<HTMLAttributes<HTMLDivElement>>> = $props();
</script>

<div
	bind:this={ref}
	data-slot="skeleton"
	aria-hidden="true"
	class={cn('rounded-sm bg-chip motion-safe:animate-pulse', className)}
	{...restProps}
></div>
