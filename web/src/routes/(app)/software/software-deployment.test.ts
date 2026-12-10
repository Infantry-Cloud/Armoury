// Story 3.5 (AC 3; FR18, UX-DR25, UX-DR34): once a cluster agent has reported, the Software list splits into Deployed and Not deployed, with the summary, line 2 and the hint.
import { describe, expect, test } from 'vitest';
import { text } from '$lib/design/rendered';
import { software } from '$lib/messages/software';
import type { ArtifactList } from '$lib/software/software';
import { auditor, section, summary } from '../home-fixtures';
import { LIST, softwareView } from './software-fixtures';

const rows = (html: string) =>
	html
		.split('data-software-row')
		.slice(1)
		.map((row) => text(`<a ${row.split('</a>')[0]}`));

describe('once a cluster agent has reported (Story 3.5)', () => {
	const DAY = 86_400_000;
	const deployed = (copies: number, clusters = 1) => ({
		copies,
		clusters,
		cluster: 'prod-eu-west'
	});
	const [payments, billing, legacy, leftPad] = LIST.items;
	const REPORTED: ArtifactList = {
		items: [
			{ ...payments, deployment: deployed(4) },
			{
				...legacy,
				deployment: {
					copies: 0,
					clusters: 0,
					last_deployed_at: new Date(Date.now() - 12 * DAY).toISOString()
				}
			},
			{ ...billing, deployment: { copies: 0, clusters: 0 } },
			{
				...billing,
				id: 'never',
				name: 'cron',
				step: undefined,
				deployment: { copies: 0, clusters: 0 }
			},
			leftPad
		],
		page: { total: 3_847 },
		deployment: { deployed: 1_126, not_deployed: 2_721 }
	};
	const groups = (html: string) =>
		[...html.matchAll(/<h3\b[^>]*data-group="([^"]*)"[^>]*>([\s\S]*?)<\/h3>/g)].map((match) => ({
			group: match[1],
			open: match[0].slice(0, match[0].indexOf('>') + 1),
			html: match[2]
		}));

	test('the list splits into Deployed and Not deployed with the summary', () => {
		const body = softwareView(auditor, { list: REPORTED });
		expect(summary(body)).toEqual([
			'3,847 pieces of software. 1,126 deployed, 2,721 not deployed.'
		]);
		expect(rows(body)).toEqual([
			'payments-api 3.4.1 prod-eu-west · 4 copies 2 issues',
			'legacy-ftp 1.0.0 Last deployed 12 days ago No issues',
			'billing 2.0.0 Reading packages · step 1 of 2 Not checked yet',
			'cron 2.0.0 Never deployed Not checked yet',
			'left-pad 1.0.0 registry.npmjs.org No packages found'
		]);
		const headings = groups(body);
		expect(headings.map((heading) => text(heading.html))).toEqual([
			'Deployed 1,126',
			'Not deployed 2,721'
		]);
		// Each heading sits above the first row of its group; a dashed rule, not colour, sets the band apart.
		const list = section(body, 'data-software-list');
		expect(list.indexOf('data-group="deployed"')).toBeLessThan(list.indexOf('payments-api'));
		const notDeployed = list.indexOf('data-group="not-deployed"');
		expect(notDeployed).toBeGreaterThan(list.indexOf('payments-api'));
		expect(notDeployed).toBeLessThan(list.indexOf('legacy-ftp'));
		expect(headings[1].open).toMatch(/\bborder-dashed\b/);
		expect(text(list)).not.toMatch(/undeployed|running \/ shipped/i);
	});

	test('the Not deployed hint shows on focus', () => {
		const [deployedHeading, notDeployedHeading] = groups(softwareView(auditor, { list: REPORTED }));
		// The tooltip trigger is a button, so Tab reaches it and focus opens the hint as hover does.
		const trigger = notDeployedHeading.html.match(/<button\b[^>]*>/)?.[0] ?? '';
		for (const attribute of ['type="button"', 'tabindex="0"', 'data-slot="tooltip-trigger"']) {
			expect(trigger).toContain(attribute);
		}
		expect(text(notDeployedHeading.html)).toBe('Not deployed 2,721');
		expect(deployedHeading.html).not.toContain('tooltip-trigger');
		expect(software.notSeenRunning).toBe('Not seen running in any connected cluster.');
	});

	test('with no software yet, the summary says so and the list has no heading', () => {
		const empty: ArtifactList = {
			items: [],
			page: { total: 0 },
			deployment: { deployed: 0, not_deployed: 0 }
		};
		const body = softwareView(auditor, { list: empty });
		expect(summary(body)).toEqual(['No software found yet.']);
		expect(groups(body)).toEqual([]);
	});

	test('a page of not deployed software only has one heading and no rule above it', () => {
		const page = { ...REPORTED, items: REPORTED.items.slice(1) };
		const headings = groups(softwareView(auditor, { list: page }));
		expect(headings.map((heading) => heading.group)).toEqual(['not-deployed']);
		expect(headings[0].open).not.toMatch(/\bborder-dashed\b/);
	});
});
