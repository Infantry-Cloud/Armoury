// BMAD loop extension: the router picks the stage of story-lifecycle.md, and the loop starts each stage with its model.
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';

const EXT = '../../.pi/extensions/bmad-flow/extensions/bmad-orchestrator';
const { detectEpicStates, detectStoryStates, loadFlowConfig } = await import(`${EXT}/detector.ts`);
const { buildDecisionReport } = await import(`${EXT}/report.ts`);
const { decideNextStep } = await import(`${EXT}/router.ts`);
const { DEFAULT_PRESETS } = await import(`${EXT}/policy.ts`);
const { default: extension } = await import(`${EXT}/index.ts`);

const NORMAL = '1-5-design-tokens';
const RISKY = '1-3-sign-in';
const OPUS = { provider: 'anthropic', id: 'claude-opus-5-5' };
const FABLE = { provider: 'anthropic', id: 'claude-fable-5-2' };
const SPEC_DIR = '_bmad-output/implementation-artifacts';

function write(root, path, text) {
	mkdirSync(dirname(join(root, path)), { recursive: true });
	writeFileSync(join(root, path), text);
}

// A project with the given sprint statuses, spec frontmatter per story, ATDD checklists and flow settings.
function project(t, { stories, specs = {}, atdd = [], flow = {} }) {
	const root = mkdtempSync(join(tmpdir(), 'bmad-flow-'));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	write(root, '_bmad/_config/manifest.yaml', 'modules: []\n');
	write(root, '.pi/extensions/bmad-flow/flow.json', JSON.stringify({ highRiskStories: ['1.3'], ...flow }));
	const lines = Object.entries(stories).map(([key, status]) => `  ${key}: ${status}`);
	write(root, `${SPEC_DIR}/sprint-status.yaml`, `story_location: ${SPEC_DIR}\ndevelopment_status:\n  epic-1: in-progress\n${lines.join('\n')}\n`);
	for (const [key, fields] of Object.entries(specs)) spec(root, key, fields);
	for (const key of atdd) write(root, `_bmad-output/test-artifacts/atdd-checklist-${key}.md`, '# ATDD\n');
	return root;
}

function spec(root, key, fields) {
	const frontmatter = Object.entries(fields).map(([name, value]) => `${name}: '${value}'`);
	write(root, `${SPEC_DIR}/spec-${key}.md`, `---\n${frontmatter.join('\n')}\n---\n\n# Spec\n`);
}

function next(root) {
	const config = loadFlowConfig(root);
	const stories = detectStoryStates(root, config);
	return decideNextStep(stories, config, detectEpicStates(root, stories));
}

