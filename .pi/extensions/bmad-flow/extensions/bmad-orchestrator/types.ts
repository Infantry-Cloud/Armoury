export type BmadPhase =
  | "discovery"
  | "planning"
  | "solutioning"
  | "implementation-setup"
  | "delivery"
  | "gates";

export interface BmadPaths {
  root: string;
  bmadDir: string;
  manifestPath: string;
  planningArtifactsDir: string;
  implementationArtifactsDir: string;
  teaArtifactsDir: string;
  designArtifactsDir: string;
  docsDir: string;
  sprintStatusPath: string;
  extensionStateDir: string;
  extensionStatePath: string;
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

export interface ArtifactInventory {
  planningFiles: string[];
  implementationFiles: string[];
  designFiles: string[];
  docsFiles: string[];
  teaFiles: string[];
  prdFiles: string[];
  uxFiles: string[];
  architectureFiles: string[];
  epicFiles: string[];
  storyFiles: string[];
  reviewFiles: string[];
  projectContextFiles: string[];
  wdsScenarioFiles: string[];
  wdsPageSpecFiles: string[];
  wdsStoryboardFiles: string[];
  wdsDeliveryFiles: string[];
  wdsDesignSystemFiles: string[];
  wdsProgressFiles: string[];
  teaTraceFiles: string[];
  teaReviewFiles: string[];
  teaNfrFiles: string[];
  teaAutomationFiles: string[];
}

export interface BmadProjectState {
  phase: BmadPhase;
  hasPlanningArtifacts: boolean;
  hasImplementationArtifacts: boolean;
  hasSprintStatus: boolean;
  hasWdsArtifacts: boolean;
  hasTeaArtifacts: boolean;
  inventory: ArtifactInventory;
  activeSprintStatusPath?: string;
  activeStoryLocation?: string;
  nextBacklogStory?: string;
  nextReadyStory?: string;
  activeStory?: string;
}

export interface StoryPacket {
  storyKey: string;
  mode: "lean" | "full";
  files: string[];
  notes: string[];
  uiRelevant: boolean;
  generatedAt: string;
}

export interface GatePlan {
  storyKey?: string;
  level: "lightweight" | "strong";
  reason: string;
  commands: string[];
  evidenceFiles: string[];
  generatedAt: string;
}

export interface ExtensionState {
  lastCommand?: string;
  activeStory?: string;
  packetMode?: "lean" | "full";
  updatedAt: string;
}
