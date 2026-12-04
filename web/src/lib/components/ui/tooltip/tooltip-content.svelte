<!-- shadcn-svelte Tooltip content in Armoury tokens: ink-2 with on-ink text, no arrow, no shadow and no motion. -->
<!-- NOTE: no cn() here: its merge drops `text-13` as a clash with the `text-on-ink` colour. -->
<script lang="ts">
	import { Tooltip as TooltipPrimitive } from 'bits-ui';

	let {
		ref = $bindable(null),
		class: className,
		sideOffset = 6,
		side = 'right',
		children,
		...restProps
	}: TooltipPrimitive.ContentProps = $props();
</script>

<TooltipPrimitive.Portal>
	<TooltipPrimitive.Content
		bind:ref
		data-slot="tooltip-content"
		role="tooltip"
		{sideOffset}
		{side}
		class={[
			'z-50 w-fit max-w-xs rounded-sm border border-ink-line bg-ink-2 px-2.5 py-1 text-13 text-on-ink',
			className
		]}
		{...restProps}
	>
		{@render children?.()}
	</TooltipPrimitive.Content>
</TooltipPrimitive.Portal>
