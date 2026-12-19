// The `perf:reeval` feed gate (Story 4.8, D2, D6): lists Grype DB A, B or C, proxies only their pinned
// archives and the five enrichment sources (end of life, Story 4.9), answers 503 for a closed source and
// notes its first request.
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';

const PORT = Number(process.env.GATE_PORT ?? '8080');
const { source, databases } = JSON.parse(readFileSync(new URL('./databases.json', import.meta.url), 'utf8'));
const CVE_RELEASES = 'https://github.com/CVEProject/cvelistV5/releases/download/';
// The control plane's built-in endpoints (control-plane/src/enrichment/mod.rs); a prefix keeps the rest of the path.
const ROUTES = [
	{ prefix: '/kev', feed: 'kev', upstream: 'https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json', exact: true },
	{ prefix: '/epss', feed: 'epss', upstream: 'https://epss.empiricalsecurity.com/epss_scores-current.csv.gz', exact: true },
	{ prefix: '/cve-list/', feed: 'cve_list', upstream: CVE_RELEASES },
	{ prefix: '/osv-api/', feed: 'osv', upstream: 'https://api.osv.dev/' },
	{ prefix: '/osv-all', feed: 'osv', upstream: 'https://osv-vulnerabilities.storage.googleapis.com/all.zip', exact: true },
	{ prefix: '/end-of-life', feed: 'end_of_life', upstream: 'https://endoflife.date/api/v1/products/full', exact: true },
];
const FEEDS = ['kev', 'epss', 'cve_list', 'osv', 'end_of_life'];
const KEPT_HEADERS = ['content-type', 'content-length', 'last-modified', 'etag'];

const state = {
	listing: process.env.GATE_LISTING ?? 'a',
	archives: Object.fromEntries(Object.keys(databases).map((name) => [name, 0])),
	feeds: Object.fromEntries(FEEDS.map((feed) => [feed, { open: false, opened_at: null, first_request_at: null, requests: 0, refused: 0 }])),
	// CVE List baselines served from another release (DW-178).
	baseline_rerouted: 0,
};
const setFeed = (feed, open) => {
	const entry = state.feeds[feed];
	entry.open = open;
	if (open) Object.assign(entry, { opened_at: Date.now(), first_request_at: null });
};
for (const feed of FEEDS) setFeed(feed, process.env.GATE_FEEDS === 'open');

const log = (line) => console.log(`${new Date().toISOString()} ${line}`);
const json = (res, status, body) => {
	res.writeHead(status, { 'content-type': 'application/json' });
	res.end(JSON.stringify(body));
};

async function body(req) {
	const chunks = [];
	for await (const chunk of req) chunks.push(chunk);
	return Buffer.concat(chunks);
}

/** Streams `target` back; redirects are followed here, so the control plane only ever reaches the gate. */
async function proxy(req, res, target) {
	const sent = req.method === 'GET' || req.method === 'HEAD' ? undefined : await body(req);
	const headers = { 'accept-encoding': 'identity' };
	if (req.headers['content-type']) headers['content-type'] = req.headers['content-type'];
	const upstream = await fetch(target, { method: req.method, headers, body: sent, redirect: 'follow' });
	const kept = {};
	for (const name of KEPT_HEADERS) {
		const value = upstream.headers.get(name);
		// A decoded body no longer has the upstream length.
		if (value && !(name === 'content-length' && upstream.headers.get('content-encoding'))) kept[name] = value;
	}
	res.writeHead(upstream.status, kept);
	if (!upstream.body || req.method === 'HEAD') return res.end();
	await pipeline(Readable.fromWeb(upstream.body), res);
}

function listing() {
	const db = databases[state.listing];
	return { status: 'active', schemaVersion: db.schemaVersion, built: db.built, path: db.path, checksum: db.checksum };
}

