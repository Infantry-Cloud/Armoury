// Shared types for the BMAD stage loop.

/** `trace` runs one time at each epic end, for the last story of the epic. */
export type Stage = "plan" | "atdd" | "build" | "review" | "test-review" | "close" | "trace";

export interface BmadPaths {
  root: string;
  bmadDir: string;
  manifestPath: string;
  implementationArtifactsDir: string;
  teaArtifactsDir: string;
  sprintStatusPath: string;
  flowConfigPath: string;
  loopStatePath: string;
}

export interface BmadInstallState {
  installed: boolean;
  modules: string[];
  paths: BmadPaths;
}

export interface SprintStatus {
  storyOrder: string[];
  developmentStatus: Record<string, string>;
  storyLocation?: string;
}

export interface FlowConfig {
  /** Story IDs such as "1.3" that take the high-risk path of story-lifecycle.md. */
  highRiskStories: string[];
  maxLaunchesPerStory: number;
  /** Daniel's standing approval: every checkpoint takes the recommended option (story-lifecycle.md). */
  unattended: boolean;
  /** Continue messages to one stage session before the loop stops. */
  maxNudgesPerStage: number;
  /** Stop when the next story belongs to another epic. */
  stopAtEpicEnd: boolean;
}

export interface StoryState {
  key: string;
  id: string;
  epic: string;
  sprintStatus: string;
  /** Project-relative path of the Build spec, whether or not the file exists. */
  specPath: string;
  specStatus?: string;
  /** The spec `title`, for example "Story 1.9: Banned-pattern guards". */
  title?: string;
  highRisk: boolean;
  atddDone: boolean;
  codeReview?: string;
  testReview?: string;
}

export interface EpicState {
  epic: string;
  /** The `epic-<n>` value of sprint-status.yaml, for example `in-progress` or `done`. */
  status?: string;
  /** Project-relative path of the epic trace report, whether or not the file exists. */
  tracePath: string;
  traced: boolean;
}

export type NextStep =
  | { kind: "run"; story: StoryState; stage: Stage; prompt: string; reason: string }
  | { kind: "stop"; reason: string };

export interface LoopState {
  active: boolean;
  storyKey?: string;
  stage?: Stage;
  /** Session that runs the stage; only that session may advance the loop. */
  sessionFile?: string;
  kickoffPending?: boolean;
  launches: number;
  nudges?: number;
  /** The fallback model that runs the stage after a request on the stage model failed. */
  fallbackModel?: string;
  /** When the current stage session was started (ISO time). */
  startedAt?: string;
  /** A working session that starts the loop when its own task is complete (`/bmad-loop after`). */
  handoffSessionFile?: string;
  /** The armed session called the ready tool; the loop starts when its turn ends. */
  handoffReady?: boolean;
  updatedAt: string;
}
