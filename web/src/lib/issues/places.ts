// The places of a finding with the review status at each (Story 5.8): the call, its cache entry and the name of a place.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import { reviewScope } from '$lib/messages/review';
import { title } from '$lib/software/software';
import { settled, type FindingGroup } from './issues';

export type PlaceReview = components['schemas']['FindingPlaceReview'];

const PLACES = '/api/v1/findings/{id}/places';

export async function loadPlaces(
	fetch: typeof globalThis.fetch,
	id: string
): Promise<PlaceReview[]> {
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await api.GET(PLACES, { params: { path: { id } } });
	if (!data) throw apiError('GET', PLACES, error, response);
	return data.items;
}

/** One finding's entry; it holds the counts, so a row with another decision asks for its places again. */
export const placesKey = (issue: FindingGroup) =>
	['findings', 'places', issue.id, issue.places, issue.own_decisions, issue.mixed] as const;

/** The query of the places; the last answer about the same finding stays while the next one loads. */
export const placesQuery = (issue: FindingGroup, enabled: boolean) => ({
	queryKey: placesKey(issue),
	queryFn: ({ signal }: { signal: AbortSignal }) => loadPlaces(settled(signal), issue.id),
	enabled,
	staleTime: 10_000,
	placeholderData: (last: PlaceReview[] | undefined, query?: { queryKey: readonly unknown[] }) =>
		query?.queryKey[2] === issue.id ? last : undefined
});

/** The name of each of `places` by its ID; two with one name also have the start of their fingerprint. */
export function placeNames(places: PlaceReview[]): Map<string, string> {
	const seen = new Map<string, number>();
	for (const place of places) seen.set(title(place), (seen.get(title(place)) ?? 0) + 1);
	return new Map(
		places.map((place) => {
			const name = title(place);
			const start = place.digest.split(':').at(-1)?.slice(0, 12) ?? '';
			const twice = (seen.get(name) ?? 0) > 1;
			return [place.artifact_id, twice ? reviewScope.withFingerprint(name, start) : name];
		})
	);
}
