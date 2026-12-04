// Shows the loop state and the next stage in the Pi status line.
import type { Ctx } from "./host.ts";
import type { LoopState, NextStep } from "./types.ts";

export function describeStep(step: NextStep): string {
  return step.kind === "run" ? `story ${step.story.id} ${step.stage}` : "none";
}

export function refreshBmadUi(ctx: Ctx, step: NextStep, loop: LoopState): void {
  if (!ctx.hasUI) return;
  ctx.ui.setStatus("bmad", `BMAD loop ${loop.active ? "on" : "off"} | next: ${describeStep(step)}`);
}

export function clearBmadUi(ctx: Ctx): void {
  if (ctx.hasUI) ctx.ui.setStatus("bmad", undefined);
}
