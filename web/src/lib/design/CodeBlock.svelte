<!-- Code block (DESIGN.md code-block): text to copy as it is; long lines scroll sideways and a long text scrolls in its frame, never cut off. -->
<script lang="ts">
	import CopyButton from './CopyButton.svelte';

	let { value, label, copyLabel }: { value: string; label: string; copyLabel: string } = $props();
</script>

<!-- Copy stays outside the scroll container, so it never scrolls away. -->
<div class="flex items-start gap-3">
	<!-- Focusable, so the keyboard can scroll a long command. -->
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div
		role="region"
		aria-label={label}
		tabindex="0"
		class="max-h-96 min-w-0 flex-1 overflow-auto rounded-sm border border-rule bg-paper px-3.5 py-1.5"
		data-code-block
	>
		<pre class="font-mono text-12 text-text-2"><code>{value}</code></pre>
	</div>
	<CopyButton {value} label={copyLabel} />
</div>
