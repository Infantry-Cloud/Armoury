// Acceptance test STORY-1.1 VAL-4 (AC-1, AC-5): the web app is a static SPA.
import { expect, test } from 'vitest';

test('VAL-4 root layout disables SSR and uses the static adapter', async () => {
	const rootLayout = await import('./+layout');
	const { default: svelteConfig } = await import('../../svelte.config.js');

	expect(rootLayout.ssr).toBe(false);
	expect(svelteConfig.kit?.adapter?.name).toBe('@sveltejs/adapter-static');
});
