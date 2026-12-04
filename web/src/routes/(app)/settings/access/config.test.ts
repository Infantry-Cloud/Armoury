// Story 1.6: Settings → Access words the session lifetimes and maps the role-claim values to roles.
import { expect, test } from 'vitest';
import { duration, roleRows, type AuthConfig } from './config';

test.each([
	[0, '0 seconds'],
	[1, '1 second'],
	[90, '1 minute 30 seconds'],
	[900, '15 minutes'],
	[5_400, '1 hour 30 minutes'],
	[43_200, '12 hours'],
	[604_800, '7 days'],
	[90_061, '1 day 1 hour 1 minute 1 second']
])('%i seconds read as %j', (seconds, words) => {
	expect(duration(seconds)).toBe(words);
});

const config: AuthConfig = {
	bootstrap_admin: { username: 'admin', password: 'redacted' },
	session: { idle_timeout_seconds: 3_600, max_lifetime_seconds: 43_200 },
	sign_in_limits: {
		username_failures: 5,
		username_window_seconds: 900,
		username_block_seconds: 900,
		address_attempts: 20,
		address_window_seconds: 900
	},
	oidc: null
};

test('without OIDC only the bootstrap admin holds a role', () => {
	expect(roleRows(config)).toEqual([
		{ role: 'Admin', who: ['admin (bootstrap admin)'] },
		{ role: 'Analyst', who: ['Nobody'] },
		{ role: 'Auditor', who: ['Nobody'] }
	]);
});

test('with OIDC each role lists its claim values', () => {
	const oidc = {
		issuer: 'https://idp.example',
		client_id: 'armoury',
		redirect_url: 'https://armoury.example/api/v1/auth/oidc/callback',
		scopes: ['openid'],
		username_claim: 'preferred_username',
		role_claim: 'groups',
		roles: { admin: ['secops-admins'], analyst: ['secops', 'appsec'], auditor: [] }
	};
	expect(roleRows({ ...config, oidc })).toEqual([
		{
			role: 'Admin',
			who: ['admin (bootstrap admin)', 'OIDC users whose groups claim has secops-admins']
		},
		{ role: 'Analyst', who: ['OIDC users whose groups claim has secops, appsec'] },
		{ role: 'Auditor', who: ['Nobody'] }
	]);
});
