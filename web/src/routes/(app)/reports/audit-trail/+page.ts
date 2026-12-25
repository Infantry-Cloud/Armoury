// The state of Reports → Audit trail comes from the URL: its filters and the open entry (none at first).
import { parseEntry, parseTrail } from '$lib/trail/filters';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ url }) => ({
	filters: parseTrail(url.searchParams),
	entry: parseEntry(url.searchParams)
});
