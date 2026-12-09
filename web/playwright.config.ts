// Playwright smoke tests against a running Okteto deployment, never a local web server.
import { defineConfig } from '@playwright/test';

// The base URL is `mise run dev` (localhost:8080) or the in-cluster URL in `ci:e2e`.
const baseURL = process.env.ARMOURY_E2E_BASE_URL ?? 'http://localhost:8080';
// NOTE: Chromium keeps the Secure session cookie over plain http only on localhost, so an in-cluster
// origin must count as secure; the headless shell ignores that flag, so use the full Chromium build.
const { hostname, origin } = new URL(baseURL);
const insecureOrigin = !['localhost', '127.0.0.1'].includes(hostname);
const browser = insecureOrigin
	? {
			channel: 'chromium',
			launchOptions: { args: [`--unsafely-treat-insecure-origin-as-secure=${origin}`] }
		}
	: {};
const junitOutput = process.env.PLAYWRIGHT_JUNIT_OUTPUT_FILE;
// Specs that create or delete Pods or change the network; only `ci:e2e` runs them, in its own namespace.
const destructive = [
	'**/durability.spec.ts',
	'**/airgap.spec.ts',
	'**/object-store.spec.ts',
	'**/agent.spec.ts'
];
// The timed install run; only `perf:minute-29` runs it, against the namespace it creates.
const minute29 = ['**/minute-29.spec.ts'];

export default defineConfig({
	testDir: 'e2e',
	testIgnore: [
		...(process.env.ARMOURY_E2E_DESTRUCTIVE === 'true' ? [] : destructive),
		...(process.env.ARMOURY_E2E_MINUTE29 === 'true' ? [] : minute29)
	],
	// One spec at a time: the durability spec restarts the Pods that the other specs use.
	workers: 1,
	fullyParallel: false,
	forbidOnly: Boolean(process.env.CI),
	reporter: junitOutput ? [['list'], ['junit', { outputFile: junitOutput }]] : [['list']],
	use: {
		baseURL,
		...browser
	}
});
