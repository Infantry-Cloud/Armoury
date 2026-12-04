// Settings → Access: the read-only auth configuration (Helm values) and its wording.
import createClient from 'openapi-fetch';
import type { components, paths } from '$lib/api/schema';
import { apiError } from '$lib/envelope';
import {
	ROLE_LABELS,
	access,
	bootstrapAdminHolder,
	durationPart,
	durationWords,
	oidcRoleHolders,
	type DurationUnit
} from '$lib/messages/catalogue';

export type AuthConfig = components['schemas']['AuthConfig'];
type Role = components['schemas']['Role'];

const PATH = '/api/v1/auth/config';

/** The resolved auth configuration; secrets come back as `redacted`. */
export async function loadAuthConfig(fetch: typeof globalThis.fetch): Promise<AuthConfig> {
	const client = createClient<paths>({ fetch: (request) => fetch(request) });
	const { data, error, response } = await client.GET(PATH);
	if (!data) throw apiError('GET', PATH, error, response);
	return data;
}

const UNITS: [unit: DurationUnit, seconds: number][] = [
	['day', 86_400],
	['hour', 3_600],
	['minute', 60],
	['second', 1]
];

/** A duration in words, every non-zero part kept so the resolved value reads exactly: 5400 is "1 hour 30 minutes". */
export function duration(seconds: number): string {
	const parts: string[] = [];
	let rest = Math.max(0, Math.round(seconds));
	for (const [unit, size] of UNITS) {
		const count = Math.floor(rest / size);
		rest -= count * size;
		if (count > 0) parts.push(durationPart(count, unit));
	}
	return durationWords(parts);
}

export type RoleRow = { role: string; who: string[] };

const ROLES: Role[] = ['admin', 'analyst', 'auditor'];

/** Who holds each role: the bootstrap admin is Admin; OIDC users by their role-claim values. */
export function roleRows(config: AuthConfig): RoleRow[] {
	return ROLES.map((role) => {
		const who: string[] = [];
		if (role === 'admin') who.push(bootstrapAdminHolder(config.bootstrap_admin.username));
		const values = config.oidc?.roles[role] ?? [];
		if (config.oidc && values.length > 0) {
			who.push(oidcRoleHolders(config.oidc.role_claim, values));
		}
		return { role: ROLE_LABELS[role], who: who.length > 0 ? who : [access.nobody] };
	});
}
