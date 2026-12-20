// Settings → Policy: the signature policy call and its save (Story 4.10, D1); a save sends the version it replaces.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { ApiError, NO_ANSWER, apiError } from '$lib/envelope';

export type SignaturePolicy = components['schemas']['SignaturePolicy'];
export type Signer = components['schemas']['Signer'];
export type PolicyInput = components['schemas']['SignaturePolicyInput'];

const POLICY = '/api/v1/signature-policy';

export const policyKey = ['signature-policy'] as const;

export async function loadPolicy(fetch: typeof globalThis.fetch): Promise<SignaturePolicy> {
	const api = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await api.GET(POLICY);
	if (!data) throw apiError('GET', POLICY, error, response);
	return data;
}

/** Replaces the signer list; a refusal (a bad signer, another admin's change, Helm) throws the API reason. */
export async function savePolicy(
	body: PolicyInput,
	fetch: typeof globalThis.fetch
): Promise<SignaturePolicy> {
	let response: Response;
	try {
		response = await fetch(POLICY, {
			method: 'PUT',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify(body)
		});
	} catch {
		throw new ApiError(0, NO_ANSWER, `PUT ${POLICY}`);
	}
	let answer: unknown;
	try {
		answer = await response.json();
	} catch {
		answer = undefined;
	}
	if (!response.ok) throw apiError('PUT', POLICY, answer, response);
	return answer as SignaturePolicy;
}

/** The signers to send: the stored ones as the API takes them, without the fingerprint it adds. */
export const asInput = (signers: Signer[]): Signer[] =>
	signers.map(({ kind, public_key, issuer, subject }) =>
		kind === 'key' ? { kind, public_key } : { kind, issuer, subject }
	);

/** An add: every stored signer, then the new one. */
export const withSigner = (signers: Signer[], signer: Signer): Signer[] => [
	...asInput(signers),
	signer
];

/** A remove: every stored signer but the one at `index`. */
export const withoutSigner = (signers: Signer[], index: number): Signer[] =>
	asInput(signers.filter((_, at) => at !== index));
