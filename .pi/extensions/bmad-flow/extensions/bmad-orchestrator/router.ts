import type { BmadProjectState } from "./types.js";

export interface NextAction {
  summary: string;
  command: string;
  reason: string;
}

export function decideNextAction(state: BmadProjectState): NextAction {
  if (state.inventory.prdFiles.length === 0) {
    return {
      summary: "PRD is missing.",
      command: "bmad-create-prd",
      reason: "Requirements need to exist before architecture, stories, or implementation can stay coherent.",
    };
  }

  if (state.inventory.uxFiles.length === 0) {
    return {
      summary: "UX and WDS artifacts are missing.",
      command: "bmad-create-ux-design",
      reason: "Create UX direction before story breakdown so UI and flow decisions are explicit.",
    };
  }

  if (state.inventory.architectureFiles.length === 0) {
    return {
      summary: "Architecture is missing.",
      command: "bmad-create-architecture",
      reason: "Technical decisions should be fixed before implementation planning.",
    };
  }

  if (state.inventory.epicFiles.length === 0) {
    return {
      summary: "Epic and story breakdown is missing.",
      command: "bmad-create-epics-and-stories",
      reason: "Implementation should execute from approved stories, not raw planning docs.",
    };
  }

  if (!state.hasSprintStatus) {
    return {
      summary: "Sprint tracking is not initialized.",
      command: "bmad-sprint-planning",
      reason: "Generate sprint-status.yaml before story execution.",
    };
  }

  if (!state.activeStoryLocation) {
    return {
      summary: "Sprint tracking exists, but story_location is missing or could not be resolved.",
      command: "bmad-sprint-planning",
      reason: "The active story directory should come from sprint-status.yaml before story execution starts.",
    };
  }

  if (state.activeStory) {
    return {
      summary: `Story ${state.activeStory} is already in progress.`,
      command: "bmad-dev-story",
      reason: "Continue current implementation thread before starting new work.",
    };
  }

  if (state.nextReadyStory) {
    return {
      summary: `Story ${state.nextReadyStory} is ready to start.`,
      command: "/bmad-start",
      reason: "Use orchestrator start flow to create isolated story execution.",
    };
  }

  if (state.nextBacklogStory) {
    return {
      summary: `Backlog story ${state.nextBacklogStory} is next in queue.`,
      command: "bmad-create-story",
      reason: "Prepare the next story file before development starts.",
    };
  }

  return {
    summary: "No backlog or ready stories were found.",
    command: "bmad-correct-course",
    reason: "Re-plan or add stories before continuing.",
  };
}
