// Shared types for the BMAD stage loop.

export type Stage = "plan" | "atdd" | "build" | "review" | "close";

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
}

export interface StoryState {
  key: string;
  id: string;
  sprintStatus: string;
  /** Project-relative path of the Build spec, whether or not the file exists. */
  specPath: string;
  specStatus?: string;
  highRisk: boolean;
  atddDone: boolean;
  codeReview?: string;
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
  updatedAt: string;
}
