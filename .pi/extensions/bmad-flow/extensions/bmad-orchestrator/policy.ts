import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { ExtensionAPI, ExtensionContext, ThinkingLevel } from "@mariozechner/pi-coding-agent";

export type BmadPresetName =
  | "routing"
  | "story-prep"
  | "story-dev"
  | "story-start-lean"
  | "story-start-full"
  | "review"
  | "gate-light"
  | "gate-strong";

type ModelTier = "fast" | "balanced" | "strong";

interface AvailableModel {
  provider: string;
  id: string;
  name?: string;
}

interface PresetConfig {
  model?: string;
  tier?: ModelTier;
  thinking: ThinkingLevel;
}

interface ModelPolicyConfig {
  tiers?: Partial<Record<ModelTier, string[]>>;
  presets?: Partial<Record<BmadPresetName, Partial<PresetConfig>>>;
}

const DEFAULT_TIERS: Record<ModelTier, string[]> = {
  fast: ["openai-codex/gpt-5.4-mini", "openai-codex/*mini*"],
  balanced: ["openai-codex/gpt-5.4", "openai-codex/*gpt-5.4*", "openai-codex/*codex*"],
  strong: ["openai-codex/gpt-5.4", "openai-codex/*gpt-5.4*", "openai-codex/*codex*"],
};

const DEFAULT_PRESETS: Record<BmadPresetName, PresetConfig> = {
  routing: { model: "openai-codex/gpt-5.4-mini", thinking: "minimal" },
  "story-prep": { model: "openai-codex/gpt-5.4", thinking: "low" },
  "story-dev": { model: "openai-codex/gpt-5.4", thinking: "high" },
  "story-start-lean": { model: "openai-codex/gpt-5.4", thinking: "medium" },
  "story-start-full": { model: "openai-codex/gpt-5.4", thinking: "high" },
  review: { model: "openai-codex/gpt-5.4", thinking: "low" },
  "gate-light": { model: "openai-codex/gpt-5.4", thinking: "low" },
  "gate-strong": { model: "openai-codex/gpt-5.4", thinking: "medium" },
};

function loadPolicyConfig(cwd: string): ModelPolicyConfig | undefined {
  const configPath = join(cwd, ".pi", "bmad", "model-policy.json");
  if (!existsSync(configPath)) return undefined;

  try {
    return JSON.parse(readFileSync(configPath, "utf8")) as ModelPolicyConfig;
  } catch {
    return undefined;
  }
}

function escapeRegex(value: string): string {
  return value.replace(/[|\\{}()[\]^$+?.]/g, "\\$&");
}

function matchesPattern(value: string, pattern: string): boolean {
  const regex = new RegExp(`^${escapeRegex(pattern.toLowerCase()).replace(/\*/g, ".*")}$`);
  return regex.test(value.toLowerCase());
}

function modelKey(model: AvailableModel): string {
  return `${model.provider}/${model.id}`.toLowerCase();
}

function resolvePresetConfig(cwd: string, preset: BmadPresetName): { config: PresetConfig; tierPatterns?: string[] } {
  const loaded = loadPolicyConfig(cwd);
  const base = DEFAULT_PRESETS[preset];
  const override = loaded?.presets?.[preset];
  const config: PresetConfig = {
    model: override?.model ?? base.model,
    tier: override?.tier ?? base.tier,
    thinking: override?.thinking ?? base.thinking,
  };

  const tierPatterns = config.tier ? loaded?.tiers?.[config.tier] ?? DEFAULT_TIERS[config.tier] : undefined;
  return { config, tierPatterns };
}

async function selectModel(
  ctx: ExtensionContext,
  explicitModel: string | undefined,
  tierPatterns: string[] | undefined,
): Promise<AvailableModel | undefined> {
  const available = (await ctx.modelRegistry.getAvailable()) as AvailableModel[];
  const current = ctx.model as AvailableModel | undefined;

  if (explicitModel) {
    const found = available.find((candidate) => modelKey(candidate) === explicitModel.toLowerCase());
    if (found) return found;
  }

  if (tierPatterns) {
    if (current) {
      const currentKey = modelKey(current);
      if (tierPatterns.some((pattern) => matchesPattern(currentKey, pattern))) return current;
    }

    for (const pattern of tierPatterns) {
      const found = available.find((candidate) => matchesPattern(modelKey(candidate), pattern));
      if (found) return found;
    }
  }

  return current ?? available[0];
}

export async function applyPreset(pi: ExtensionAPI, ctx: ExtensionContext, cwd: string, preset: BmadPresetName): Promise<void> {
  const { config, tierPatterns } = resolvePresetConfig(cwd, preset);
  const selectedModel = await selectModel(ctx, config.model, tierPatterns);

  if (selectedModel) {
    const current = ctx.model as AvailableModel | undefined;
    const currentKey = current ? modelKey(current) : undefined;
    const selectedKey = modelKey(selectedModel);
    if (currentKey !== selectedKey) {
      const changed = await pi.setModel(selectedModel);
      if (changed) {
        ctx.ui.notify(`BMAD preset ${preset}: model ${selectedModel.provider}/${selectedModel.id}`, "info");
      }
    }
  }

  if (pi.getThinkingLevel() !== config.thinking) {
    pi.setThinkingLevel(config.thinking);
    ctx.ui.notify(`BMAD preset ${preset}: thinking ${config.thinking}`, "info");
  }
}

export function presetForNextCommand(command: string): BmadPresetName {
  if (command === "/bmad-start") return "story-start-lean";
  if (command === "bmad-create-story") return "story-prep";
  if (command === "bmad-dev-story") return "story-dev";
  if (command === "bmad-create-prd" || command === "bmad-create-architecture") return "story-start-full";
  return "routing";
}

export function presetForWorkflowInput(text: string): BmadPresetName | undefined {
  const normalized = text.trim().toLowerCase();
  if (!normalized) return undefined;

  if (normalized === "/bmad-status" || normalized === "/bmad-next" || normalized === "/bmad-phase") return "routing";
  if (normalized === "/bmad-review") return "review";
  if (normalized === "/bmad-gate") return "gate-light";
  if (normalized === "/bmad-start") return "story-start-lean";
  if (/^bmad-create-story\b/.test(normalized)) return "story-prep";
  if (/^bmad-dev-story\b/.test(normalized)) return "story-dev";
  if (/^bmad-create-prd\b/.test(normalized)) return "story-start-full";
  if (/^bmad-create-architecture\b/.test(normalized)) return "story-start-full";
  if (/^bmad-create-epics-and-stories\b/.test(normalized)) return "story-prep";
  if (/^bmad-create-ux-design\b/.test(normalized)) return "story-prep";
  if (/^bmad-code-review\b/.test(normalized)) return "review";
  if (/^bmad-testarch-(test-review|trace)\b/.test(normalized)) return "gate-light";
  if (/^bmad-testarch-nfr\b/.test(normalized)) return "gate-strong";

  return undefined;
}
