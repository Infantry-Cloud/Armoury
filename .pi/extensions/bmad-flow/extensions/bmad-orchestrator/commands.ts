import type { ExtensionAPI } from "@mariozechner/pi-coding-agent";
import { detectBmadInstall, detectBmadProjectState } from "./detector.js";
import { decideGate } from "./gates.js";
import { buildStoryPacket, packetHint, selectPacketMode } from "./packets.js";
import { applyPreset, presetForNextCommand } from "./policy.js";
import { decideNextAction } from "./router.js";
import { updateStoryStatus } from "./sprint.js";
import type { GatePlan, StoryPacket } from "./types.js";
import { refreshBmadUi } from "./ui.js";

function now(): string {
  return new Date().toISOString();
}

function appendBmadState(
  pi: ExtensionAPI,
  payload: {
    event: "status" | "next" | "story-start" | "review" | "gate";
    storyKey?: string;
    packetMode?: "lean" | "full";
    nextCommand?: string;
    gateLevel?: "lightweight" | "strong";
    files?: string[];
  },
): void {
  pi.appendEntry("bmad-state", {
    ...payload,
    generatedAt: now(),
  });
}

function formatPacketLaunchMessage(story: string, packet: StoryPacket): string {
  const lines = [
    `You are now in the dedicated story session for ${story}.`,
    "",
    `Start implementation with packet mode: ${packet.mode}`,
    ...packet.notes.map((note) => `- ${note}`),
  ];

  if (packet.files.length > 0) {
    lines.push("", "Load these files first:");
    lines.push(...packet.files.map((file) => `- ${file}`));
  }

  lines.push("", `Then run the BMAD delivery workflow for ${story} and keep this session focused on that story only.`);
  return lines.join("\n");
}

function currentModelLabel(ctx: { model?: { provider: string; id: string } }): string | undefined {
  if (!ctx.model) return undefined;
  return `${ctx.model.provider}/${ctx.model.id}`;
}

function formatGateMessage(plan: GatePlan): string {
  const lines = [
    `Gate level: ${plan.level}`,
    `Reason: ${plan.reason}`,
    "",
    "Run these workflows in order:",
    ...plan.commands.map((command, index) => `${index + 1}. ${command}`),
  ];

  if (plan.evidenceFiles.length > 0) {
    lines.push("", "Available TEA evidence:");
    lines.push(...plan.evidenceFiles.map((file) => `- ${file}`));
  }

  return lines.join("\n");
}

