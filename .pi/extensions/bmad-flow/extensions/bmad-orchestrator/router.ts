// Decides the next stage of the story lifecycle (_bmad/custom/story-lifecycle.md) from the story states.
import type { FlowConfig, NextStep, Stage, StoryState } from "./types.ts";

const LIFECYCLE = "_bmad/custom/story-lifecycle.md";

function stageFor(story: StoryState): { stage: Stage; reason: string } | { stop: string } {
  switch (story.specStatus) {
    case undefined:
    case "draft":
      // A normal story plans and builds in one Build session; a high-risk story stops after the plan for ATDD.
      return story.highRisk
        ? { stage: "plan", reason: "High-risk story without an approved plan." }
        : { stage: "build", reason: "Story without an approved plan; Build plans it, then implements it." };
    case "ready-for-dev":
      return story.highRisk && !story.atddDone
        ? { stage: "atdd", reason: "High-risk story: the acceptance tests come before the code." }
        : { stage: "build", reason: "The plan is approved." };
    case "in-progress":
    case "in-review":
      return { stage: "build", reason: `The spec status is ${story.specStatus}; Build resumes.` };
    case "done":
      return story.highRisk && story.codeReview !== "passed"
        ? { stage: "review", reason: "High-risk story: Code Review runs in a new session with the review model." }
        : { stage: "close", reason: "Build and review are complete; the story needs its push, CI result and status." };
    default:
      return { stop: `Story ${story.id} has the unknown spec status '${story.specStatus}' in ${story.specPath}.` };
  }
}

/** The kickoff line that tells every workflow to take the recommended option instead of waiting. */
export const UNATTENDED = `Unattended run: follow ${LIFECYCLE} ("Unattended loop"): Daniel is asleep, so take the recommended option at every checkpoint, menu and question.`;

function promptFor(story: StoryState, stage: Stage, config: FlowConfig): string {
  const label = `BMAD loop, story ${story.id} (${story.key}), stage ${stage}.${config.unattended ? ` ${UNATTENDED}` : ""}`;
  const approval = config.unattended ? "approve the plan under the unattended rule" : "Daniel approves the plan";
  switch (stage) {
    case "plan":
      return `/skill:bmad-build Story ${story.id} (${story.key}) from sprint-status.yaml. ${label} This story is high risk (${LIFECYCLE}): ${approval}, then stop. The loop runs ATDD next.`;
    case "atdd":
      return `/skill:bmad-testarch-atdd ${story.specPath} ${label} Stop when the failing acceptance tests are written. The loop resumes Build next.`;
    case "build": {
      const target = story.specStatus === undefined ? `Story ${story.id} (${story.key}) from sprint-status.yaml.` : story.specPath;
      const next = story.highRisk ? "Code Review" : "the close stage";
      return `/skill:bmad-build ${target} ${label} Do not push and do not close the story. The loop runs ${next} next.`;
    }
    case "review":
      return `/skill:bmad-code-review ${story.specPath} ${label} Record the verdict in the spec frontmatter as code_review: 'passed' or code_review: 'changes-requested'. Do not push and do not close the story. The loop runs the close stage next.`;
    case "close":
      // NOTE: the push rules live in the BMAD guidance, not here; this prompt only points to them.
      return [
        `${label} Close the story.`,
        `Read ${LIFECYCLE} (step 5 and "Epic end") and _bmad/custom/jj-vcs.md ("Pushing") completely, then follow them:`,
        "1. Run `mise run check` on the final patch and read the result. Confirm that the `mise run dev` deployment serves the final patch, then run `mise run e2e` against it (story-lifecycle.md \"Dev environment\"). If `localhost:8080/readyz` does not answer 200, stop and report it.",
        "2. Push the story as those rules say.",
        "3. Read the `ci-gate` result for the pushed commit through the GitHub Actions MCP. Wait until the run is complete.",
        `4. When \`ci-gate\` is green, set the story to \`done\` in sprint-status.yaml and in Linear, with its activity note (_bmad/custom/linear-workflow.md). Record the CI run in ${story.specPath}.`,
        "5. Run `mise run clean`, so that only the latest build stays on the disk.",
        "6. If this was the last open story of its epic, do the epic end steps.",
        "If a check or `ci-gate` fails, fix the defect or stop and report it. Never mark the story done on a red result.",
      ].join("\n");
  }
}

export function decideNextStep(stories: StoryState[], config: FlowConfig): NextStep {
  if (stories.length === 0) {
    return { kind: "stop", reason: "No sprint status with stories was found. Run bmad-sprint-planning first." };
  }
  const story = stories.find((candidate) => candidate.sprintStatus !== "done");
  if (!story) return { kind: "stop", reason: "Every story in sprint-status.yaml is done." };

  const decision = stageFor(story);
  if ("stop" in decision) return { kind: "stop", reason: decision.stop };
  return { kind: "run", story, stage: decision.stage, reason: decision.reason, prompt: promptFor(story, decision.stage, config) };
}
