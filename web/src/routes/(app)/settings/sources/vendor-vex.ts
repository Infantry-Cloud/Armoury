// Settings → Sources → Vendor statements (VEX) (Story 5.7): the import of a vendor's document, and the lists of the documents and of what each one states.
import createClient from 'openapi-fetch';
import type { QueryClient } from '@tanstack/svelte-query';
import type { components, paths } from '$lib/api/schema';
import { ApiError, NO_ANSWER, apiError } from '$lib/envelope';
import { vendorVex as words } from '$lib/messages/sources';

type Schemas = components['schemas'];
type Fetch = typeof globalThis.fetch;
export type VexDocument = Schemas['VexDocument'];
export type VexDocumentList = Schemas['VexDocumentList'];
export type VexDocumentImport = Schemas['VexDocumentImport'];
export type VexStatement = Schemas['VexStatement'];
export type VexStatementList = Schemas['VexStatementList'];

const DOCUMENTS = '/api/v1/vex-documents';
const STATEMENTS = '/api/v1/vex-documents/{id}/statements';
export const PAGE_SIZE = 25;
/** The largest document the control plane takes (10 MiB, `triage/vendor/api.rs`). */
export const VEX_CAP = 10 * 1024 ** 2;

/** One page of the documents; the cursor is last, so `slice(0, -1)` names the list itself. */
export const documentsKey = (cursor?: string) => ['vex-documents', 'list', cursor ?? null] as const;
/** One page of a document's statements, the cursor last. */
export const statementsKey = (id: string, cursor?: string) =>
	['vex-documents', 'statements', id, cursor ?? null] as const;

const client = (fetch: Fetch) => createClient<paths>({ fetch: (request) => fetch(request) });

export async function loadDocuments(fetch: Fetch, cursor?: string): Promise<VexDocumentList> {
	const { data, error, response } = await client(fetch).GET(DOCUMENTS, {
		params: { query: { limit: PAGE_SIZE, cursor } }
	});
	if (!data) throw apiError('GET', DOCUMENTS, error, response);
	return data;
}

export async function loadStatements(
	fetch: Fetch,
	id: string,
	cursor?: string
): Promise<VexStatementList> {
	const { data, error, response } = await client(fetch).GET(STATEMENTS, {
		params: { path: { id }, query: { limit: PAGE_SIZE, cursor } }
	});
	if (!data) throw apiError('GET', STATEMENTS, error, response);
	return data;
}

/** Uploads `file` as the request body itself, so that its bytes are stored as they are; a refusal throws the API reason. */
export async function importDocument(fetch: Fetch, file: File): Promise<VexDocumentImport> {
	const request = `POST ${DOCUMENTS}`;
	// DW-175: a browser loses the 413 of a large upload, so the size is checked first.
	if (file.size > VEX_CAP) throw new ApiError(413, words.notImported(words.tooLarge), request);
	let response: Response;
	let body: unknown;
	try {
		response = await fetch(DOCUMENTS, {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: file
		});
		// A proxy can answer with text; the envelope message is then missing.
		body = await response.json().catch(() => undefined);
	} catch {
		throw new ApiError(0, words.lostAnswer, request);
	}
	if (!response.ok) {
		const refused = apiError('POST', DOCUMENTS, body, response);
		// A proxy's or a failed server's answer does not say what became of the document.
		if (refused.message === NO_ANSWER && response.status >= 500)
			throw new ApiError(response.status, words.lostAnswer, request);
		throw new ApiError(response.status, words.notImported(refused.message), request);
	}
	if (!body) throw new ApiError(response.status, words.lostAnswer, request);
	return body as VexDocumentImport;
}

/** The import mutation: after any outcome the documents, the claims about each finding and the audit trail are read again. */
export const vexImportMutation = (queryClient: QueryClient, fetch: Fetch) => ({
	mutationFn: (file: File) => importDocument(fetch, file),
	onSettled: () =>
		Promise.all([
			queryClient.invalidateQueries({ queryKey: ['vex-documents'] }),
			queryClient.invalidateQueries({ queryKey: ['findings', 'detail'] }),
			queryClient.invalidateQueries({ queryKey: ['evidence', 'entries'] })
		])
});
