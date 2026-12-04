import type { ExtensionContext, ThinkingLevel } from "@mariozechner/pi-coding-agent";
import type { BmadProjectState } from "./types.js";
import type { NextAction } from "./router.js";

interface BmadUiMeta {
  preset?: string;
  model?: string;
  thinking?: ThinkingLevel;
}

export function refreshBmadUi(ctx: ExtensionContext, state: BmadProjectState, next: NextAction, meta?: BmadUiMeta): void {
  const activeStory = state.activeStory ?? state.nextReadyStory ?? "none";
  const modelLine = meta?.model ? ` | ${meta.model}` : "";
  const presetLine = meta?.preset ? ` | ${meta.preset}` : "";
  const thinkingLine = meta?.thinking ? ` | ${meta.thinking}` : "";

  ctx.ui.setStatus("bmad", `BMAD ${state.phase} | story ${activeStory}${presetLine}${thinkingLine}`);
  ctx.ui.setWidget("bmad", [
    `Phase: ${state.phase}`,
    `Active: ${state.activeStory ?? "none"}`,
    `Ready: ${state.nextReadyStory ?? "none"}`,
    `Next: ${next.command} — ${next.summary}`,
    `Preset: ${meta?.preset ?? "default"}${thinkingLine}${modelLine}`,
  ]);
}

export function clearBmadUi(ctx: ExtensionContext): void {
  ctx.ui.setStatus("bmad", undefined);
  ctx.ui.setWidget("bmad", undefined);
}
