// Story 1.4: the sign-in loader reports SSO only when the instance has OIDC, and stays usable without it; e2e covers the link.
import { beforeEach, expect, test, vi } from 'vitest';

const signInOptions = vi.hoisted(() => vi.fn());
vi.mock('$lib/auth/session', () => ({ signInOptions }));

const { load } = await import('./+page');

function visit(): unknown {
	return load({ fetch: globalThis.fetch } as unknown as Parameters<typeof load>[0]);
}

// A block body: a function returned from beforeEach runs as a cleanup hook.
beforeEach(() => {
	signInOptions.mockReset();
});

test('the loader reports SSO when the instance has OIDC', async () => {
	signInOptions.mockResolvedValue({ oidc: true });

	await expect(visit()).resolves.toEqual({ oidc: true });
	expect(signInOptions).toHaveBeenCalledWith(globalThis.fetch);
});

test('the bootstrap sign-in stays usable when the instance settings cannot be read', async () => {
	signInOptions.mockRejectedValue(new Error('GET /api/v1/instance answered 503'));

	await expect(visit()).resolves.toEqual({ oidc: false });
});
