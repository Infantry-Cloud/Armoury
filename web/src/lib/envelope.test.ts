// Story 1.6 (UX-DR32): a failure shows the envelope message, or "did not answer" for a non-JSON body or a network failure.
import { expect, test } from 'vitest';
import { ApiError, NO_ANSWER, apiError, errorMessage } from './envelope';

const response = (status: number) => new Response(null, { status });

test('the envelope message survives, with the call kept for the logs', () => {
	const error = apiError(
		'GET',
		'/api/v1/auth/config',
		{ error: { code: 'not_ready', message: 'Armoury cannot reach its database.' } },
		response(503)
	);
	expect(error).toBeInstanceOf(ApiError);
	expect(error).toMatchObject({ status: 503, request: 'GET /api/v1/auth/config' });
	expect(errorMessage(error)).toBe('Armoury cannot reach its database.');
});

test.each([['bad gateway'], [undefined], [{}], [{ error: { message: ' ' } }], [{ error: 'x' }]])(
	'a body without an envelope message (%j) is a server that did not answer, status kept',
	(body) => {
		const error = apiError('PUT', '/p', body, response(502));
		expect(error.message).toBe(NO_ANSWER);
		expect(error.status).toBe(502);
	}
);

test('anything but an API error is a server that did not answer', () => {
	expect(errorMessage(new TypeError('Failed to fetch'))).toBe(NO_ANSWER);
	expect(errorMessage(new SyntaxError('Unexpected token <'))).toBe(NO_ANSWER);
	expect(errorMessage('boom')).toBe(NO_ANSWER);
});
