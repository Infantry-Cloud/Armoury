/**
 * Project readiness starter: block configured write/edit paths only.
 * AR builds any lint feedback and context integration for the project's chosen runtime.
 * The shared contract edit guard lives separately in contract-guard.ts.
 *
 * .pi/readiness.rules.json:
 *   { "blockPaths": ["(^|/)(utils|helpers)/"] }
 *
 * Uses pi 1.4 event.toolName/event.input, with the older event.tool/event.args fallback.
 */
import { readFileSync } from "node:fs";

function loadRules(pi: any): any {
  try {
    return JSON.parse(readFileSync(`${pi.cwd ?? "."}/.pi/readiness.rules.json`, "utf8"));
  } catch {
    return {};
  }
}

export default function (pi: any) {
  const rules = loadRules(pi);
  const blockPaths: RegExp[] = (rules.blockPaths ?? []).map((p: string) => new RegExp(p));

  if (blockPaths.length) {
    pi.on("tool_call", (event: any) => {
      const tool = event?.toolName ?? event?.tool ?? "";
      if (tool !== "write" && tool !== "edit") return undefined;
      const path = String((event?.input ?? event?.args ?? {}).path ?? "");
      if (blockPaths.some((r) => r.test(path)))
        return { block: true, reason: `Blocked by readiness rules (${path}). See docs/agent-readiness.md.` };
      return undefined;
    });
  }
}
