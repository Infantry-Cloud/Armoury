import { existsSync } from "node:fs";
import { join } from "node:path";
import { collectMarkdownFiles, collectYamlFiles } from "./files.js";
import { loadSprintStatus, resolveSprintStatusPath, resolveStoryLocation } from "./sprint.js";
import type { ArtifactInventory, BmadInstallState, BmadPaths, BmadPhase, BmadProjectState } from "./types.js";

function matches(files: string[], pattern: RegExp): string[] {
  return files.filter((file) => pattern.test(file.toLowerCase()));
}

function unique(files: string[]): string[] {
  return Array.from(new Set(files)).sort();
}

function collectStructuredFiles(dirPath: string): string[] {
  return unique([...collectMarkdownFiles(dirPath), ...collectYamlFiles(dirPath)]);
}

function detectStoryFiles(storyLocationFiles: string[]): string[] {
  return storyLocationFiles.filter((file) => {
    const lower = file.toLowerCase();
    const base = lower.split("/").pop() ?? lower;
    if (!base.endsWith(".md")) return false;
    if (["readme.md", "index.md", "deferred-work.md"].includes(base)) return false;
    if (/(checklist|traceability|report|spec-|specification|validation)/.test(base)) return false;
    return /^(story-.*|\d+-\d+-.*|rb\d+-\d+-.*)\.md$/.test(base);
  });
}

function detectEpicFiles(planningFiles: string[]): string[] {
  const canonical = planningFiles.filter((file) => file.toLowerCase().endsWith("/epics.md"));
  if (canonical.length > 0) return canonical;

  return planningFiles.filter((file) => {
    const lower = file.toLowerCase();
    const base = lower.split("/").pop() ?? lower;
    return /(^|.*-)epics\.md$/.test(base) || /^epic-.*\.md$/.test(base);
  });
}

