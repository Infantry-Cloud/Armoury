// The stubbed vendor documents of the evidence spec (Story 5.7): the first import is refused, the second one is stored with two statements.
import type { Page } from '@playwright/test';
import { ENTRIES } from './review-server';

const VENDOR_DOCUMENT = {
	id: ENTRIES[0].id,
	vendor: 'Acme Security',
	format: 'openvex',
	document_id: 'https://acme.example/vex/7',
	version: 2,
	issued_at: '2026-11-12T09:00:00Z',
	digest: `sha256:${'7'.repeat(64)}`,
	statements: 2,
	imported_at: '2026-12-25T10:00:00Z',
	imported_by: 'priya'
};

/** Answers the vendor document calls of `page`; gives the body of each import as it is sent. */
export async function vendorDocuments(page: Page): Promise<string[]> {
	const stored: object[] = [];
	const sent: string[] = [];
	await page.route(/\/api\/v1\/vex-documents(\?.*)?$/, async (route) => {
		if (route.request().method() === 'GET')
			return route.fulfill({ json: { items: stored, page: { total: stored.length } } });
		sent.push(route.request().postData() ?? '');
		if (sent.length === 1)
			return route.fulfill({
				status: 422,
				json: { error: { code: 'invalid_vex', message: 'The document has no statement.' } }
			});
		stored.push(VENDOR_DOCUMENT);
		return route.fulfill({ status: 201, json: { document: VENDOR_DOCUMENT, matched: 1 } });
	});
	const said = { aliases: [], stated_at: VENDOR_DOCUMENT.issued_at, product_count: 1 };
	const items = [
		{
			...said,
			vulnerability_id: 'CVE-2026-1',
			status: 'not_affected',
			stated_status: 'not_affected',
			products: [{ name: 'pkg:oci/app@sha256:9f', component: 'pkg:npm/lib@1.0.0' }],
			matches: [{ rule: 'image_digest', software: 3 }]
		},
		{
			...said,
			vulnerability_id: 'CVE-2026-2',
			status: 'fixed',
			stated_status: 'fixed',
			products: [{ name: 'pkg:npm/gone@1.0.0' }],
			matches: []
		}
	];
	await page.route('**/api/v1/vex-documents/*/statements?*', (route) =>
		route.fulfill({ json: { items, page: { total: 2 } } })
	);
	return sent;
}
