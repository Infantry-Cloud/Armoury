import type { ExtensionAPI } from "@mariozechner/pi-coding-agent";
import { detectBmadInstall, detectBmadProjectState } from "./detector.js";
import { registerBmadCommands } from "./commands.js";
import { decideNextAction } from "./router.js";
import { applyPreset, presetForWorkflowInput } from "./policy.js";
import { registerBmadTool } from "./tool.js";
import { clearBmadUi, refreshBmadUi } from "./ui.js";
import { registerWorktreeTool } from "./worktree.js";

type BmadSessionSnapshot = {
  event?: string;
  storyKey?: string;
  packetMode?: string;
  gateLevel?: string;
  nextCommand?: string;
};

function routeIntent(text: string): string | undefined {
  const normalized = text.trim().toLowerCase();
  if (!normalized || normalized.startsWith("/")) return undefined;

  if (/^(what('?s| is) next|what should i do next|bmad next)$/.test(normalized)) return "/bmad-next";
  if (/^(start (the )?next story|start next|begin next story|pick up the next story)$/.test(normalized)) return "/bmad-start";
  if (/^(review this( story)?|review current story|run review)$/.test(normalized)) return "/bmad-review";
  if (/^(gate this( story)?|run gate|quality gate this)$/.test(normalized)) return "/bmad-gate";
  if (/^(what phase are we in|current phase|bmad phase)$/.test(normalized)) return "/bmad-phase";

  return undefined;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function latestBmadSnapshot(entries: unknown[]): BmadSessionSnapshot | undefined {
  for (let i = entries.length - 1; i >= 0; i -= 1) {
    const entry = entries[i];
    if (!isRecord(entry)) continue;
    if (entry.type !== "custom" || entry.customType !== "bmad-state") continue;
    const data = entry.data;
    if (!isRecord(data)) continue;

    return {
      event: typeof data.event === "string" ? data.event : undefined,
      storyKey: typeof data.storyKey === "string" ? data.storyKey : undefined,
      packetMode: typeof data.packetMode === "string" ? data.packetMode : undefined,
      gateLevel: typeof data.gateLevel === "string" ? data.gateLevel : undefined,
      nextCommand: typeof data.nextCommand === "string" ? data.nextCommand : undefined,
    };
  }

  return undefined;
}

export default function bmadOrchestrator(pi: ExtensionAPI): void {
  const cwd = process.cwd();
  registerBmadCommands(pi, cwd);
  registerBmadTool(pi, cwd);
  registerWorktreeTool(pi, cwd);

  pi.on("input", async (event, ctx) => {
    if (event.source === "extension") return { action: "continue" };

    const command = routeIntent(event.text);
    if (command) {
      const preset = presetForWorkflowInput(command);
      if (preset) {
        await applyPreset(pi, ctx, cwd, preset);
      }
      pi.sendUserMessage(command, { source: "extension" });
      return { action: "handled" };
    }

    const workflowPreset = presetForWorkflowInput(event.text);
    if (workflowPreset) {
      await applyPreset(pi, ctx, cwd, workflowPreset);
    }

    return { action: "continue" };
  });

  pi.on("session_start", async (_event, ctx) => {
    const install = detectBmadInstall(cwd);
    if (!install.installed) {
      clearBmadUi(ctx);
      ctx.ui.notify("pi-bmad-flow loaded. BMAD install not detected in this project.", "warning");
      return;
    }

    const modules = install.modules.length > 0 ? install.modules.join(", ") : "none";
    const state = detectBmadProjectState(cwd);
    const next = decideNextAction(state);
    refreshBmadUi(ctx, state, next, {
      model: ctx.model ? `${ctx.model.provider}/${ctx.model.id}` : undefined,
      thinking: pi.getThinkingLevel(),
    });
    ctx.ui.notify(`pi-bmad-flow ready. BMAD modules: ${modules}`, "info");
  });

  pi.on("agent_end", async (_event, ctx) => {
    const install = detectBmadInstall(cwd);
    if (!install.installed) return;
    const state = detectBmadProjectState(cwd);
    const next = decideNextAction(state);
    refreshBmadUi(ctx, state, next, {
      model: ctx.model ? `${ctx.model.provider}/${ctx.model.id}` : undefined,
      thinking: pi.getThinkingLevel(),
    });
  });

  pi.on("session_before_compact", async (event, ctx) => {
    const install = detectBmadInstall(cwd);
    if (!install.installed) return undefined;

    const state = detectBmadProjectState(cwd);
    const next = decideNextAction(state);
    const snapshot = latestBmadSnapshot(ctx.sessionManager.getBranch() as unknown[]);

    const summaryParts = [
      `BMAD phase: ${state.phase}.`,
      `Planning artifacts: PRD ${state.inventory.prdFiles.length}, UX ${state.inventory.uxFiles.length}, Architecture ${state.inventory.architectureFiles.length}, Epics ${state.inventory.epicFiles.length}.`,
      `Delivery state: active story ${state.activeStory ?? "none"}, ready story ${state.nextReadyStory ?? "none"}.`,
      `Recommended next action: ${next.command} (${next.summary}).`,
    ];

    if (snapshot?.storyKey) {
      summaryParts.push(`Latest BMAD session event: ${snapshot.event ?? "unknown"} for story ${snapshot.storyKey}.`);
    }
    if (snapshot?.packetMode) {
      summaryParts.push(`Current packet mode: ${snapshot.packetMode}.`);
    }
    if (snapshot?.gateLevel) {
      summaryParts.push(`Latest gate level: ${snapshot.gateLevel}.`);
    }

    return {
      compaction: {
        summary: summaryParts.join(" "),
        firstKeptEntryId: event.preparation.firstKeptEntryId,
        tokensBefore: event.preparation.tokensBefore,
        details: {
          bmad: {
            phase: state.phase,
            activeStory: state.activeStory,
            nextReadyStory: state.nextReadyStory,
            nextCommand: next.command,
            snapshot,
          },
        },
      },
    };
  });
}
