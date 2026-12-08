// Software's selection comes from `?software=` (the first row when none or unknown) and its tab from `&tab=`.
import { tabOf } from '$lib/software/software';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ url }) => ({
	software: url.searchParams.get('software'),
	tab: tabOf(url.searchParams.get('tab'))
});
