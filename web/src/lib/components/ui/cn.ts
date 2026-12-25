// Class-name merging and prop helper types that shadcn-svelte components import.
import { createCn } from 'cn/config';

/** The nine type sizes of theme.css. Without them `cn` takes `text-14` for a colour, and a later colour drops it. */
export const TYPE_SIZES = ['12', '13', '14', '15', '17', '20', '24', '30', '40'];
export const cn = createCn({
	extend: { classGroups: { 'font-size': [{ text: TYPE_SIZES }] } }
});

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChild<T> = T extends { child?: any } ? Omit<T, 'child'> : T;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChildren<T> = T extends { children?: any } ? Omit<T, 'children'> : T;
export type WithoutChildrenOrChild<T> = WithoutChildren<WithoutChild<T>>;
export type WithElementRef<T, U extends HTMLElement = HTMLElement> = T & { ref?: U | null };
