// The polite announcer: the (app) layout provides it through context; each Surface says its title and summary.
import { getContext, setContext } from 'svelte';

export type Announcer = { announce: (message: string) => void };

const KEY = Symbol('announcer');

/** Provides the announcer to every component below the caller. */
export const setAnnouncer = (announcer: Announcer): Announcer => setContext(KEY, announcer);

/** The announcer, or undefined where no layout provides one (server-rendered tests). */
export const getAnnouncer = (): Announcer | undefined => getContext<Announcer | undefined>(KEY);