test('the router picks the lifecycle stage and its skill from the sprint status and the spec', (t) => {
	// [stories, specs, ATDD checklists, expected stage, expected start of the kickoff message]
	const cases = [
		[{ [NORMAL]: 'backlog' }, {}, [], 'build', `/skill:bmad-build Story 1.5 (${NORMAL})`],
		[{ [RISKY]: 'backlog' }, {}, [], 'plan', `/skill:bmad-build Story 1.3 (${RISKY})`],
		[{ [RISKY]: 'backlog' }, { [RISKY]: { status: 'draft' } }, [], 'plan', '/skill:bmad-build Story 1.3'],
		[{ [RISKY]: 'ready-for-dev' }, { [RISKY]: { status: 'ready-for-dev' } }, [], 'atdd', `/skill:bmad-testarch-atdd ${SPEC_DIR}/spec-${RISKY}.md`],
		[{ [RISKY]: 'ready-for-dev' }, { [RISKY]: { status: 'ready-for-dev' } }, [RISKY], 'build', `/skill:bmad-build ${SPEC_DIR}/spec-${RISKY}.md`],
		[{ [NORMAL]: 'ready-for-dev' }, { [NORMAL]: { status: 'ready-for-dev' } }, [], 'build', `/skill:bmad-build ${SPEC_DIR}/spec-${NORMAL}.md`],
		[{ [NORMAL]: 'in-progress' }, { [NORMAL]: { status: 'in-progress' } }, [], 'build', '/skill:bmad-build'],
		[{ [NORMAL]: 'review' }, { [NORMAL]: { status: 'done' } }, [], 'close', 'BMAD loop, story 1.5'],
		[{ [RISKY]: 'review' }, { [RISKY]: { status: 'done' } }, [RISKY], 'review', `/skill:bmad-code-review ${SPEC_DIR}/spec-${RISKY}.md`],
		[{ [RISKY]: 'review' }, { [RISKY]: { status: 'done', code_review: 'changes-requested' } }, [RISKY], 'review', '/skill:bmad-code-review'],
		[{ [RISKY]: 'review' }, { [RISKY]: { status: 'done', code_review: 'passed' } }, [RISKY], 'test-review', `/skill:bmad-testarch-test-review ${SPEC_DIR}/spec-${RISKY}.md`],
		[{ [RISKY]: 'review' }, { [RISKY]: { status: 'done', code_review: 'passed', test_review: 'changes-requested' } }, [RISKY], 'test-review', '/skill:bmad-testarch-test-review'],
		[{ [RISKY]: 'review' }, { [RISKY]: { status: 'done', code_review: 'passed', test_review: 'passed' } }, [RISKY], 'close', 'BMAD loop, story 1.3'],
		// The spec can mark a story high risk that flow.json does not list.
		[{ [NORMAL]: 'review' }, { [NORMAL]: { status: 'done', risk: 'high' } }, [], 'review', '/skill:bmad-code-review'],
		// A done story is skipped: the next story in sprint order is the target.
		[{ [RISKY]: 'done', [NORMAL]: 'backlog' }, { [RISKY]: { status: 'done' } }, [], 'build', '/skill:bmad-build Story 1.5'],
	];
	for (const [stories, specs, atdd, stage, prompt] of cases) {
		const step = next(project(t, { stories, specs, atdd }));
		assert.equal(step.kind, 'run', JSON.stringify(stories));
		assert.equal(step.stage, stage, JSON.stringify({ stories, specs, atdd }));
		assert.ok(step.prompt.startsWith(prompt), `${stage}: ${step.prompt}`);
	}
	const close = next(project(t, { stories: { [NORMAL]: 'review' }, specs: { [NORMAL]: { status: 'done' } } }));
	assert.match(close.prompt, /^1\. .*run `mise run e2e` against it .*readyz/m, 'the close stage checks the dev deployment before the push');
	assert.match(close.prompt, /^5\. Run `mise run clean`/m, 'the close stage keeps only the latest build');
	assert.match(close.prompt, /`ci-gate` includes CodeQL/);
	assert.doesNotMatch(close.prompt, /check:codeql/, 'a normal story relies on CI for CodeQL');
	const riskyClose = next(project(t, { stories: { [RISKY]: 'review' }, specs: { [RISKY]: { status: 'done', code_review: 'passed', test_review: 'passed' } }, atdd: [RISKY] }));
	assert.match(riskyClose.prompt, /high risk: also run `mise run check:codeql` .* before the push/);
	const finished = project(t, { stories: { [NORMAL]: 'done' } });
	assert.equal(next(finished).stage, 'trace', 'the last epic still gets its trace');
	write(finished, '_bmad-output/test-artifacts/traceability/epic-1-trace.md', '# Trace\n');
	assert.equal(next(finished).kind, 'stop');
	assert.match(next(project(t, { stories: { [NORMAL]: 'review' }, specs: { [NORMAL]: { status: 'odd' } } })).reason, /unknown spec status 'odd'/);
});

