/**
 * contract-guard — shared-owned Pi extension shipped by bmad-customisations (sync.sh always
 * installs it; each project keeps its own readiness-enforce.ts separately).
 *
 * Refuses write/edit/apply_patch calls that change an approved spec's Acceptance Contract or
 * Contract Approval (incl. Locked Tests), or change a locked ATDD test beyond removing skip
 * markers. The decision is made by the validator's `guard` command, so the rules live in one
 * place. Only the user can lift it, for one spec, with `/contract-unlock <spec>`
 * (`/contract-lock` re-locks). bash, other tools and humans are not intercepted, so
 * validation and CI remain the real gate.
 *
 * Event shapes verified against upstream pi 1.4 (`event.toolName`, `event.input`,
 * `pi.exec`, `ctx.cwd`); the older `e.tool`/`e.args` shape is read as a fallback.
 */
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, isAbsolute, join, resolve } from "node:path";

const VALIDATOR = "_bmad/custom/scripts/validate_story_contract.py";

// Lowercased: some provider extensions present built-in tools as `Edit`/`Write`.
const toolOf = (e: any): string => String(e?.toolName ?? e?.tool ?? "").toLowerCase();
const inputOf = (e: any): any => e?.input ?? e?.args ?? {};

function canonical(path: string): string {
  try {
    return realpathSync(path);
  } catch {
    try {
      return join(realpathSync(dirname(path)), path.slice(dirname(path).length + 1));
    } catch {
      return path;
    }
  }
}

export function resolveToolPath(cwd: string, raw: unknown): string {
  let path = String(raw ?? "");
  if (path.startsWith("@")) path = path.slice(1);
  if (path === "~" || path.startsWith("~/")) path = join(homedir(), path.slice(1));
  return canonical(isAbsolute(path) ? path : resolve(cwd, path));
}

/** Content a write/edit would produce, or null when it cannot be computed exactly. */
export function proposedContent(tool: string, input: any, current: string | null): string | null {
  if (tool === "write") return typeof input?.content === "string" ? input.content : null;
  if (tool !== "edit" || current === null) return null;
  let edits: any[] | null = null;
  if (Array.isArray(input?.edits)) edits = input.edits;
  else if (typeof input?.oldText === "string") edits = [{ oldText: input.oldText, newText: input.newText }];
  if (!edits?.length) return null;
  // Exact, unique, non-overlapping matches against the original, as the edit tool requires.
  // The edit tool also fuzzy-matches; anything not exact is treated as unverifiable.
  const spans: { start: number; end: number; text: string }[] = [];
  for (const edit of edits) {
    if (typeof edit?.oldText !== "string" || !edit.oldText || typeof edit?.newText !== "string") return null;
    const start = current.indexOf(edit.oldText);
    if (start < 0 || current.includes(edit.oldText, start + 1)) return null;
    spans.push({ start, end: start + edit.oldText.length, text: edit.newText });
  }
  spans.sort((a, b) => a.start - b.start);
  for (let i = 1; i < spans.length; i++) if (spans[i].start < spans[i - 1].end) return null;
  let out = "";
  let pos = 0;
  for (const span of spans) {
    out += current.slice(pos, span.start) + span.text;
    pos = span.end;
  }
  return out + current.slice(pos);
}

function findValidator(start: string): string | null {
  for (let dir = dirname(start); ; dir = dirname(dir)) {
    const candidate = join(dir, VALIDATOR);
    if (existsSync(candidate)) return candidate;
    if (dirname(dir) === dir) return null;
  }
}

async function runGuard(pi: any, validator: string, target: string, proposed: string | null): Promise<any> {
  const args = [validator, "guard", target];
  let dir: string | undefined;
  if (proposed !== null) {
    dir = mkdtempSync(join(tmpdir(), "contract-guard-"));
    writeFileSync(join(dir, "proposed"), proposed);
    args.push("--proposed", join(dir, "proposed"));
  }
  try {
    const result = await pi.exec("python3", args, { timeout: 30_000 });
    if (result.code !== 0) throw new Error(result.stderr?.trim() || `guard exited ${result.code}`);
    return JSON.parse(result.stdout);
  } finally {
    if (dir) rmSync(dir, { recursive: true, force: true });
  }
}

