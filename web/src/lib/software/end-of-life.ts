// End-of-life words of Software detail (Story 4.9): the Packages cell lines and each package's row.
import type { components } from '$lib/api/schema';
import { dayWords } from '$lib/messages/issues';
import { endOfLife as words } from '$lib/messages/software';
import type { ArtifactDetail } from './software';

export type PackageEndOfLife = components['schemas']['PackageEndOfLife'];

/** "31 Oct 2024" of a `YYYY-MM-DD` date. */
const day = (date: string): string => `${dayWords(date)} ${date.slice(0, 4)}`;

/** The cell's one end-of-life line, then the count with no data when any; "not loaded" without a snapshot. */
export function endOfLifeLines(packages: ArtifactDetail['packages']): string[] {
	const { past_end_of_life: past, no_end_of_life_data: unknown } = packages;
	if (past === undefined || unknown === undefined) return [words.notLoaded];
	if (past === 0 && unknown === 0) return [words.none];
	const first = past > 0 ? words.past(past) : words.noneWithData;
	return unknown > 0 ? [first, words.noData(unknown)] : [first];
}

/** The stale caveat of the end-of-life source, once it has loaded. */
export const endOfLifeCaveat = (detail: ArtifactDetail): string | undefined =>
	detail.provenance.freshness.find((feed) => feed.feed === 'end_of_life')?.caveat;

/** One package's end of life in words. */
export function endOfLifeRow(eol: PackageEndOfLife): string {
	switch (eol.status) {
		case 'past':
			return eol.date ? words.pastSince(day(eol.date)) : words.pastUndated;
		case 'supported':
			return eol.date ? words.until(day(eol.date)) : words.noDate;
		default:
			return words.noDataRow;
	}
}

/** The source named small after a row, after the matched release: only when a snapshot was read. */
export const endOfLifeSource = (eol: PackageEndOfLife): string | undefined =>
	eol.version ? [eol.release, words.source].filter(Boolean).join(' · ') : undefined;
