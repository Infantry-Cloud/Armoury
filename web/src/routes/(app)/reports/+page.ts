// Reports opens its first group while it is the only one (Story 5.5); Exports arrive in Story 6.5 and audit reports in Story 9.5.
import { redirect } from '@sveltejs/kit';
import { trailHref } from '$lib/trail/filters';
import type { PageLoad } from './$types';

export const load: PageLoad = () => redirect(307, trailHref({}));