export default function (pi: any) {
  const unlocked = new Set<string>();

  // USER-ONLY: slash commands are typed by the user; the agent cannot invoke them.
  pi.registerCommand?.("contract-unlock", {
    description: "Allow agent edits to one approved story contract and its locked tests",
    handler: async (args: string, ctx: any) => {
      const raw = String(args ?? "").trim();
      if (!raw) return ctx.ui?.notify?.("Usage: /contract-unlock <spec path>", "warning");
      const spec = resolveToolPath(ctx.cwd, raw);
      unlocked.add(spec);
      ctx.ui?.notify?.(`Contract unlocked for this session: ${spec}`, "warning");
    },
  });
  pi.registerCommand?.("contract-lock", {
    description: "Re-lock all story contracts unlocked in this session",
    handler: async (_args: string, ctx: any) => {
      unlocked.clear();
      ctx.ui?.notify?.("All story contracts locked", "info");
    },
  });

  pi.on("tool_call", async (event: any, ctx: any) => {
    const tool = toolOf(event);
    const input = inputOf(event);
    if (tool === "write" || tool === "edit") return check(tool, input, String(input?.path ?? ""), ctx);
    if (tool !== "apply_patch") return undefined;
    // A patch's result is not reproduced here, so protected targets fail closed (no proposal).
    for (const raw of patchPaths(input)) {
      const outcome = await check(tool, null, raw, ctx);
      if (outcome) return outcome;
    }
    return undefined;
  });

  async function check(tool: string, input: any, raw: string, ctx: any): Promise<any> {
    const target = resolveToolPath(ctx?.cwd ?? pi.cwd ?? ".", raw);
    const validator = findValidator(target);
    if (!validator) return undefined;
    let current: string | null = null;
    try {
      current = existsSync(target) ? readFileSync(target, "utf8") : null;
    } catch {
      current = null;
    }
    let verdict: any;
    try {
      const proposed = input === null ? null : proposedContent(tool, input, current);
      verdict = await runGuard(pi, validator, target, proposed);
    } catch (error) {
      // Fail closed for anything that looks like a contract; open for ordinary files.
      if (current?.includes("## Acceptance Contract"))
        return { block: true, reason: `Contract guard failed, edit refused: ${String(error)}` };
      ctx?.ui?.notify?.(`Contract guard unavailable: ${String(error)}`, "warning");
      return undefined;
    }
    if (verdict.allowed) return undefined;
    const specs: string[] = (verdict.specs ?? []).map(canonical);
    if (specs.length && specs.every((spec) => unlocked.has(spec))) return undefined;
    const reason =
      `Contract guard: ${raw} is protected (${verdict.reason}). Approved contracts and locked ` +
      "tests change only through Correct Course, a new Revision and reapproval. Ask the user to " +
      `run /contract-unlock ${specs.join(" ")} if this change is authorised.`;
    if (ctx?.hasUI) ctx.ui.notify(reason, "warning");
    return { block: true, reason };
  }
}

/** Every path an apply_patch call touches: structured `changes` or a unified/`***` patch. */
export function patchPaths(input: any): string[] {
  const paths = new Set<string>();
  for (const change of Array.isArray(input?.changes) ? input.changes : []) {
    if (typeof change?.path === "string") paths.add(change.path);
    if (typeof change?.movePath === "string") paths.add(change.movePath);
  }
  const patch = typeof input?.patch === "string" ? input.patch : "";
  for (const line of patch.split("\n")) {
    const match =
      line.match(/^(?:---|\+\+\+) (?:[ab]\/)?(.+?)\s*$/) ??
      line.match(/^\*\*\* (?:Add|Update|Delete) File: (.+?)\s*$/) ??
      line.match(/^\*\*\* Move to: (.+?)\s*$/);
    if (match && match[1] !== "/dev/null") paths.add(match[1]);
  }
  return [...paths];
}
