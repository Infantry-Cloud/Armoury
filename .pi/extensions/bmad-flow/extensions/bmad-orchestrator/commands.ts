// The slash commands: /bmad-status, /bmad-next, /bmad-loop and /bmad-stop.
import { detectBmadInstall, detectStoryStates, loadFlowConfig } from "./detector.ts";
import type { CommandCtx, Ctx, Pi } from "./host.ts";
import { launchStage, readLoopState, stopLoop } from "./loop.ts";
import { resolvePreset } from "./policy.ts";
import { decideNextStep } from "./router.ts";
import type { FlowConfig, NextStep } from "./types.ts";
import { describeStep, refreshBmadUi } from "./ui.ts";

/** The next step from the project files, or undefined (with a message) when the project cannot be read. */
export function readNextStep(cwd: string, ctx: Ctx): { step: NextStep; config: FlowConfig } | undefined {
  if (!detectBmadInstall(cwd).installed) {
    ctx.ui.notify("No BMAD installation found at _bmad/_config/manifest.yaml.", "warning");
    return undefined;
  }
  try {
    const config = loadFlowConfig(cwd);
    return { step: decideNextStep(detectStoryStates(cwd, config), config), config };
  } catch (error) {
    ctx.ui.notify(`BMAD loop: ${error instanceof Error ? error.message : String(error)}`, "error");
    return undefined;
  }
}

function describePlan(cwd: string, step: NextStep): string[] {
  if (step.kind === "stop") return [`Next: none. ${step.reason}`];
  const preset = resolvePreset(cwd, step.stage);
  return [
    `Next: story ${step.story.id} (${step.story.key}), stage ${step.stage}.`,
    `Why: ${step.reason}`,
    `Model: ${preset.model}, thinking ${preset.thinking}.`,
    `Kickoff: ${step.prompt.split("\n")[0]}`,
  ];
}

export function registerBmadCommands(pi: Pi, cwd: string): void {
  pi.registerCommand("bmad-status", {
    description: "Show the BMAD modules, the loop state and the next stage",
    handler: async (_args, ctx) => {
      const install = detectBmadInstall(cwd);
      const loop = readLoopState(cwd);
      ctx.ui.notify(`BMAD installed: ${install.installed ? "yes" : "no"}. Modules: ${install.modules.join(", ") || "none"}.`, "info");
      ctx.ui.notify(
        loop.active ? `Loop: on (story ${loop.storyKey}, stage ${loop.stage}, launch ${loop.launches}).` : "Loop: off.",
        "info",
      );
      const next = readNextStep(cwd, ctx);
      if (!next) return;
      for (const line of describePlan(cwd, next.step)) ctx.ui.notify(line, "info");
      refreshBmadUi(ctx, next.step, loop);
    },
  });

  pi.registerCommand("bmad-next", {
    description: "Show the next stage, its model and its kickoff message; start nothing",
    handler: async (_args, ctx) => {
      const next = readNextStep(cwd, ctx);
      if (!next) return;
      for (const line of describePlan(cwd, next.step)) ctx.ui.notify(line, "info");
      refreshBmadUi(ctx, next.step, readLoopState(cwd));
    },
  });

  pi.registerCommand("bmad-loop", {
    description: "Run the next story stage in a new session, then continue with each following stage",
    handler: async (_args, ctx: CommandCtx) => {
      const next = readNextStep(cwd, ctx);
      if (!next) return;
      const { step, config } = next;
      if (step.kind === "stop") {
        refreshBmadUi(ctx, step, stopLoop(cwd));
        ctx.ui.notify(`BMAD loop stopped. ${step.reason}`, "info");
        return;
      }

      const prior = readLoopState(cwd);
      const priorEpic = prior.storyKey?.match(/^(\d+)-/)?.[1];
      if (config.stopAtEpicEnd && prior.active && priorEpic && priorEpic !== step.story.epic) {
        refreshBmadUi(ctx, step, stopLoop(cwd));
        ctx.ui.notify(`BMAD loop stopped: epic ${priorEpic} is complete. Move main (jj-vcs.md "Epic end"), then run /bmad-loop for epic ${step.story.epic}.`, "info");
        return;
      }
      const launches = prior.storyKey === step.story.key ? prior.launches + 1 : 1;
      if (launches > config.maxLaunchesPerStory) {
        refreshBmadUi(ctx, step, stopLoop(cwd));
        ctx.ui.notify(
          `BMAD loop stopped: story ${step.story.id} had ${config.maxLaunchesPerStory} stage sessions. Examine ${step.story.specPath}, then run /bmad-loop.`,
          "warning",
        );
        return;
      }
      await launchStage(ctx, cwd, step, launches);
    },
  });

  pi.registerCommand("bmad-stop", {
    description: "Stop the BMAD loop after the current stage; the current session continues",
    handler: async (_args, ctx) => {
      const loop = stopLoop(cwd);
      const next = readNextStep(cwd, ctx);
      if (next) refreshBmadUi(ctx, next.step, loop);
      ctx.ui.notify(`BMAD loop stopped. Next would be: ${next ? describeStep(next.step) : "unknown"}.`, "info");
    },
  });
}
