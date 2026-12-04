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

/** The panel `by` places from `current` in list order: with none open, the first going forward; null past either end. */
export function stepPanel(current: string | null, by: 1 | -1): Panel | null {
	const index = PANELS.findIndex((panel) => panel.slug === current);
	if (index < 0) return by > 0 ? PANELS[0] : null;
	return PANELS[index + by] ?? null;
}