function admin(req, res, path) {
	if (req.method === 'GET' && path === '/admin/state') return json(res, 200, state);
	const listed = path.match(/^\/admin\/listing\/([a-z])$/);
	if (req.method === 'POST' && listed && databases[listed[1]]) {
		state.listing = listed[1];
		log(`listing ${listed[1]}`);
		return json(res, 200, state);
	}
	const feed = path.match(/^\/admin\/feeds\/([a-z_]+)\/(open|close)$/);
	if (req.method === 'POST' && feed && FEEDS.includes(feed[1])) {
		setFeed(feed[1], feed[2] === 'open');
		log(`${feed[1]} ${feed[2]}`);
		return json(res, 200, state);
	}
	return json(res, 404, { error: `no admin route ${req.method} ${path}` });
}

async function handle(req, res) {
	const url = new URL(req.url, 'http://gate');
	const path = url.pathname;
	if (path === '/healthz') return json(res, 200, { status: 'ok' });
	if (path.startsWith('/admin/')) return admin(req, res, path);
	if (path === '/grype/latest.json') return json(res, 200, listing());
	if (path.startsWith('/grype/')) {
		const name = Object.keys(databases).find((key) => `/grype/${databases[key].path}` === path);
		if (!name) return json(res, 404, { error: 'not a pinned archive' });
		state.archives[name] += 1;
		log(`archive ${name} requested`);
		return proxy(req, res, `${source}${databases[name].path}`);
	}
	const route = ROUTES.find(({ prefix, exact }) => (exact ? path === prefix : path.startsWith(prefix)));
	if (!route) return json(res, 404, { error: 'no such route' });
	const feed = state.feeds[route.feed];
	if (!feed.open) {
		feed.refused += 1;
		return json(res, 503, { error: `${route.feed} is closed` });
	}
	feed.requests += 1;
	if (feed.first_request_at === null) {
		feed.first_request_at = Date.now();
		log(`${route.feed} first request after the open`);
	}
	const rest = route.exact ? '' : `${path.slice(route.prefix.length)}${url.search}`;
	const baseline = route.feed === 'cve_list' ? await baselineAsset(rest) : null;
	return proxy(req, res, baseline ?? `${route.upstream}${rest}`);
}

/** NOTE: the CVE List's `cve_<day>_0000Z` release sometimes names its baseline after the day before (DW-178),
 * so a baseline missing there is taken from the day's other releases; the gate logs each such answer. */
async function baselineAsset(rest) {
	const wanted = rest.match(/^cve_(\d{4}-\d{2}-\d{2})_0000Z\/(\1_all_CVEs_at_midnight\.zip\.zip)$/);
	if (!wanted) return null;
	const direct = await fetch(`${CVE_RELEASES}${rest}`, { method: 'HEAD', redirect: 'follow' });
	if (direct.status !== 404) return null;
	const releases = await fetch('https://api.github.com/repos/CVEProject/cvelistV5/releases?per_page=100', { headers: { accept: 'application/vnd.github+json' } });
	if (!releases.ok) {
		log(`cve_list baseline ${wanted[2]} missing; the release lookup answered ${releases.status}`);
		return null;
	}
	const asset = (await releases.json()).flatMap((release) => release.assets ?? []).find((candidate) => candidate.name === wanted[2]);
	if (!asset) {
		log(`cve_list baseline ${wanted[2]} missing; no recent release has it`);
		return null;
	}
	state.baseline_rerouted += 1;
	log(`cve_list baseline ${wanted[2]} served from ${asset.browser_download_url}`);
	return asset.browser_download_url;
}

/** A pinned archive that the source no longer serves fails the gate, and so the run (D1). */
async function checkArchives() {
	for (const [name, db] of Object.entries(databases)) {
		const response = await fetch(`${source}${db.path}`, { method: 'HEAD' });
		if (!response.ok) throw new Error(`archive ${name} (${db.path}) answered ${response.status}`);
	}
}

checkArchives()
	.then(() => {
		createServer((req, res) => {
			handle(req, res).catch((error) => {
				log(`${req.method} ${req.url}: ${error.message}`);
				if (res.headersSent) res.destroy(error);
				else json(res, 502, { error: error.message });
			});
		}).listen(PORT, () => log(`feed gate on ${PORT}: listing ${state.listing}, feeds ${process.env.GATE_FEEDS ?? 'closed'}`));
	})
	.catch((error) => {
		console.error(`FAIL ${error.message}`);
		process.exit(1);
	});
