<!-- Root layout: the global stylesheet, the one query client, and the theme from the user's preferences query. -->
<script lang="ts">
	import './layout.css';
	import {
		MutationCache,
		QueryCache,
		QueryClient,
		QueryClientProvider,
		createQuery
	} from '@tanstack/svelte-query';
	import { applyTheme, loadPreferences, preferencesKey, themeFor } from '$lib/theme/preferences';

	let { data, children } = $props();

	// NOTE: no retries, so a failed load shows its message at once; every failure still reaches the logs.
	// networkMode 'always': an air-gapped LAN can look offline to the browser, which would pause every request.
	const queryClient = new QueryClient({
		queryCache: new QueryCache({
			onError: (error, query) => console.error('a query failed', query.queryKey, error)
		}),
		mutationCache: new MutationCache({
			onError: (error) => console.error('a save failed', error)
		}),
		defaultOptions: {
			queries: { retry: false, networkMode: 'always' },
			mutations: { networkMode: 'always' }
		}
	});

	// The provider below sets the context for the pages, not for this component, so the client is passed.
	const preferences = createQuery(
		() => ({
			queryKey: preferencesKey(data.user?.username ?? ''),
			queryFn: () => loadPreferences(globalThis.fetch),
			enabled: Boolean(data.user)
		}),
		() => queryClient
	);

	// ponytail: before the first answer the page is Light, so a dark user sees a short light flash on a cold load. Upgrade path: an inline paint hint in app.html.
	// Signed out is Light; a failed or pending read keeps the theme already on the page.
	$effect(() => {
		const theme = themeFor(Boolean(data.user), preferences.data);
		if (theme) applyTheme(theme);
	});
</script>

<QueryClientProvider client={queryClient}>
	{@render children()}
</QueryClientProvider>
