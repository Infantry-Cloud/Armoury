// The old address of Findings: a saved link keeps its filters and its selected row (sprint-change-proposal-2026-12-24-findings-label.md).
import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ url }) => redirect(308, `${resolve('/findings')}${url.search}`);
