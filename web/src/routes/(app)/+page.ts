// Home's selected issue comes from `?issue=`; without one, or with an unknown one, Home selects the first row.
import type { PageLoad } from './$types';

export const load: PageLoad = ({ url }) => ({ issue: url.searchParams.get('issue') });