// A stub Pi: records what the extension registers, sends and sets.
function stubPi() {
	const pi = { handlers: {}, commands: {}, tools: {}, sent: [], models: [], names: [], thinking: 'low' };
	pi.on = (name, handler) => (pi.handlers[name] = handler);
	pi.registerCommand = (name, options) => (pi.commands[name] = options.handler);
	pi.registerTool = (tool) => (pi.tools[tool.name] = tool);
	pi.sendUserMessage = (text, options) => pi.sent.push([text, options]);
	pi.setModel = async (model) => (pi.models.push(`${model.provider}/${model.id}`), true);
	pi.getThinkingLevel = () => pi.thinking;
	pi.setThinkingLevel = (level) => (pi.thinking = level);
	pi.setSessionName = (name) => pi.names.push(name);
	return pi;
}

// A stub context for the session `file`. `newSession` hands a context for `nextFile` to `withSession`.
function stubCtx(file, { model = OPUS, available = [OPUS, FABLE], nextFile, kickoffs = [], notes = [] } = {}) {
	const ctx = {
		hasUI: true,
		model,
		ui: {
			notify: (message, level) => notes.push([level, message]),
			setStatus: () => {},
			setWidget: () => {},
			setTitle: () => {},
			setWorkingMessage: () => {},
		},
		modelRegistry: { getAvailable: () => available },
		sessionManager: { getSessionFile: () => file },
		waitForIdle: async () => {},
		newSession: async ({ withSession }) => {
			const replaced = stubCtx(nextFile, { notes });
			replaced.sendUserMessage = async (text, options) => kickoffs.push([text, options]);
			await withSession(replaced);
			return { cancelled: false };
		},
	};
	return ctx;
}

test('the loop starts Code Review with the review model, waits while the stage is open, then closes with the work model', async (t) => {
	const root = project(t, { stories: { [RISKY]: 'review' }, specs: { [RISKY]: { status: 'done' } }, atdd: [RISKY] });
	const state = () => JSON.parse(readFileSync(join(root, '.pi/bmad/loop-state.json'), 'utf8'));
	const origin = process.cwd();
	process.chdir(root);
	t.after(() => process.chdir(origin));
	const pi = stubPi();
	extension(pi);
	const kickoffs = [];

	await pi.commands['bmad-loop']('', stubCtx('main', { nextFile: 'stage-1', kickoffs }));
	assert.ok(kickoffs[0][0].startsWith('/skill:bmad-code-review'), kickoffs[0][0]);
	assert.deepEqual(kickoffs[0][1], { expandPromptTemplates: true }, 'the skill command is expanded');
	assert.ok(Date.parse(state().startedAt) > 0, 'the stage start time is recorded');
	assert.deepEqual(
		{ ...state(), updatedAt: '', startedAt: '' },
		{ active: true, storyKey: RISKY, stage: 'review', kickoffPending: true, launches: 1, nudges: 0, sessionFile: 'stage-1', updatedAt: '', startedAt: '' },
	);

	// The kickoff message in the stage session sets the review model; a subagent's message does not.
	await pi.handlers.input({ source: 'extension', text: kickoffs[0][0] }, stubCtx('child'));
	assert.deepEqual(pi.models, []);
	await pi.handlers.input({ source: 'extension', text: kickoffs[0][0] }, stubCtx('stage-1'));
	assert.deepEqual([pi.models, pi.thinking, pi.names, state().kickoffPending], [['anthropic/claude-fable-5-2'], 'high', ['BMAD 1.3 review'], false]);

	// The review is not complete (the agent asked a question), or another session settled: the loop waits.
	await pi.handlers.agent_settled({}, stubCtx('stage-1', { model: FABLE }));
	spec(root, RISKY, { status: 'done', code_review: 'passed' });
	await pi.handlers.agent_settled({}, stubCtx('other', { model: FABLE }));
	assert.deepEqual(pi.sent, []);

	// The verdict is recorded: the stage session starts the next stage through the command.
	await pi.handlers.agent_settled({}, stubCtx('stage-1', { model: FABLE }));
	assert.deepEqual(pi.sent, [['/bmad-loop', { expandPromptTemplates: true }]]);
	await pi.commands['bmad-loop']('', stubCtx('stage-1', { model: FABLE, nextFile: 'stage-2', kickoffs }));
	assert.ok(kickoffs[1][0].startsWith('/skill:bmad-testarch-test-review'), kickoffs[1][0]);
	await pi.handlers.input({ source: 'extension', text: kickoffs[1][0] }, stubCtx('stage-2', { model: OPUS }));
	assert.deepEqual([pi.models.at(-1), state().stage, state().launches], ['anthropic/claude-fable-5-2', 'test-review', 2]);

	// The test review passes: the close stage runs on the work model.
	spec(root, RISKY, { status: 'done', code_review: 'passed', test_review: 'passed' });
	await pi.handlers.agent_settled({}, stubCtx('stage-2', { model: FABLE }));
	await pi.commands['bmad-loop']('', stubCtx('stage-2', { model: FABLE, nextFile: 'stage-3', kickoffs }));
	assert.ok(kickoffs[2][0].startsWith('BMAD loop, story 1.3'), kickoffs[2][0]);
	assert.match(kickoffs[2][0], /jj-vcs\.md \("Pushing"\)/);
	await pi.handlers.input({ source: 'extension', text: kickoffs[2][0] }, stubCtx('stage-3', { model: FABLE }));
	assert.deepEqual([pi.models.at(-1), state().stage, state().launches], ['anthropic/claude-opus-5-5', 'close', 3]);

	// An aborted run stops the loop and starts nothing.
	await pi.handlers.agent_settled({ aborted: true }, stubCtx('stage-3'));
	assert.deepEqual([state().active, pi.sent.length], [false, 2]);
});

