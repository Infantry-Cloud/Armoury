// The state of the Findings list comes from the URL (Q5): its filters and the selected issue (the first row when none).
import { parseFilters } from '$lib/issues/filters';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ url }) => ({
	filters: parseFilters(url.searchParams),
	issue: url.searchParams.get('issue')
});
