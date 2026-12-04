// The Settings panels (UX-DR28) in their list order; later stories fill the empty ones.
export type Panel = { slug: string; label: string };

export const PANELS: Panel[] = [
	{ slug: 'connections', label: 'Connections' },
	{ slug: 'sources', label: 'Sources' },
	{ slug: 'policy', label: 'Policy' },
	{ slug: 'access', label: 'Access' },
	{ slug: 'signals', label: 'Signals' },
	{ slug: 'personal', label: 'Personal' }
];

/** The panel of a `/settings/<panel>` path; null on `/settings` and for an unknown panel. */
export function panelOf(pathname: string): Panel | null {
	const [, root, slug] = pathname.split('/');
	if (root !== 'settings') return null;
	return PANELS.find((panel) => panel.slug === slug) ?? null;
}
