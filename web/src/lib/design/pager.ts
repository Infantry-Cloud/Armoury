// The pages of a cursor list: the cursors visited, the next and the previous page, and the page that stays while another loads.
/**
 * A paged query's `placeholderData`: the page shown stays while the next page of the same list
 * (`list`, its key without the cursor) loads, so the Pager is not remounted and keeps its trail.
 */
export const keepPage =
	(list: readonly unknown[]) =>
	<T>(previous: T | undefined, query?: { queryKey: readonly unknown[] }): T | undefined =>
		query && list.every((part, at) => query.queryKey[at] === part) ? previous : undefined;

/** The page shown and the cursors of the pages before it, oldest first; the first page has none. */
export type Trail = { cursor?: string; visited: (string | undefined)[] };
export const nextPage = ({ cursor, visited }: Trail, next: string): Trail => ({
	cursor: next,
	visited: [...visited, cursor]
});
export const previousPage = ({ visited }: Trail): Trail => ({
	cursor: visited.at(-1),
	visited: visited.slice(0, -1)
});
