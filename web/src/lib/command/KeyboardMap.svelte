<!-- The keyboard map (UX-DR7): Go to · Lists · Actions, each action at the left and its key caps at the right; the palette and Settings → Personal show it. -->
<script lang="ts">
	import Kbd from '$lib/design/Kbd.svelte';
	import { KEYMAP, SECTIONS } from './keymap';
	import { permits, type Role } from './registry';

	let { heading = 'h3', role }: { heading?: 'h3' | 'h4'; role?: Role } = $props();

	const shown = $derived(KEYMAP.filter((binding) => permits(role, binding.role)));
</script>

<div class="flex flex-col gap-5">
	{#each SECTIONS as { section, label } (section)}
		<div>
			<svelte:element this={heading} class="pb-1.5 text-13 font-semibold text-text-2">
				{label}
			</svelte:element>
			<dl class="flex flex-col">
				{#each shown.filter((binding) => binding.section === section) as binding (binding.label)}
					<div class="flex items-center justify-between gap-4 border-b border-rule py-2">
						<dt class="text-15 font-semibold text-text">{binding.label}</dt>
						<dd class="flex shrink-0 gap-1">
							{#each binding.keys as cap, index (index)}
								<Kbd class="min-w-6 text-center">{cap}</Kbd>
							{/each}
						</dd>
					</div>
				{/each}
			</dl>
		</div>
	{/each}
</div>
