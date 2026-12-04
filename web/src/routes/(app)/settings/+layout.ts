// Settings: the current panel from the URL, so the panel list can mark it without reading $app state.
import { panelOf } from './panels';
import type { LayoutLoad } from './$types';

export const load: LayoutLoad = ({ url }) => ({ panel: panelOf(url.pathname)?.slug ?? null });
