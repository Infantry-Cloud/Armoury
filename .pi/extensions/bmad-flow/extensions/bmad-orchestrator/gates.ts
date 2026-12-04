import type { BmadProjectState } from "./types.js";

export interface GateDecision {
  level: "lightweight" | "strong";
  reason: string;
  commands: string[];
  evidenceFiles: string[];
}

function unique<T>(values: T[]): T[] {
  return Array.from(new Set(values));
}

export function decideGate(state: BmadProjectState, hasTeaModule: boolean): GateDecision {
  const story = state.activeStory ?? state.nextReadyStory ?? "";
  const storyLower = story.toLowerCase();
  const risky = /(auth|payment|migration|security|infra|public-api|billing|permissions)/.test(storyLower);
  const nfrSensitive = /(security|payment|public-api|latency|performance|scale|compliance|audit)/.test(storyLower);
  const uiHeavy = state.inventory.wdsPageSpecFiles.length > 0 && /(dashboard|checkout|profile|form|modal|screen|page|ui|ux)/.test(storyLower);
  const evidenceFiles = [
    ...state.inventory.teaReviewFiles,
    ...state.inventory.teaTraceFiles,
    ...state.inventory.teaNfrFiles,
  ].slice(0, 6);

  if (!hasTeaModule) {
    return {
      level: risky ? "strong" : "lightweight",
      reason: risky
        ? "Story appears high risk, but TEA is not installed. Fall back to code review only."
        : "Routine scope and no TEA module installed.",
      commands: [`bmad-code-review ${story}`.trim()],
      evidenceFiles,
    };
  }

  if (risky || nfrSensitive) {
    return {
      level: "strong",
      reason: nfrSensitive
        ? "Story is risk-sensitive and should go through TEA review, traceability, and NFR assessment."
        : "Story appears high risk and should go through TEA review and traceability.",
      commands: unique(
        [
          `bmad-code-review ${story}`.trim(),
          "bmad-testarch-test-review",
          "bmad-testarch-trace",
          nfrSensitive ? "bmad-testarch-nfr" : "",
        ].filter(Boolean),
      ),
      evidenceFiles,
    };
  }

  if (uiHeavy) {
    return {
      level: "lightweight",
      reason: "UI-heavy story. Use TEA test review plus traceability to keep UX flows covered.",
      commands: unique([`bmad-code-review ${story}`.trim(), "bmad-testarch-test-review", "bmad-testarch-trace"]),
      evidenceFiles,
    };
  }

  return {
    level: "lightweight",
    reason: "Routine scope; standard review plus TEA test review is sufficient.",
    commands: unique([`bmad-code-review ${story}`.trim(), "bmad-testarch-test-review"]),
    evidenceFiles,
  };
}
