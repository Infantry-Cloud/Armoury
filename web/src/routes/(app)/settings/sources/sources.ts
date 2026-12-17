// Settings → Sources: the offline feed bundle import call (Story 4.6).
import type { QueryClient } from '@tanstack/svelte-query';
import type { components } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import { postureKey } from '$lib/posture/posture';

export type FeedBundleImport = components['schemas']['FeedBundleImport'];

const IMPORTS = '/api/v1/feed-bundles';

/** Uploads `file` as the request body itself, never read into memory; a refusal throws the API reason. */
export async function importBundle(
	file: File,
	fetch: typeof globalThis.fetch
): Promise<FeedBundleImport> {
	const response = await fetch(IMPORTS, {
		method: 'POST',
		headers: { 'content-type': 'application/octet-stream' },
		body: file
	});
	let body: unknown;
	try {
		body = await response.json();
	} catch {
		// A proxy can answer with text; the envelope message is then missing.
		body = undefined;
	}
	if (!response.ok) throw apiError('POST', IMPORTS, body, response);
	return body as FeedBundleImport;
}

/** The import mutation: after any outcome, the posture names the new feeds and the bundle age, or each feed stale with the reason. */
export const importMutation = (client: QueryClient, fetch: typeof globalThis.fetch) => ({
	mutationFn: (file: File) => importBundle(file, fetch),
	onSettled: () => client.invalidateQueries({ queryKey: postureKey })
});
