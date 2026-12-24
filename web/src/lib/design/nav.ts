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

/** `key` is the letter after `g` that opens the surface (EXPERIENCE Interaction Primitives). */
export type NavItem = {
	label: string;
	href: string;
	icon: Component;
	key: string;
	/** Carries the Needs-attention badge: a count of decisions due, never of new findings. */
	badge?: true;
};

/** The surfaces above the divider. */
export const MAIN_NAV: NavItem[] = [
	{ label: shell.home, href: '/', icon: House, key: 'h' },
	{ label: shell.software, href: '/software', icon: Box, key: 's' },
	{ label: shell.issues, href: '/findings', icon: Eye, key: 'f', badge: true },
	{ label: shell.exposure, href: '/exposure', icon: Target, key: 'e' },
	{ label: shell.reports, href: '/reports', icon: FileText, key: 'r' }
];

/** The items below the divider. */
export const SECONDARY_NAV: NavItem[] = [
	{ label: shell.settings, href: '/settings', icon: SlidersHorizontal, key: 't' },
	{ label: shell.help, href: '/help', icon: CircleHelp, key: 'p' }
];

/** The id of a surface's "Go to" palette action: `go.home` for `/`, else `go.<path>`. */
export const goActionId = (href: string): string => `go.${href === '/' ? 'home' : href.slice(1)}`;

/** Home is active only on `/`; any other item on its path and below it, never on a mere prefix. */
export function isActive(href: string, pathname: string): boolean {
	if (href === '/') return pathname === '/';
	return pathname === href || pathname.startsWith(`${href}/`);
}
