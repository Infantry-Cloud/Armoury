// A Settings panel without content yet; an unknown panel is a 404.
import { error } from '@sveltejs/kit';
import { PANELS } from '../panels';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ params }) => {
	const panel = PANELS.find((candidate) => candidate.slug === params.panel);
	if (!panel) error(404, 'There is no such settings panel.');
	return { label: panel.label };
};