function detectInventory(paths: BmadPaths): ArtifactInventory {
  const resolvedSprintStatusPath = resolveSprintStatusPath(paths.sprintStatusPath);
  const sprint = loadSprintStatus(resolvedSprintStatusPath);
  const storyLocationDir = resolveStoryLocation(resolvedSprintStatusPath, sprint);
  const planningFiles = collectMarkdownFiles(paths.planningArtifactsDir);
  const implementationFiles = collectMarkdownFiles(paths.implementationArtifactsDir);
  const storyLocationFiles = collectMarkdownFiles(storyLocationDir);
  const designFiles = collectStructuredFiles(paths.designArtifactsDir);
  const docsFiles = collectStructuredFiles(paths.docsDir);
  const teaFiles = unique([
    ...collectStructuredFiles(paths.teaArtifactsDir),
    ...collectStructuredFiles(join(paths.root, "test-artifacts")),
  ]);
  const allContextFiles = unique([
    ...planningFiles,
    ...implementationFiles,
    ...storyLocationFiles,
    ...designFiles,
    ...docsFiles,
    ...teaFiles,
  ]);

  const wdsScenarioFiles = matches(allContextFiles, /\/c-ux-scenarios\//);
  const wdsPageSpecFiles = matches(
    allContextFiles,
    /\/c-ux-scenarios\/.*(specifications\.md|page-spec|page-specification|\/frontend\/.*\.md)/,
  );
  const wdsStoryboardFiles = matches(allContextFiles, /storyboard/);
  const wdsDeliveryFiles = matches(allContextFiles, /(design-deliver(y|ies)|\/deliveries\/|dd-\d+)/);
  const wdsDesignSystemFiles = matches(allContextFiles, /\/d-design-system\//);
  const wdsProgressFiles = matches(allContextFiles, /\/_progress\/00-design-log\.md$|scenario-tracking\.ya?ml|validation-report\.md/);
  const teaTraceFiles = matches(allContextFiles, /traceability|gate-decision/);
  const teaReviewFiles = matches(allContextFiles, /test-review/);
  const teaNfrFiles = matches(allContextFiles, /nfr-assessment|nfr-report/);
  const teaAutomationFiles = matches(allContextFiles, /automation-summary|atdd-checklist/);

  return {
    planningFiles,
    implementationFiles,
    designFiles,
    docsFiles,
    teaFiles,
    prdFiles: matches(allContextFiles, /(^|\/)(prd|.*prd.*)\.md$/),
    uxFiles: matches(
      allContextFiles,
      /(ux|wds-|wireframe|storyboard|page-spec|page-specification|design-delivery|scenario)/,
    ),
    architectureFiles: matches(allContextFiles, /architecture|adr/),
    epicFiles: detectEpicFiles(planningFiles),
    storyFiles: detectStoryFiles(storyLocationFiles),
    reviewFiles: matches(allContextFiles, /review|retrospective|readiness-report|validation-report/),
    projectContextFiles: matches(allContextFiles, /project-context/),
    wdsScenarioFiles,
    wdsPageSpecFiles,
    wdsStoryboardFiles,
    wdsDeliveryFiles,
    wdsDesignSystemFiles,
    wdsProgressFiles,
    teaTraceFiles,
    teaReviewFiles,
    teaNfrFiles,
    teaAutomationFiles,
  };
}

function detectPhase(inventory: ArtifactInventory, hasSprintStatus: boolean): BmadPhase {
  if (inventory.prdFiles.length === 0 && inventory.uxFiles.length === 0 && inventory.architectureFiles.length === 0) {
    return "discovery";
  }

  if ((inventory.prdFiles.length > 0 || inventory.uxFiles.length > 0) && inventory.architectureFiles.length === 0) {
    return "planning";
  }

  if ((inventory.architectureFiles.length > 0 || inventory.epicFiles.length > 0) && !hasSprintStatus) {
    return "solutioning";
  }

  if (hasSprintStatus && inventory.storyFiles.length === 0) {
    return "implementation-setup";
  }

  return "delivery";
}

export function getBmadPaths(cwd: string): BmadPaths {
  const root = cwd;
  const bmadDir = join(root, "_bmad");
  const planningArtifactsDir = join(root, "_bmad-output", "planning-artifacts");
  const implementationArtifactsDir = join(root, "_bmad-output", "implementation-artifacts");

  return {
    root,
    bmadDir,
    manifestPath: join(bmadDir, "_config", "manifest.yaml"),
    planningArtifactsDir,
    implementationArtifactsDir,
    teaArtifactsDir: join(root, "_bmad-output", "test-artifacts"),
    designArtifactsDir: join(root, "design-artifacts"),
    docsDir: join(root, "docs"),
    sprintStatusPath: join(implementationArtifactsDir, "sprint-status.yaml"),
    extensionStateDir: join(root, ".pi", "bmad"),
    extensionStatePath: join(root, ".pi", "bmad", "state.json"),
  };
}

export function detectBmadInstall(cwd: string): BmadInstallState {
  const paths = getBmadPaths(cwd);
  const installed = existsSync(paths.manifestPath);
  const knownModules = ["core", "bmm", "cis", "wds", "tea", "bmb"];
  const modules = knownModules.filter((moduleId) => existsSync(join(paths.bmadDir, moduleId)));
  return { installed, modules, paths };
}

export function detectBmadProjectState(cwd: string): BmadProjectState {
  const install = detectBmadInstall(cwd);
  const inventory = detectInventory(install.paths);
  const hasPlanningArtifacts = inventory.planningFiles.length > 0;
  const hasImplementationArtifacts = inventory.implementationFiles.length > 0;
  const resolvedSprintStatusPath = resolveSprintStatusPath(install.paths.sprintStatusPath);
  const hasSprintStatus = existsSync(resolvedSprintStatusPath);
  const phase = detectPhase(inventory, hasSprintStatus);
  const hasWdsArtifacts =
    inventory.wdsScenarioFiles.length > 0 ||
    inventory.wdsPageSpecFiles.length > 0 ||
    inventory.wdsDeliveryFiles.length > 0 ||
    inventory.wdsDesignSystemFiles.length > 0;
  const hasTeaArtifacts =
    inventory.teaFiles.length > 0 ||
    inventory.teaTraceFiles.length > 0 ||
    inventory.teaReviewFiles.length > 0 ||
    inventory.teaNfrFiles.length > 0;

  const sprint = hasSprintStatus ? loadSprintStatus(resolvedSprintStatusPath) : undefined;
  const nextBacklogStory = sprint?.storyOrder.find((story) => sprint.developmentStatus[story] === "backlog");
  const nextReadyStory = sprint?.storyOrder.find((story) => sprint.developmentStatus[story] === "ready-for-dev");
  const activeStory = sprint?.storyOrder.find((story) => sprint.developmentStatus[story] === "in-progress");
  const activeStoryLocation = sprint ? resolveStoryLocation(resolvedSprintStatusPath, sprint) : undefined;

  return {
    phase,
    hasPlanningArtifacts,
    hasImplementationArtifacts,
    hasSprintStatus,
    hasWdsArtifacts,
    hasTeaArtifacts,
    inventory,
    activeSprintStatusPath: hasSprintStatus ? resolvedSprintStatusPath : undefined,
    activeStoryLocation,
    nextBacklogStory,
    nextReadyStory,
    activeStory,
  };
}