test('/bmad-loop after waits for the working session: the loop starts only after the session says that its task is complete', async (t) => {
	const root = project(t, { stories: { [NORMAL]: 'backlog' } });
	const state = () => JSON.parse(readFileSync(join(root, '.pi/bmad/loop-state.json'), 'utf8'));
	const origin = process.cwd();
	process.chdir(root);
	t.after(() => process.chdir(origin));
	const pi = stubPi();
	extension(pi);
	const kickoffs = [];
	const ready = (file) => pi.tools.bmad_loop_ready.execute('id', {}, undefined, undefined, stubCtx(file));

	// Not armed: the tool changes nothing, and a settled turn starts nothing.
	assert.match((await ready('work')).content[0].text, /not armed/);
	await pi.handlers.agent_settled({}, stubCtx('work'));
	assert.deepEqual(pi.sent, []);

	// Armed: no new session yet; the agent gets the note; the loop itself stays off.
	await pi.commands['bmad-loop'](' after ', stubCtx('work', { nextFile: 'stage-1', kickoffs }));
	assert.deepEqual([kickoffs, state().active, state().handoffSessionFile, state().handoffReady], [[], false, 'work', false]);
	assert.match(pi.sent[0][0], /call the tool `bmad_loop_ready`/);

	// The session still works (a turn ends, another session settles, another session calls the tool): nothing starts.
	await pi.handlers.agent_settled({}, stubCtx('work'));
	await pi.handlers.agent_settled({}, stubCtx('other'));
	assert.match((await ready('other')).content[0].text, /not armed/);
	await pi.handlers.agent_settled({}, stubCtx('work'));
	assert.equal(pi.sent.length, 1);

	// Ready, but the turn was aborted: the hand-off waits. The next settled turn starts the loop one time.
	assert.match((await ready('work')).content[0].text, /End your turn now/);
	await pi.handlers.agent_settled({ aborted: true }, stubCtx('work'));
	assert.equal(pi.sent.length, 1);
	await pi.handlers.agent_settled({}, stubCtx('work'));
	assert.deepEqual(pi.sent[1], ['/bmad-loop', { expandPromptTemplates: true }]);
	await pi.handlers.agent_settled({}, stubCtx('work'));
	assert.equal(pi.sent.length, 2, 'the hand-off fires one time');
	await pi.commands['bmad-loop']('', stubCtx('work', { nextFile: 'stage-1', kickoffs }));
	assert.ok(kickoffs[0][0].startsWith('/skill:bmad-build'), kickoffs[0][0]);
	assert.deepEqual([state().active, state().sessionFile, state().handoffSessionFile], [true, 'stage-1', undefined]);

	// While the loop is on, `after` is refused; /bmad-stop disarms an armed hand-off.
	const notes = [];
	await pi.commands['bmad-loop']('after', stubCtx('work', { notes }));
	assert.match(notes.at(-1)[1], /run \/bmad-stop first/);
	await pi.commands['bmad-stop']('', stubCtx('work'));
	await pi.commands['bmad-loop']('after', stubCtx('work'));
	assert.equal(state().handoffSessionFile, 'work');
	await pi.commands['bmad-stop']('', stubCtx('work'));
	assert.equal(state().handoffSessionFile, undefined);
});

