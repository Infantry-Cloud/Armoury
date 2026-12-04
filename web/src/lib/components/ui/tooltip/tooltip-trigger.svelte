<!-- shadcn-svelte Tooltip trigger: the control that the tooltip names. -->
<script lang="ts">
	import { Tooltip as TooltipPrimitive } from 'bits-ui';

	let { ref = $bindable(null), ...restProps }: TooltipPrimitive.TriggerProps = $props();
</script>

<TooltipPrimitive.Trigger bind:ref data-slot="tooltip-trigger" {...restProps} />
