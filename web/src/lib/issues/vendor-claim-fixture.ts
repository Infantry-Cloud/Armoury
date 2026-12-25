// Test data (Story 5.7): one vendor's claim about a finding, as `GET /api/v1/findings/{id}` gives it.
import type { VendorClaim } from './issues';

export const CLAIM: VendorClaim = {
	vendor: 'ACME',
	status: 'not_affected',
	stated_status: 'not_affected',
	justification: 'vulnerable_code_not_in_execute_path',
	text: '<b>ADV-7</b>:\nlookup off',
	vulnerability_id: 'GHSA-d',
	stated_at: '2026-11-12T23:30:00Z',
	rule: 'image_digest',
	places: 3,
	document: {
		id: '019b4f3a-0000-7000-8000-000000000007',
		vendor: 'ACME',
		format: 'openvex',
		document_id: 'https://acme.example/vex/7',
		version: 2,
		issued_at: '2026-11-13T00:00:00Z',
		digest: `sha256:${'7'.repeat(64)}`,
		statements: 12,
		imported_at: '2026-12-25T10:00:00Z',
		imported_by: 'priya'
	}
};
