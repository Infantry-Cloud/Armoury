// The API error envelope as a thrown error: the server's plain-words message survives to the inline error.
import { failures } from '$lib/messages/catalogue';

export const NO_ANSWER = failures.noAnswer;

/** A failed API call; `message` is the envelope message, `request` names the call for the logs. */
export class ApiError extends Error {
	constructor(
		readonly status: number,
		message: string,
		readonly request: string
	) {
		super(message);
		this.name = 'ApiError';
	}
}

/** The envelope `message` of an openapi-fetch `error`; a proxy can answer with text, which has none. */
function envelopeMessage(error: unknown): string | undefined {
	if (typeof error !== 'object' || error === null) return undefined;
	const message = (error as { error?: { message?: unknown } }).error?.message;
	return typeof message === 'string' && message.trim() !== '' ? message : undefined;
}

/** The error for a failed call: the envelope message, else no answer (a proxy page, a bare error); the status stays for the logs. */
export function apiError(
	method: string,
	path: string,
	error: unknown,
	response: Response
): ApiError {
	const message = envelopeMessage(error) ?? NO_ANSWER;
	return new ApiError(response.status, message, `${method} ${path}`);
}

/** The words to show for any failure: an API error's message, else no answer (network, parse). */
export function errorMessage(error: unknown): string {
	return error instanceof ApiError ? error.message : NO_ANSWER;
}