test('the review and TestArch stages use the review model; the other stages use the work model', () => {
	assert.deepEqual(
		Object.fromEntries(Object.entries(DEFAULT_PRESETS).map(([stage, preset]) => [stage, preset.model])),
		{
			plan: 'anthropic/claude-opus-5-5',
			atdd: 'anthropic/claude-fable-5-2',
			build: 'anthropic/claude-opus-5-5',
			review: 'anthropic/claude-fable-5-2',
			'test-review': 'anthropic/claude-fable-5-2',
			close: 'anthropic/claude-opus-5-5',
			trace: 'anthropic/claude-fable-5-2',
		},
	);
});

test('a review or TestArch skill that the user starts by hand gets the review model; other skills do not', async (t) => {
	const root = project(t, { stories: { [NORMAL]: 'backlog' } });
	const origin = process.cwd();
	process.chdir(root);
	t.after(() => process.chdir(origin));
	for (const [text, models] of [
		['/skill:bmad-review the retro diff', ['anthropic/claude-fable-5-2']],
		['/skill:bmad-testarch-atdd spec.md', ['anthropic/claude-fable-5-2']],
		['/skill:bmad-testarch-trace epic 1', ['anthropic/claude-fable-5-2']],
		['/skill:bmad-reviewer spec.md', []],
		['/skill:bmad-build spec.md', []],
	]) {
		const pi = stubPi();
		extension(pi);
		await pi.handlers.input({ source: 'interactive', text }, stubCtx('main'));
		assert.deepEqual(pi.models, models, text);
	}
});

test('a Code Review that the user starts by hand gets the review model, and a missing model is a warning', async (t) => {
	const root = project(t, { stories: { [NORMAL]: 'backlog' } });
	const origin = process.cwd();
	process.chdir(root);
	t.after(() => process.chdir(origin));
	const pi = stubPi();
	extension(pi);

	await pi.handlers.input({ source: 'interactive', text: 'please review this' }, stubCtx('main'));
	assert.deepEqual(pi.models, []);
	await pi.handlers.input({ source: 'interactive', text: '/skill:bmad-code-review spec.md' }, stubCtx('main'));
	assert.deepEqual(pi.models, ['anthropic/claude-fable-5-2']);

	const notes = [];
	await pi.handlers.input({ source: 'interactive', text: '/skill:bmad-code-review spec.md' }, stubCtx('main', { available: [OPUS], notes }));
	assert.deepEqual(pi.models, ['anthropic/claude-fable-5-2'], 'no second model change');
	assert.deepEqual(notes.map(([level]) => level), ['warning']);
	assert.match(notes[0][1], /claude-fable-5-2 is not available/);
});

