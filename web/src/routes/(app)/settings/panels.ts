// The Settings panels (UX-DR28) in their list order; later stories fill the empty ones.
import { settings } from '$lib/messages/catalogue';

export type Panel = { slug: string; label: string };

export const PANELS: Panel[] = [
	{ slug: 'connections', label: settings.connections },
	{ slug: 'sources', label: settings.sources },
	{ slug: 'policy', label: settings.policy },
	{ slug: 'access', label: settings.access },
	{ slug: 'signals', label: settings.signals },
	{ slug: 'personal', label: settings.personal }
];

/** The panel of a `/settings/<panel>` path; null on `/settings` and for an unknown panel. */
export function panelOf(pathname: string): Panel | null {
	const [, root, slug] = pathname.split('/');
	if (root !== 'settings') return null;
	return PANELS.find((panel) => panel.slug === slug) ?? null;
}
