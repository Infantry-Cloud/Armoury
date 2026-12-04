import { StringEnum } from "@mariozechner/pi-ai";
import type { ExtensionAPI } from "@mariozechner/pi-coding-agent";
import { Type } from "@sinclair/typebox";
import { detectBmadInstall, detectBmadProjectState } from "./detector.js";
import { decideGate } from "./gates.js";
import { buildStoryPacket, selectPacketMode } from "./packets.js";
import { decideNextAction } from "./router.js";

export function registerBmadTool(pi: ExtensionAPI, cwd: string): void {
  pi.registerTool({
    name: "bmad_orchestrator",
    label: "BMAD Orchestrator",
    description: "Inspect BMAD project state and compute next action, story packet, or gate plan from project artifacts.",
    promptSnippet: "Inspect BMAD artifact state and compute the next action, story packet, or gate path without making the model rescan the filesystem.",
    promptGuidelines: [
      "Use this tool when the user asks what BMAD phase the project is in, what to do next, what packet a story needs, or which review and gate workflows should run.",
    ],
    parameters: Type.Object({
      action: StringEnum(["state", "next", "packet", "gate"] as const),
      storyKey: Type.Optional(Type.String({ description: "Optional story key for packet generation." })),
    }),
    async execute(_toolCallId, params) {
      const install = detectBmadInstall(cwd);
      if (!install.installed) {
        return {
          content: [{ type: "text", text: "BMAD is not installed in this project." }],
          details: { installed: false },
        };
      }

      const state = detectBmadProjectState(cwd);

      if (params.action === "state") {
        return {
          content: [
            {
              type: "text",
              text: `Phase ${state.phase}. Active story: ${state.activeStory ?? "none"}. Ready story: ${state.nextReadyStory ?? "none"}.`,
            },
          ],
          details: { installed: true, state },
        };
      }

      if (params.action === "next") {
        const next = decideNextAction(state);
        return {
          content: [{ type: "text", text: `${next.command}: ${next.summary}` }],
          details: { installed: true, next, state },
        };
      }

      if (params.action === "packet") {
        const storyKey = params.storyKey ?? state.activeStory ?? state.nextReadyStory;
        if (!storyKey) {
          return {
            content: [{ type: "text", text: "No active or ready story was found for packet generation." }],
            details: { installed: true, state },
          };
        }

        const mode = selectPacketMode(state);
        const packet = buildStoryPacket(state, storyKey, mode);
        return {
          content: [{ type: "text", text: `Packet ${packet.mode} for ${storyKey} with ${packet.files.length} files.` }],
          details: { installed: true, packet, state },
        };
      }

      const storyKey = params.storyKey ?? state.activeStory ?? state.nextReadyStory;
      const gate = decideGate(state, install.modules.includes("tea"));
      return {
        content: [{ type: "text", text: `Gate ${gate.level} for ${storyKey ?? "current scope"}.` }],
        details: { installed: true, storyKey, gate, state },
      };
    },
  });
}
