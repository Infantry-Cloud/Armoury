import { existsSync, readFileSync } from "node:fs";
import type { BmadProjectState, StoryPacket } from "./types.js";

const HIGH_RISK_TOKENS = ["auth", "payment", "migration", "security", "infra", "api", "billing", "permissions"];
const UI_TOKENS = ["ui", "ux", "page", "screen", "dashboard", "form", "modal", "checkout", "profile", "onboarding", "button"];
const STOP_WORDS = new Set([
  "the",
  "and",
  "for",
  "with",
  "from",
  "into",
  "user",
  "story",
  "epic",
  "page",
  "screen",
  "flow",
  "this",
  "that",
]);

function tokenize(value: string): string[] {
  return value
    .toLowerCase()
    .split(/[^a-z0-9]+/)
    .filter((token) => token.length >= 3 && !STOP_WORDS.has(token));
}

function uniqueTokens(tokens: string[]): string[] {
  return Array.from(new Set(tokens));
}

function overlapCount(left: string[], right: string[]): number {
  const rightSet = new Set(right);
  return left.filter((token) => rightSet.has(token)).length;
}

function resolveStoryFile(state: BmadProjectState, storyKey: string): string | undefined {
  return state.inventory.storyFiles.find((file) => file.toLowerCase().includes(storyKey.toLowerCase()));
}

function storyContextTokens(state: BmadProjectState, storyKey: string): string[] {
  const tokens = tokenize(storyKey);
  const storyFile = resolveStoryFile(state, storyKey);
  if (storyFile && existsSync(storyFile)) {
    const content = readFileSync(storyFile, "utf8");
    tokens.push(...tokenize(content));
  }
  return uniqueTokens(tokens);
}

function isUiRelevant(state: BmadProjectState, storyKey: string, tokens: string[]): boolean {
  if (state.inventory.wdsPageSpecFiles.length === 0 && state.inventory.wdsDeliveryFiles.length === 0) {
    return false;
  }

  if (tokens.some((token) => UI_TOKENS.includes(token))) {
    return true;
  }

  const fileMatches = [...state.inventory.wdsPageSpecFiles, ...state.inventory.wdsDeliveryFiles].some((file) => {
    const fileTokenSet = tokenize(file);
    return overlapCount(tokens, fileTokenSet) > 0;
  });

  return fileMatches;
}

function scoreFile(state: BmadProjectState, storyKey: string, storyTokens: string[], file: string, mode: "lean" | "full"): number {
  let score = overlapCount(storyTokens, tokenize(file)) * 8;

  if (file.toLowerCase().includes(storyKey.toLowerCase())) score += 120;
  if (state.inventory.projectContextFiles.includes(file)) score += 60;
  if (state.inventory.architectureFiles.includes(file)) score += 55;
  if (state.inventory.wdsDeliveryFiles.includes(file)) score += 70;
  if (state.inventory.wdsPageSpecFiles.includes(file)) score += 60;
  if (state.inventory.wdsScenarioFiles.includes(file)) score += 35;
  if (state.inventory.wdsDesignSystemFiles.includes(file)) score += 25;
  if (state.inventory.prdFiles.includes(file)) score += 20;
  if (state.inventory.reviewFiles.includes(file)) score += 15;

  if (mode === "full") {
    if (state.inventory.teaTraceFiles.includes(file)) score += 25;
    if (state.inventory.teaReviewFiles.includes(file)) score += 20;
    if (state.inventory.teaNfrFiles.includes(file)) score += 15;
  }

  return score;
}

export function selectPacketMode(state: BmadProjectState): "lean" | "full" {
  if (!state.hasImplementationArtifacts) return "full";
  if (!state.nextReadyStory) return "full";
  if (state.inventory.projectContextFiles.length === 0) return "full";

  const key = state.nextReadyStory.toLowerCase();
  if (HIGH_RISK_TOKENS.some((token) => key.includes(token))) return "full";

  return "lean";
}

export function packetHint(mode: "lean" | "full"): string {
  if (mode === "full") {
    return "Use full packet mode: include deeper architecture and prior-story intelligence.";
  }
  return "Use lean packet mode: include current story, ACs, and minimal architecture context.";
}

function rankPacketFiles(state: BmadProjectState, storyKey: string, mode: "lean" | "full"): string[] {
  const storyTokens = storyContextTokens(state, storyKey);
  const storyMatch = resolveStoryFile(state, storyKey);
  const uiRelevant = isUiRelevant(state, storyKey, storyTokens);
  const baseCandidates = [
    ...state.inventory.projectContextFiles,
    ...state.inventory.architectureFiles,
    ...state.inventory.prdFiles,
    ...state.inventory.reviewFiles,
  ];
  const wdsCandidates = uiRelevant
    ? [
        ...state.inventory.wdsDeliveryFiles,
        ...state.inventory.wdsPageSpecFiles,
        ...state.inventory.wdsScenarioFiles,
        ...state.inventory.wdsDesignSystemFiles,
      ]
    : [];
  const teaCandidates = [...state.inventory.teaReviewFiles, ...state.inventory.teaTraceFiles, ...state.inventory.teaNfrFiles];
  const ranked = [...baseCandidates, ...wdsCandidates, ...teaCandidates]
    .filter((file, index, self) => self.indexOf(file) === index)
    .map((file) => ({
      file,
      score: scoreFile(state, storyKey, storyTokens, file, mode),
    }))
    .filter((entry) => entry.score > 0)
    .sort((left, right) => right.score - left.score)
    .map((entry) => entry.file);

  return storyMatch ? [storyMatch, ...ranked.filter((file) => file !== storyMatch)] : ranked;
}

export function buildStoryPacket(state: BmadProjectState, storyKey: string, mode: "lean" | "full"): StoryPacket {
  const rankedFiles = rankPacketFiles(state, storyKey, mode);
  const storyTokens = storyContextTokens(state, storyKey);
  const uiRelevant = isUiRelevant(state, storyKey, storyTokens);
  const files = mode === "lean" ? rankedFiles.slice(0, uiRelevant ? 6 : 4) : rankedFiles.slice(0, uiRelevant ? 12 : 10);
  const notes: string[] = [];

  if (uiRelevant) {
    notes.push("This story appears UI-facing. Include WDS deliveries, page specs, and design-system references.");
  }
  if (state.inventory.projectContextFiles.length > 0) {
    notes.push("Respect project-context conventions before changing architecture or naming patterns.");
  }
  if (mode === "full" && state.inventory.teaReviewFiles.length > 0) {
    notes.push("Prior TEA review artifacts are available and should inform implementation and regression avoidance.");
  }
  if (mode === "full") {
    notes.push("Full packet selected because the story is risky, early-stage, or missing stable project context.");
  } else {
    notes.push("Lean packet selected to minimize tokens while preserving local story fidelity.");
  }

  return {
    storyKey,
    mode,
    files,
    notes,
    uiRelevant,
    generatedAt: new Date().toISOString(),
  };
}