export function registerBmadCommands(pi: ExtensionAPI, cwd: string): void {
  pi.registerCommand("bmad-status", {
    description: "Show BMAD install, phase, and story queue status",
    handler: async (_args, ctx) => {
      await applyPreset(pi, ctx, cwd, "routing");
      const install = detectBmadInstall(cwd);
      const state = detectBmadProjectState(cwd);
      const next = decideNextAction(state);
      const moduleText = install.modules.length > 0 ? install.modules.join(", ") : "none";
      const planningSummary = `PRD ${state.inventory.prdFiles.length}, UX ${state.inventory.uxFiles.length}, Architecture ${state.inventory.architectureFiles.length}, Epics ${state.inventory.epicFiles.length}`;
      const deliverySummary = `Stories ${state.inventory.storyFiles.length}, Reviews ${state.inventory.reviewFiles.length}, Sprint ${state.hasSprintStatus ? "yes" : "no"}`;
      const designSummary = `WDS scenarios ${state.inventory.wdsScenarioFiles.length}, page specs ${state.inventory.wdsPageSpecFiles.length}, deliveries ${state.inventory.wdsDeliveryFiles.length}`;
      const teaSummary = `TEA reviews ${state.inventory.teaReviewFiles.length}, trace ${state.inventory.teaTraceFiles.length}, NFR ${state.inventory.teaNfrFiles.length}`;

      ctx.ui.notify(`BMAD installed: ${install.installed ? "yes" : "no"}`, "info");
      ctx.ui.notify(`Modules: ${moduleText}`, "info");
      ctx.ui.notify(`Phase: ${state.phase}`, "info");
      ctx.ui.notify(`Planning: ${planningSummary}`, "info");
      ctx.ui.notify(`Delivery: ${deliverySummary}`, "info");
      ctx.ui.notify(`Design: ${designSummary}`, "info");
      ctx.ui.notify(`TEA: ${teaSummary}`, "info");
      if (state.activeSprintStatusPath) {
        ctx.ui.notify(`Status file: ${state.activeSprintStatusPath}`, "info");
      }
      if (state.activeStoryLocation) {
        ctx.ui.notify(`Story location: ${state.activeStoryLocation}`, "info");
      }
      if (state.inventory.epicFiles.length > 0) {
        ctx.ui.notify(`Epic file: ${state.inventory.epicFiles[0]}`, "info");
      }
      ctx.ui.notify(`Next: ${next.command} - ${next.summary}`, "info");

      refreshBmadUi(ctx, state, next, {
        preset: "routing",
        model: currentModelLabel(ctx),
        thinking: pi.getThinkingLevel(),
      });
      appendBmadState(pi, { event: "status", nextCommand: next.command });
    },
  });

  pi.registerCommand("bmad-phase", {
    description: "Show current workflow phase and recommended route",
    handler: async (_args, ctx) => {
      await applyPreset(pi, ctx, cwd, "routing");
      const state = detectBmadProjectState(cwd);
      const next = decideNextAction(state);
      ctx.ui.notify(`Current phase: ${state.phase}`, "info");
      ctx.ui.notify(
        `Artifacts: PRD ${state.inventory.prdFiles.length}, UX ${state.inventory.uxFiles.length}, Architecture ${state.inventory.architectureFiles.length}, Epics ${state.inventory.epicFiles.length}, Stories ${state.inventory.storyFiles.length}`,
        "info",
      );
      if (state.activeSprintStatusPath) {
        ctx.ui.notify(`Status file: ${state.activeSprintStatusPath}`, "info");
      }
      if (state.activeStoryLocation) {
        ctx.ui.notify(`Story location: ${state.activeStoryLocation}`, "info");
      }
      ctx.ui.notify(`Recommended: ${next.command} (${next.reason})`, "info");
      refreshBmadUi(ctx, state, next, {
        preset: "routing",
        model: currentModelLabel(ctx),
        thinking: pi.getThinkingLevel(),
      });
      appendBmadState(pi, { event: "status", nextCommand: next.command });
    },
  });

  pi.registerCommand("bmad-next", {
    description: "Determine next action from BMAD artifacts",
    handler: async (_args, ctx) => {
      await applyPreset(pi, ctx, cwd, "routing");
      const install = detectBmadInstall(cwd);
      if (!install.installed) {
        ctx.ui.notify("No BMAD installation detected at _bmad/_config/manifest.yaml", "warning");
        return;
      }

      const state = detectBmadProjectState(cwd);
      const next = decideNextAction(state);
      ctx.ui.notify(next.summary, "info");
      ctx.ui.notify(`Recommended command: ${next.command}`, "info");
      refreshBmadUi(ctx, state, next, {
        preset: "routing",
        model: currentModelLabel(ctx),
        thinking: pi.getThinkingLevel(),
      });
      appendBmadState(pi, { event: "next", nextCommand: next.command });

      if (!ctx.hasUI) return;
      const shouldLaunch = await ctx.ui.confirm("Launch recommended workflow?", next.command);
      if (shouldLaunch) {
        await applyPreset(pi, ctx, cwd, presetForNextCommand(next.command));
        pi.sendUserMessage(next.command, { source: "extension" });
      }
    },
  });

  pi.registerCommand("bmad-start", {
    description: "Start the next ready story in a dedicated story session with lean/full packet selection",
    handler: async (_args, ctx) => {
      const install = detectBmadInstall(cwd);
      const state = detectBmadProjectState(cwd);

      if (!install.installed || !state.hasSprintStatus) {
        ctx.ui.notify("BMAD sprint status not found. Run bmad-sprint-planning first.", "warning");
        return;
      }

      const story = state.nextReadyStory;
      if (!story) {
        ctx.ui.notify("No ready-for-dev story found. Run bmad-create-story first.", "warning");
        return;
      }

      const mode = selectPacketMode(state);
      await applyPreset(pi, ctx, cwd, mode === "full" ? "story-start-full" : "story-start-lean");
      const packet = buildStoryPacket(state, story, mode);
      const statusUpdated = updateStoryStatus(install.paths.sprintStatusPath, story, "in-progress");
      if (!statusUpdated) {
        ctx.ui.notify(`Could not update sprint status for ${story}.`, "warning");
      }

      const originLeafId = ctx.sessionManager.getLeafId();
      if (originLeafId) {
        pi.setLabel(originLeafId, `handoff:${story}`);
      }

      await ctx.waitForIdle();
      const sessionResult = await ctx.newSession({
        parentSession: ctx.sessionManager.getSessionFile(),
      });
      if (sessionResult.cancelled) {
        ctx.ui.notify("Story session creation was cancelled.", "warning");
        return;
      }

      pi.setSessionName(`Story ${story}`);
      appendBmadState(pi, {
        event: "story-start",
        storyKey: story,
        packetMode: mode,
        files: packet.files,
      });

      ctx.ui.notify(`Opened story session for ${story}`, "info");
      ctx.ui.notify(packetHint(mode), "info");
      if (packet.uiRelevant) {
        ctx.ui.notify("WDS artifacts were added because this appears to be a UI-facing story.", "info");
      }

      const refreshedState = detectBmadProjectState(cwd);
      const refreshedNext = decideNextAction(refreshedState);
      refreshBmadUi(ctx, refreshedState, refreshedNext, {
        preset: mode === "full" ? "story-start-full" : "story-start-lean",
        model: currentModelLabel(ctx),
        thinking: pi.getThinkingLevel(),
      });
      pi.sendUserMessage(formatPacketLaunchMessage(story, packet), { source: "extension" });
    },
  });

  pi.registerCommand("bmad-review", {
    description: "Run review workflow for active story",
    handler: async (_args, ctx) => {
      await applyPreset(pi, ctx, cwd, "review");
      const state = detectBmadProjectState(cwd);
      const story = state.activeStory ?? state.nextReadyStory;
      if (!story) {
        ctx.ui.notify("No active or ready story found to review.", "warning");
        return;
      }

      ctx.ui.notify(`Running review for ${story}`, "info");
      appendBmadState(pi, { event: "review", storyKey: story });
      refreshBmadUi(ctx, state, decideNextAction(state), {
        preset: "review",
        model: currentModelLabel(ctx),
        thinking: pi.getThinkingLevel(),
      });
      pi.sendUserMessage(`bmad-code-review ${story}`, { source: "extension" });
    },
  });

  pi.registerCommand("bmad-gate", {
    description: "Run lightweight or TEA quality gate based on risk",
    handler: async (_args, ctx) => {
      const install = detectBmadInstall(cwd);
      const state = detectBmadProjectState(cwd);
      const story = state.activeStory ?? state.nextReadyStory;
      if (!story) {
        ctx.ui.notify("No active or ready story found to gate.", "warning");
        return;
      }
      const decision = decideGate(state, install.modules.includes("tea"));
      await applyPreset(pi, ctx, cwd, decision.level === "strong" ? "gate-strong" : "gate-light");
      const plan: GatePlan = {
        storyKey: story,
        level: decision.level,
        reason: decision.reason,
        commands: decision.commands,
        evidenceFiles: decision.evidenceFiles,
        generatedAt: now(),
      };
      ctx.ui.notify(`Gate: ${decision.level}`, "info");
      ctx.ui.notify(decision.reason, "info");
      ctx.ui.notify(`Commands: ${decision.commands.length}`, "info");
      if (decision.evidenceFiles.length > 0) {
        ctx.ui.notify(`Evidence files: ${decision.evidenceFiles.length}`, "info");
      }
      appendBmadState(pi, { event: "gate", storyKey: story, gateLevel: decision.level });
      refreshBmadUi(ctx, state, decideNextAction(state), {
        preset: decision.level === "strong" ? "gate-strong" : "gate-light",
        model: currentModelLabel(ctx),
        thinking: pi.getThinkingLevel(),
      });
      pi.sendUserMessage(formatGateMessage(plan), { source: "extension" });
    },
  });
}
