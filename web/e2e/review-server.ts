// The stubbed server of the review, focus and audit trail specs (Stories 5.4, 5.10 and 5.5): 27 issues in 14 places, their decisions for all places or one (Story 5.8) with the 409 of `supersedes`, what vendors say about them (Story 5.7), and each POST that was sent.
import type { Page, Route } from '@playwright/test';
import type { VendorClaim } from '../src/lib/issues/issues';
import type { AuditEntry, Verification } from '../src/lib/trail/trail';

const DETAIL = /\/api\/v1\/findings\/i\d+$/;
const PLACES = /\/api\/v1\/findings\/i\d+\/places$/;
const DECISIONS = /\/api\/v1\/findings\/i\d+\/decisions$/;

type Decision = { id: string; status: string; justification?: string; author: string };
type Sent = {
	status: string;
	justification?: string;
	scope: string;
	artifact_id?: string;
	supersedes: string | null;
};

/** 27 issues, the first 3 critical and in need of attention; `decisions` holds what was decided, `sent` each POST. */
const IDS = Array.from({ length: 27 }, (_, at) => `i${at + 1}`);
/** The software that has every issue. */
export const SOFTWARE = Array.from({ length: 14 }, (_, at) => ({
	artifact_id: `s${at + 1}`,
	name: at === 0 ? 'payments-api' : `app-${at + 1}`,
	version: at === 0 ? '3.4.1' : '1.0',
	digest: `sha256:${String(at + 1).padStart(64, '0')}`
}));
type Server = {
	decisions: Map<string, Decision>;
	/** The own decisions of software, by issue and software: `i1 s2`. */
	own: Map<string, Decision>;
	/** What vendors say about each finding (Story 5.7). */
	claims: Map<string, VendorClaim[]>;
	sent: [id: string, body: Sent][];
	/** Answers a POST in place of the server; it can wait first. */
	refuse?: (route: Route) => Promise<boolean>;
};
export const server: Server = {
	decisions: new Map(),
	own: new Map(),
	claims: new Map(),
	sent: []
};

export function reset() {
	server.decisions = new Map();
	server.own = new Map();
	server.claims = new Map();
	server.sent = [];
	server.refuse = undefined;
}

/** Stores `decision` on the issue `id`, for `software` alone when it is named. */
export const decide = (id: string, decision: Omit<Decision, 'id'>, software?: string) => {
	const stored = {
		id: `019b4f3a-0000-7000-8000-${String(server.sent.length + server.decisions.size + server.own.size).padStart(12, '0')}`,
		scope: software ? 'artifact' : 'all_places',
		...(software ? { artifact_id: software } : {}),
		vulnerability_id: `CVE-2026-${id}`,
		decided_at: new Date(Date.now() - 5.5 * 60_000).toISOString(),
		...decision
	};
	if (software) server.own.set(`${id} ${software}`, stored);
	else server.decisions.set(id, stored);
	return stored;
};
const placesOf = (id: string) =>
	SOFTWARE.map((place) => {
		const decision = server.own.get(`${id} ${place.artifact_id}`);
		const triage_status = decision?.status ?? server.decisions.get(id)?.status ?? 'untriaged';
		return { ...place, triage_status, ...(decision ? { decision } : {}) };
	});
/** The review state of the issue, as the server computes it. */
const review = (id: string) => {
	const triage_status = server.decisions.get(id)?.status ?? 'untriaged';
	const own = placesOf(id).filter((place) => place.decision);
	return {
		triage_status,
		places: SOFTWARE.length,
		mixed: own.filter((place) => place.triage_status !== triage_status).length,
		own_decisions: own.length,
		reviewed: placesOf(id).every((place) => place.triage_status !== 'untriaged')
	};
};
const issue = (id: string) => {
	const at = IDS.indexOf(id);
	const decision = server.decisions.get(id);
	const { reviewed, ...state } = review(id);
	return {
		id,
		vulnerability_id: `CVE-2026-${id}`,
		package: { name: `pkg-${at + 1}`, version: '1.0.0', type: 'npm' },
		group: at < 3 ? 'critical' : 'high',
		kev: at === 0,
		first_place: { name: 'payments-api', version: '3.4.1' },
		...state,
		needs_attention: at < 3 && !reviewed,
		...(decision ? { decision } : {}),
		fix: { state: 'fixed', versions: ['1.0.1'] },
		sources: ['grype_db'],
		details: { aliases: [`CVE-2026-${id}`] }
	};
};
const groupsOf = (list: ReturnType<typeof issue>[]) => ({
	licence: 0,
	critical: list.filter(({ group }) => group === 'critical').length,
	high: list.filter(({ group }) => group === 'high').length,
	medium: 0,
	low: 0,
	negligible: 0,
	unrated: 0
});

