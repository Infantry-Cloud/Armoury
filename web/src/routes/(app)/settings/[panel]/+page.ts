// A Settings panel without content yet; an unknown panel is a 404.
import { error } from '@sveltejs/kit';
import { settings } from '$lib/messages/catalogue';
import { PANELS } from '../panels';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ params }) => {
	const panel = PANELS.find((candidate) => candidate.slug === params.panel);
	if (!panel) error(404, settings.noSuchPanel);
	return { label: panel.label };
};
