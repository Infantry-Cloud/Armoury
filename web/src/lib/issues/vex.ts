// The review decisions as a VEX file (Story 5.6, FR15): the formats, the call that gives the file, its name, and why a download failed in words.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { ApiError, apiError } from '$lib/envelope';
import { vexExport } from '$lib/messages/review';
import { failureReason } from './review';

type Schemas = components['schemas'];
type Fetch = typeof globalThis.fetch;
export type VexFormat = Schemas['VexFormat'];
/** The one piece of software that a file is about; the whole fleet without one. */
export type VexSoftware = { id: string; title: string };

/** The formats in the order of the control; the first is the default. */
export const FORMATS: readonly VexFormat[] = ['openvex', 'cyclonedx'];

/** The findings of one piece of software that have a decision. */
export const reviewedCount = (statuses: Schemas['TriageStatusCounts']): number =>
	statuses.not_affected + statuses.mitigated + statuses.accepted + statuses.fix_planned;

const EXTENSIONS: Record<VexFormat, string> = { openvex: 'openvex.json', cyclonedx: 'cdx.json' };

/** "review-decisions.openvex.json", "payments-api-3.4.1-review-decisions.cdx.json". */
export function vexFilename(format: VexFormat, software?: VexSoftware): string {
	const safe = software?.title.replace(/[^\w.-]+/g, '-').replace(/^[-.]+/, '');
	return `${safe ? `${safe}-` : ''}review-decisions.${EXTENSIONS[format]}`;
}

const VEX = '/api/v1/vex';
/** The block waits for one download at a time, so it must end; a large fleet has a large file. */
const DOWNLOAD_MS = 120_000;

/** The file as the server wrote it; throws an error whose message is the line to show. */
export async function loadVex(
	fetch: Fetch,
	format: VexFormat,
	software?: VexSoftware
): Promise<Blob> {
	try {
		const api = createClient<paths>({ fetch: (request) => fetch(request) });
		const { data, error, response } = await api.GET(VEX, {
			params: { query: { format, ...(software ? { artifact_id: software.id } : {}) } },
			parseAs: 'blob',
			signal: AbortSignal.timeout(DOWNLOAD_MS)
		});
		if (!data) throw apiError('GET', VEX, error, response);
		return data;
	} catch (error) {
		const gone = error instanceof ApiError && error.status === 404;
		const reason = gone ? vexExport.softwareGone : await failureReason(fetch, error);
		throw new Error(vexExport.failed(reason), { cause: error });
	}
}

/** Gives `file` to the browser to save as `name`. */
export function saveFile(file: Blob, name: string): void {
	const link = document.createElement('a');
	link.href = URL.createObjectURL(file);
	link.download = name;
	link.click();
	// The browser reads the address after this task, so it goes later.
	setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}
