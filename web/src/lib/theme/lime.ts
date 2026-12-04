// Lime's agreed jobs (DESIGN.md Accent and selection, UX-DR36): every lime reference in web/src must match one.

export type LimeJob = {
	job: string;
	/** The whole class token (variants included) or the `var(--lime…)` reference. */
	token: RegExp;
	/** Where the job applies: the file (relative to web/src) and the class string around the token. */
	where?: (file: string, classes: string) => boolean;
};

export const LIME_JOBS: LimeJob[] = [
	{ job: 'the one primary action', token: /^(?:bg-primary|hover:bg-lime-hover)$/ },
	// NOTE: the logo is lime in the approved mock but not in DESIGN.md's list; Daniel to confirm (spec Decisions).
	{
		job: 'the active nav item, the Issues badge and the logo',
		token: /^(?:bg|text|fill)-lime$/,
		where: (file) => file === 'lib/design/Sidebar.svelte'
	},
	{
		job: 'focus ring on ink or forest',
		token: /^(?:focus-visible:|\[&_\*:focus-visible\]:)(?:outline|ring)-lime$/,
		where: (_file, classes) => /(?:^|\s)bg-(?:ink|forest)(?:\s|$)/.test(classes)
	},
	{ job: 'text selection', token: /^selection:[a-z]+-lime$/ },
	{
		job: 'the selected map node and its centre dot',
		token: /^(?:[a-z]+-lime|var\(--lime\))$/,
		// The Exposure capability's map files only, so the keyboard map (`lib/command/KeyboardMap.svelte`) is not one.
		where: (file) => /^(?:lib\/exposure|routes\/\(app\)\/exposure)\/.*Map[^/]*\.svelte$/.test(file)
	},
	{
		job: 'the all-clear tints',
		token: /^(?:[a-z]+-lime-(?:wash|ring)|var\(--lime-(?:wash|ring)\))$/,
		where: (file) => /^lib\/design\/AllClear[^/]*\.svelte$/.test(file)
	}
];

/** The job a lime reference does in `file`, or undefined when it does none. */
export function limeJob(file: string, token: string, classes: string): string | undefined {
	return LIME_JOBS.find((job) => job.token.test(token) && (job.where?.(file, classes) ?? true))
		?.job;
}

const FILLS = new Set(['bg-primary', 'bg-lime']);

/** The elements in rendered HTML that carry a lime fill without a variant (a primary action or the active nav item). */
export function limeFills(html: string): number {
	const classLists = [...html.matchAll(/\sclass="([^"]*)"/g)].map((match) => match[1].split(/\s+/));
	return classLists.filter((tokens) => tokens.some((token) => FILLS.has(token))).length;
}