test('an unattended loop blocks questions, sends continue messages, and stops at the end of the epic', async (t) => {
	const other = '2-1-ledger';
	const root = project(t, {
		stories: { [NORMAL]: 'review', [other]: 'backlog' },
		specs: { [NORMAL]: { status: 'done' } },
		flow: { unattended: true, maxNudgesPerStage: 2 },
	});
	const state = () => JSON.parse(readFileSync(join(root, '.pi/bmad/loop-state.json'), 'utf8'));
	const origin = process.cwd();
	process.chdir(root);
	t.after(() => process.chdir(origin));
	const pi = stubPi();
	extension(pi);
	const kickoffs = [];
	const notes = [];

	await pi.commands['bmad-loop']('', stubCtx('main', { nextFile: 'stage-1', kickoffs }));
	assert.match(kickoffs[0][0], /Unattended run: follow _bmad\/custom\/story-lifecycle\.md \("Unattended loop"\)/);

	await pi.handlers.input({ source: 'extension', text: kickoffs[0][0] }, stubCtx('stage-1'));

	// A question in the stage session is refused with the rule; other tools and other sessions pass.
	const blocked = await pi.handlers.tool_call({ toolName: 'ask_user_question' }, stubCtx('stage-1'));
	assert.deepEqual([blocked?.block, /take the recommended option/.test(blocked?.reason)], [true, true]);
	assert.equal(await pi.handlers.tool_call({ toolName: 'edit' }, stubCtx('stage-1')), undefined);
	assert.equal(await pi.handlers.tool_call({ toolName: 'ask_user_question' }, stubCtx('main')), undefined);

	// The stage waits: two continue messages, then the loop stops.
	await pi.handlers.agent_settled({}, stubCtx('stage-1'));
	await pi.handlers.agent_settled({}, stubCtx('stage-1'));
	assert.deepEqual(pi.sent.map(([text]) => /take the recommended option now/.test(text)), [true, true]);
	await pi.handlers.agent_settled({}, stubCtx('stage-1', { notes }));
	assert.deepEqual([pi.sent.length, state().active], [2, false]);
	assert.match(notes.at(-1)[1], /did not complete after 2 continue messages/);

	// After the last story of epic 1 closes, the next story is in epic 2: the loop stops.
	await pi.commands['bmad-loop']('', stubCtx('main', { nextFile: 'stage-2', kickoffs }));
	write(root, `${SPEC_DIR}/sprint-status.yaml`, `story_location: ${SPEC_DIR}\ndevelopment_status:\n  ${NORMAL}: done\n  ${other}: backlog\n`);
	write(root, '_bmad-output/test-artifacts/traceability/epic-1-trace.md', '# Trace\n');
	await pi.commands['bmad-loop']('', stubCtx('stage-2', { nextFile: 'stage-3', kickoffs, notes }));
	assert.deepEqual([kickoffs.length, state().active], [2, false]);
	assert.match(notes.at(-1)[1], /epic 1 is complete/);
});

