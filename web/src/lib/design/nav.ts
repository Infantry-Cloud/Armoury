// The sidebar navigation: the surfaces in their DESIGN.md order and which item the route makes active.
import type { Component } from 'svelte';
import Box from '@lucide/svelte/icons/box';
import CircleHelp from '@lucide/svelte/icons/circle-question-mark';
import Eye from '@lucide/svelte/icons/eye';
import FileText from '@lucide/svelte/icons/file-text';
import House from '@lucide/svelte/icons/house';
import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
import Target from '@lucide/svelte/icons/target';
import { shell } from '$lib/messages/catalogue';

export type NavItem = { label: string; href: string; icon: Component };

/** The surfaces above the divider. */
export const MAIN_NAV: NavItem[] = [
	{ label: shell.home, href: '/', icon: House },
	{ label: shell.software, href: '/software', icon: Box },
	{ label: shell.issues, href: '/issues', icon: Eye },
	{ label: shell.exposure, href: '/exposure', icon: Target },
	{ label: shell.reports, href: '/reports', icon: FileText }
];

/** The items below the divider. */
export const SECONDARY_NAV: NavItem[] = [
	{ label: shell.settings, href: '/settings', icon: SlidersHorizontal },
	{ label: shell.help, href: '/help', icon: CircleHelp }
];

/** Home is active only on `/`; any other item on its path and below it, never on a mere prefix. */
export function isActive(href: string, pathname: string): boolean {
	if (href === '/') return pathname === '/';
	return pathname === href || pathname.startsWith(`${href}/`);
}
