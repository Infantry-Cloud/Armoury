/**
 * readiness-enforce — refuses agent writes to paths the project rules forbid (AR loop L2), and
 * warns after a write that leaves a source file above 300 lines (R7, the edit-time side of check/lob).
 * The rules live in .pi/readiness.rules.json and are read on each call, so a rule change needs
 * no Pi restart. bash and humans are not intercepted: `check/lob` and `check/api` stay the gate.
 *
 * .pi/readiness.rules.json:
 *   { "rules": [{ "id": "R1", "pattern": "(^|/)(utils|helpers|common)/", "reason": "..." }] }
 */
import { readFileSync, realpathSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";

type Rule = { id: string; pattern: RegExp; reason: string };

// NOTE: keep these equal to WARN_LINES, MAX_LINES and the source extensions in mise-tasks/check/lob.
const WARN_LINES = 300;
const MAX_LINES = 500;
const SOURCE = /\.(rs|ts|js|mjs|cjs|svelte|sh|py|css|proto|tpl)$/;

// Lowercased: some provider extensions present built-in tools as `Edit`/`Write`.
const toolOf = (e: any): string => String(e?.toolName ?? e?.tool ?? "").toLowerCase();
const inputOf = (e: any): any => e?.input ?? e?.args ?? {};

/** The real path, also when the last folders do not exist yet. */
function canonical(path: string): string {
  try {
    return realpathSync(path);
  } catch {
    const parent = dirname(path);
    return parent === path ? path : join(canonical(parent), basename(path));
  }
}

export function resolveToolPath(cwd: string, raw: unknown): string {
  let path = String(raw ?? "");
  if (path.startsWith("@")) path = path.slice(1);
  if (path === "~" || path.startsWith("~/")) path = join(homedir(), path.slice(1));
  return canonical(isAbsolute(path) ? path : resolve(cwd, path));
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

export function loadRules(cwd: string): Rule[] {
  try {
    const raw = JSON.parse(readFileSync(join(cwd, ".pi/readiness.rules.json"), "utf8"));
    return (raw.rules ?? []).map((r: any) => ({ id: String(r.id), pattern: new RegExp(r.pattern), reason: String(r.reason) }));
  } catch {
    return [];
  }
}

/** Paths a write, edit or apply_patch call would change. */
export function targetPaths(tool: string, input: any): string[] {
  if (tool === "write" || tool === "edit") return [String(input?.path ?? input?.file_path ?? "")];
  if (tool === "apply_patch") return patchPaths(input);
  return [];
}

/** Repository-relative paths that one write, edit or apply_patch call targets; paths outside are dropped. */
function repoPaths(tool: string, input: any, cwd: string): string[] {
  let root = cwd;
  try {
    root = realpathSync(cwd);
  } catch {
    // keep cwd
  }
  return targetPaths(tool, input)
    .filter(Boolean)
    .map((raw) => relative(root, resolveToolPath(cwd, raw)).split(sep).join("/"))
    .filter((path) => !path.startsWith("../"));
}

/** The refusal for one tool call, or undefined when every target is allowed. */
export function verdict(event: any, cwd: string): { block: true; reason: string } | undefined {
  const rules = loadRules(cwd);
  for (const path of repoPaths(toolOf(event), inputOf(event), cwd)) {
    const rule = rules.find((r) => r.pattern.test(path));
    if (rule) return { block: true, reason: `Readiness rule ${rule.id}: ${path} is refused. ${rule.reason} (docs/agent-readiness.md)` };
  }
  return undefined;
}

/** One R7 warning for each written source file above WARN_LINES. */
export function sizeWarnings(event: any, cwd: string): string[] {
  const warnings: string[] = [];
  for (const path of repoPaths(toolOf(event), inputOf(event), cwd)) {
    if (!SOURCE.test(path)) continue;
    let text: string;
    try {
      text = readFileSync(join(cwd, path), "utf8");
    } catch {
      continue;
    }
    const lines = text.split("\n").length - (text.endsWith("\n") ? 1 : 0);
    if (lines > WARN_LINES) {
      const state = lines > MAX_LINES ? `check/lob fails above ${MAX_LINES}` : `check/lob fails above ${MAX_LINES}, so split it now`;
      warnings.push(`Readiness rule R7: ${path} has ${lines} lines; ${state}. Split it at a natural boundary, never into part2/misc (AGENTS.md "Locality of Behaviour").`);
    }
  }
  return warnings;
}

export default function (pi: any) {
  pi.on("tool_call", (event: any, ctx: any) => {
    const outcome = verdict(event, ctx?.cwd ?? pi.cwd ?? ".");
    if (outcome && ctx?.hasUI) ctx.ui.notify(outcome.reason, "warning");
    return outcome;
  });
  pi.on("tool_result", (event: any, ctx: any) => {
    if (event?.isError) return undefined;
    const warnings = sizeWarnings(event, ctx?.cwd ?? pi.cwd ?? ".");
    if (warnings.length === 0) return undefined;
    const content = [...(event.content ?? []), { type: "text", text: warnings.join("\n") }];
    return { content, structuredContent: event.structuredContent };
  });
}