test('the epic trace runs after the last story of an epic, writes the decision report, and the loop stops after it', async (t) => {
	const last = '1-9-guards';
	const later = '2-1-ledger';
	const root = project(t, {
		stories: { [NORMAL]: 'done', [last]: 'done', [later]: 'backlog' },
		specs: {
			[NORMAL]: { title: 'Story 1.5: Design tokens', status: 'done' },
			[last]: { title: 'Story 1.9: Guards', status: 'done' },
		},
		flow: { unattended: true },
	});
	write(root, `${SPEC_DIR}/spec-${last}.md`, "---\ntitle: 'Story 1.9: Guards'\nstatus: 'done'\n---\n\n## Spec Change Log\n\n- 2026-12-04 -- Unattended: plan approved.\n- 2026-12-04 -- Build done.\n");

	const step = next(root);
	assert.deepEqual([step.kind, step.stage, step.story.key], ['run', 'trace', last]);
	assert.ok(step.prompt.startsWith('/skill:bmad-testarch-trace epic 1'), step.prompt);
	assert.match(step.prompt, /_bmad-output\/test-artifacts\/traceability\/epic-1-trace\.md/);
	assert.match(step.prompt, /epic-1-unattended-decisions\.md/);

	// The loop writes the report before the trace kickoff, then stops when the next story is in epic 2.
	const origin = process.cwd();
	process.chdir(root);
	t.after(() => process.chdir(origin));
	const pi = stubPi();
	extension(pi);
	const kickoffs = [];
	const notes = [];
	await pi.commands['bmad-loop']('', stubCtx('main', { nextFile: 'trace', kickoffs, notes }));
	const report = readFileSync(join(root, `${SPEC_DIR}/epic-1-unattended-decisions.md`), 'utf8');
	assert.match(report, /### Story 1\.9: Guards\n\nSpec: `.*spec-1-9-guards\.md`\n\n- 2026-12-04 -- Unattended: plan approved\./);
	assert.doesNotMatch(report, /Build done/);
	assert.ok(kickoffs[0][0].startsWith('/skill:bmad-testarch-trace'), kickoffs[0][0]);

	write(root, '_bmad-output/test-artifacts/traceability/epic-1-trace.md', '# Trace\n\nPASS\n');
	assert.deepEqual([next(root).stage, next(root).story.key], ['build', later]);
	await pi.commands['bmad-loop']('', stubCtx('trace', { nextFile: 'later', kickoffs, notes }));
	assert.equal(kickoffs.length, 1, 'no stage of epic 2 starts');
	assert.match(notes.at(-1)[1], /epic 1 is complete\. Read .*epic-1-trace\.md and .*epic-1-unattended-decisions\.md/);

	// An epic that the retrospective marked done needs no trace.
	const closed = project(t, { stories: { [last]: 'done', [later]: 'backlog' } });
	write(closed, `${SPEC_DIR}/sprint-status.yaml`, `story_location: ${SPEC_DIR}\ndevelopment_status:\n  epic-1: done\n  ${last}: done\n  ${later}: backlog\n`);
	assert.equal(next(closed).story.key, later);
});

test('the decision report lists the unattended decisions and the open deferred entries of one epic', (t) => {
	const root = project(t, { stories: { [RISKY]: 'done', '2-1-ledger': 'backlog' } });
	write(root, `${SPEC_DIR}/spec-${RISKY}.md`, "---\ntitle: 'Story 1.3: Sign in'\nstatus: 'done'\n---\n\n- 2026-12-04 -- Unattended: kept the full spec.\n| 6 | Rotation | medium | defer | Real. Unattended: deferred | x |\n");
	write(root, `${SPEC_DIR}/deferred-work.md`, [
		'# Deferred work', '',
		'## DW-01: Open from 1.3', '', '- Status: open', '- Owner: AI-5', '- Source: Story 1.3, code review (2026-12-04)', '- Severity: medium', '',
		'## DW-02: Resolved from 1.3', '', '- Status: resolved', '- Owner: Story 1.3', '- Source: Story 1.3, Build review (2026-12-04)', '- Severity: low', '',
		'## DW-03: Open from 2.1', '', '- Status: open', '- Owner: Story 2.2', '- Source: Story 2.1, closure (2026-12-05)', '- Severity: low', '',
	].join('\n'));
	const config = loadFlowConfig(root);
	const report = buildDecisionReport(root, '1', detectStoryStates(root, config), new Date('2026-12-04T12:00:00Z'));
	assert.match(report, /^# Epic 1: unattended decisions and open deferred work$/m);
	assert.match(report, /on 2026-12-04/);
	assert.match(report, /^- 2026-12-04 -- Unattended: kept the full spec\.$/m);
	assert.match(report, /^- 6 · Rotation · medium · defer · Real\. Unattended: deferred · x$/m, 'a triage row becomes one line');
	assert.match(report, /^\| DW-01 \| medium \| AI-5 \| Open from 1\.3 \|$/m);
	assert.doesNotMatch(report, /DW-02|DW-03/, 'only open entries from this epic');
	assert.match(report, /Totals: 2 unattended decisions; 1 open deferred entries; 1 stories in the epic\./);
});
