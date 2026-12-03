// Playwright smoke tests against a running Okteto deployment, never a local web server.
import { defineConfig } from '@playwright/test';

// The base URL is `mise run dev` (localhost:8080) or the in-cluster URL in `ci:e2e`.
const junitOutput = process.env.PLAYWRIGHT_JUNIT_OUTPUT_FILE;
// Specs that delete Pods or change the network; only `ci:e2e` runs them, in its own namespace.
const destructive = ['**/durability.spec.ts', '**/airgap.spec.ts'];

export default defineConfig({
	testDir: 'e2e',
	testIgnore: process.env.ARMOURY_E2E_DESTRUCTIVE === 'true' ? [] : destructive,
	// One spec at a time: the durability spec restarts the Pods that the other specs use.
	workers: 1,
	fullyParallel: false,
	forbidOnly: Boolean(process.env.CI),
	reporter: junitOutput ? [['list'], ['junit', { outputFile: junitOutput }]] : [['list']],
	use: {
		baseURL: process.env.ARMOURY_E2E_BASE_URL ?? 'http://localhost:8080'
	}
});
