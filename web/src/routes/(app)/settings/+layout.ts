// Settings: the current panel from the URL, so the panel list can mark it without reading $app state; any path below /settings has an item open.
import { panelOf } from './panels';
import type { LayoutLoad } from './$types';

export const load: LayoutLoad = ({ url }) => ({
	panel: panelOf(url.pathname)?.slug ?? null,
	open: url.pathname.replace(/\/$/, '') !== '/settings'
});