/** The findings call as the server gives it: the page after the issue that the cursor names. */
function findings(route: Route) {
	const params = new URL(route.request().url()).searchParams;
	const all = IDS.map(issue);
	const statuses = { untriaged: 0, not_affected: 0, mitigated: 0, accepted: 0, fix_planned: 0 };
	const at = (row: { id: string }) => new Set(placesOf(row.id).map((place) => place.triage_status));
	for (const row of all)
		for (const status of at(row)) statuses[status as keyof typeof statuses] += 1;
	const status = params.get('status');
	const listed = all.filter(
		(row) =>
			(params.get('needs_attention') !== 'true' || row.needs_attention) &&
			(status === null || at(row).has(status))
	);
	const decided = all.filter(
		(row) => row.triage_status !== 'untriaged' || row.own_decisions
	).length;
	const after = IDS.indexOf(params.get('cursor') ?? '');
	const limit = Number(params.get('limit') ?? 25);
	const items = listed.filter((row) => IDS.indexOf(row.id) > after).slice(0, limit);
	return route.fulfill({
		json: {
			items,
			page: {
				total: listed.length,
				...(items.length === limit ? { next_cursor: items.at(-1)?.id } : {}),
				counts: {
					groups: groupsOf(all),
					exploited: 1,
					statuses,
					open: 27,
					reviewed: 27 - statuses.untriaged,
					decided,
					needs_attention: all.filter((row) => row.needs_attention).length
				},
				matching: {
					groups: groupsOf(listed),
					kinds: { all: 27, vulnerability: 27, licence: 0 },
					statuses,
					decided
				}
			}
		}
	});
}
const idOf = (route: Route) => /\/findings\/(i\d+)/.exec(route.request().url())?.[1] ?? '';
export const fail = (status: number, code: string) => async (route: Route) => {
	await route.fulfill({ status, json: { error: { code, message: 'No.' } } });
	return true;
};

/** Answers the reads and the decisions of `page` as `username`'s server. */
export async function serve(page: Page, username: string) {
	const coverage = {
		in_scope: 3,
		sbomd: 3,
		scanned: 3,
		failed: 0,
		unsupported: 0,
		no_database: 0,
		waiting: 0
	};
	await page.route('**/api/v1/posture', (route) =>
		route.fulfill({
			json: {
				as_of: new Date().toISOString(),
				connections: 1,
				checking: { active: false },
				gaps: [],
				issues_trend: [],
				provenance: { sources: [], coverage, freshness: [], caveats: [] }
			}
		})
	);
	await page.route('**/api/v1/findings?*', findings);
	await page.route(DETAIL, (route) =>
		route.fulfill({
			json: {
				issue: issue(idOf(route)),
				order: { group: 'high', position: 1, group_size: 1, inputs: [], words: 'First.' },
				decisions: [],
				vendor_claims: server.claims.get(idOf(route)) ?? [],
				checked_at: new Date(Date.now() - 38.5 * 60_000).toISOString()
			}
		})
	);
	await page.route(PLACES, (route) => route.fulfill({ json: { items: placesOf(idOf(route)) } }));
	await page.route(DECISIONS, async (route) => {
		const body = route.request().postDataJSON() as Sent;
		server.sent.push([idOf(route), body]);
		if (await server.refuse?.(route)) return;
		const { status, justification, artifact_id: software } = body;
		const id = idOf(route);
		const last = software ? server.own.get(`${id} ${software}`) : server.decisions.get(id);
		if ((last?.id ?? null) !== body.supersedes)
			return void (await fail(409, 'decision_changed')(route));
		const reason = justification?.trim();
		const stored = decide(id, { status, justification: reason, author: username }, software);
		await route.fulfill({ status: 201, json: { decision: stored, finding: review(id) } });
	});
}

const entry = (seq: number, more: Partial<AuditEntry>): AuditEntry => ({
	id: `019b4f3a-0000-7000-8000-${String(seq).padStart(12, '0')}`,
	seq,
	recorded_at: new Date(Date.now() - (50 - seq) * 60_000).toISOString(),
	entry_type: 'scan.completed',
	subject: 'artifact:01930000-0000-7000-8000-000000000001',
	subject_kind: 'software',
	subject_name: 'payments-api 3.4.1',
	actor: 'armoury',
	tool_versions: { grype: '0.122.1' },
	superseded_by: [],
	...more
});
const decision: Partial<AuditEntry> = {
	entry_type: 'triage.decision_recorded',
	subject: 'finding:i1',
	subject_kind: 'finding',
	subject_name: 'pkg-1 1.0.0 · CVE-2026-i1',
	actor: 'Priya',
	tool_versions: {}
};
/** Three ledger entries: a decision, the one it replaces and a scan. */
export const ENTRIES = [
	entry(42, {
		...decision,
		decision: { status: 'mitigated', reason: 'Firewall rule 12.' },
		supersedes: entry(41, {}).id
	}),
	entry(41, {
		...decision,
		decision: { status: 'fix_planned' },
		superseded_by: [entry(42, {}).id]
	}),
	entry(40, {})
];

/** Answers the audit trail reads with `ENTRIES`, and the verification with `report`. */
export async function auditTrail(page: Page, report: Partial<Verification> = {}) {
	await page.route('**/api/v1/evidence/entries?*', (route) => {
		const subject = new URL(route.request().url()).searchParams.get('subject');
		const items = ENTRIES.filter((item) => subject === null || item.subject === subject);
		return route.fulfill({ json: { items, page: { total: items.length } } });
	});
	await page.route('**/api/v1/evidence/entries/*', (route) => {
		const found = ENTRIES.find((item) => route.request().url().endsWith(item.id));
		return found
			? route.fulfill({ json: { entry: found, content: '{\n    "status": "recorded"\n}' } })
			: fail(404, 'not_found')(route).then(() => undefined);
	});
	await page.route('**/api/v1/evidence/verification', (route) =>
		route.fulfill({ json: { status: 'intact', entries: 42, uncovered_entries: 2, ...report } })
	);
}
