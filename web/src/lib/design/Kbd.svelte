<!-- A key cap (DESIGN.md kbd): mono-small in text-2 on canvas, a 1px rule border, rounded-sm; `ink` for the sidebar. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';

	let {
		tone = 'canvas',
		class: className = '',
		children,
		...rest
	}: HTMLAttributes<HTMLElement> & {
		tone?: 'canvas' | 'ink';
		class?: string;
		children: Snippet;
	} = $props();
</script>

<kbd
	class={[
		'rounded-sm border px-1.5 font-mono text-12',
		tone === 'ink' ? 'border-ink-line bg-ink-2 text-on-ink' : 'border-rule bg-canvas text-text-2',
		className
	]}
	{...rest}
>
	{@render children()}
</kbd>
