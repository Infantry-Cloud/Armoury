// Settings → Sources: the feed status call (Story 4.7) and the offline feed bundle import call (Story 4.6).
import createClient from 'openapi-fetch';
import type { QueryClient } from '@tanstack/svelte-query';
import type { components, paths } from '$lib/api/schema';
import { ApiError, NO_ANSWER, apiError } from '$lib/envelope';
import { sources as words } from '$lib/messages/sources';
import { postureKey } from '$lib/posture/posture';

export type FeedBundleImport = components['schemas']['FeedBundleImport'];
export type FeedList = components['schemas']['FeedList'];
export type FeedStatus = components['schemas']['FeedStatus'];

const IMPORTS = '/api/v1/feed-bundles';
const FEEDS = '/api/v1/feeds';
/** The largest bundle the control plane takes (8 GiB, `feeds::bundle::import::CAP`). */
export const BUNDLE_CAP = 8 * 1024 ** 3;

export const feedsKey = ['feeds'] as const;
/** A proxy's answer when the control plane did not answer in time or at all. */
const GATEWAY = [502, 503, 504];

export async function loadFeeds(fetch: typeof globalThis.fetch): Promise<FeedList> {
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await api.GET(FEEDS);
	if (!data) throw apiError('GET', FEEDS, error, response);
	return data;
}

/** Uploads `file` as the request body itself, never read into memory; a refusal throws the API reason. */
export async function importBundle(
	file: File,
	fetch: typeof globalThis.fetch
): Promise<FeedBundleImport> {
	const request = `POST ${IMPORTS}`;
	// DW-175: a browser loses the 413 of a large upload, so the size is checked first.
	if (file.size > BUNDLE_CAP) throw new ApiError(413, words.tooLarge, request);
	let response: Response;
	try {
		response = await fetch(IMPORTS, {
			method: 'POST',
			headers: { 'content-type': 'application/octet-stream' },
			body: file
		});
	} catch {
		// A reset connection: another import's 409, or the answer lost; a started import still finishes.
		throw new ApiError(0, words.lostAnswer, request);
	}
	let body: unknown;
	try {
		body = await response.json();
	} catch {
		// A proxy can answer with text; the envelope message is then missing.
		body = undefined;
	}
	if (!response.ok) {
		const refused = apiError('POST', IMPORTS, body, response);
		// Only a gateway answer can hide a started import; a bare 401, 413 or 500 keeps its own words.
		throw refused.message === NO_ANSWER && GATEWAY.includes(response.status)
			? new ApiError(response.status, words.lostAnswer, request)
			: refused;
	}
	return body as FeedBundleImport;
}

/** The import mutation: after any outcome, the posture and the feed status name the new feeds, or each failure. */
export const importMutation = (client: QueryClient, fetch: typeof globalThis.fetch) => ({
	mutationFn: (file: File) => importBundle(file, fetch),
	onSettled: () =>
		Promise.all([
			client.invalidateQueries({ queryKey: postureKey }),
			client.invalidateQueries({ queryKey: feedsKey })
		])
});
