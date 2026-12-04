import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { resolve, join, relative, dirname } from "node:path";

const STORY_KEY_PATTERN = /^(?:\d+-\d+-|rb\d+-\d+-)/;

function parseArgs(argv) {
  const options = {
    projectDir: process.cwd(),
  };

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--project-dir" && argv[i + 1]) {
      options.projectDir = resolve(argv[i + 1]);
      i += 1;
    }
  }

  return options;
}

function walkFiles(root, matcher, out = []) {
  if (!existsSync(root)) return out;

  for (const entry of readdirSync(root, { withFileTypes: true })) {
    const fullPath = join(root, entry.name);
    if (entry.isDirectory()) {
      walkFiles(fullPath, matcher, out);
      continue;
    }

    if (matcher(fullPath)) out.push(fullPath);
  }

  return out.sort();
}

function collectStructuredFiles(root) {
  return walkFiles(root, (file) => /\.(md|ya?ml|json)$/i.test(file));
}

function matches(files, pattern) {
  return files.filter((file) => pattern.test(file.toLowerCase()));
}

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function resolveSprintStatusPath(path) {
  if (existsSync(path)) return path;

  const directory = dirname(path);
  for (const candidate of ["sprint-status.yaml", "story-status.yaml"]) {
    const candidatePath = resolve(directory, candidate);
    if (existsSync(candidatePath)) return candidatePath;
  }

  return path;
}

function parseSprintStatus(path) {
  const resolvedPath = resolveSprintStatusPath(path);
  if (!existsSync(resolvedPath)) {
    return { storyOrder: [], developmentStatus: {}, storyLocation: undefined };
  }

  const lines = readFileSync(resolvedPath, "utf8").split(/\r?\n/);
  const state = {
    storyOrder: [],
    developmentStatus: {},
    storyLocation: undefined,
  };

  let inDevelopmentStatus = false;
  for (const rawLine of lines) {
    const line = rawLine.trimEnd();
    if (!inDevelopmentStatus && !state.storyLocation) {
      const storyLocationMatch = line.match(/^story_location:\s*["']?(.+?)["']?\s*$/);
      if (storyLocationMatch) state.storyLocation = storyLocationMatch[1];
    }

    if (!inDevelopmentStatus) {
      if (line === "development_status:") inDevelopmentStatus = true;
      continue;
    }

    if (!line.startsWith("  ") && line.length > 0 && !line.startsWith("#")) break;
    const match = line.match(/^\s{2}([a-zA-Z0-9._-]+):\s*([a-zA-Z0-9._-]+)\s*$/);
    if (!match) continue;

    const key = match[1];
    const value = match[2];
    state.developmentStatus[key] = value;
    if (STORY_KEY_PATTERN.test(key)) state.storyOrder.push(key);
  }

  if (state.storyOrder.length === 0) {
    for (const key of Object.keys(state.developmentStatus)) {
      if (STORY_KEY_PATTERN.test(key)) state.storyOrder.push(key);
    }
  }

  return state;
}

function resolveStoryLocation(statusPath, sprint) {
  const fallbackDir = dirname(statusPath);
  const location = sprint.storyLocation?.trim();
  if (!location) return fallbackDir;
  if (location.startsWith("{")) return fallbackDir;
  if (location.startsWith("/")) return location;

  const relativeToStatusDir = resolve(dirname(statusPath), location);
  if (existsSync(relativeToStatusDir)) return relativeToStatusDir;

  const projectRoot = resolve(dirname(statusPath), "..", "..");
  const relativeToProjectRoot = resolve(projectRoot, location);
  if (existsSync(relativeToProjectRoot)) return relativeToProjectRoot;

  return relativeToStatusDir;
}

function detectStoryFiles(storyLocationFiles) {
  return storyLocationFiles.filter((file) => {
    const lower = file.toLowerCase();
    const base = lower.split("/").pop() ?? lower;
    if (!base.endsWith(".md")) return false;
    if (["readme.md", "index.md", "deferred-work.md"].includes(base)) return false;
    if (/(checklist|traceability|report|spec-|specification|validation)/.test(base)) return false;
    return /^(story-.*|\d+-\d+-.*|rb\d+-\d+-.*)\.md$/.test(base);
  });
}

function detectEpicFiles(planningFiles) {
  const canonical = planningFiles.filter((file) => file.toLowerCase().endsWith("/epics.md"));
  if (canonical.length > 0) return canonical;

  return planningFiles.filter((file) => {
    const lower = file.toLowerCase();
    const base = lower.split("/").pop() ?? lower;
    return /(^|.*-)epics\.md$/.test(base) || /^epic-.*\.md$/.test(base);
  });
}

function decideNextAction(inventory, sprintStatusExists, sprint, activeStoryLocation) {
  if (inventory.prdFiles.length === 0) return "bmad-create-prd";
  if (inventory.uxFiles.length === 0) return "bmad-create-ux-design";
  if (inventory.architectureFiles.length === 0) return "bmad-create-architecture";
  if (inventory.epicFiles.length === 0) return "bmad-create-epics-and-stories";
  if (!sprintStatusExists) return "bmad-sprint-planning";
  if (!activeStoryLocation) return "bmad-sprint-planning";

  const activeStory = sprint.storyOrder.find((story) => sprint.developmentStatus[story] === "in-progress");
  if (activeStory) return `bmad-dev-story ${activeStory}`;

  const nextReadyStory = sprint.storyOrder.find((story) => sprint.developmentStatus[story] === "ready-for-dev");
  if (nextReadyStory) return `/bmad-start (${nextReadyStory})`;

  const nextBacklogStory = sprint.storyOrder.find((story) => sprint.developmentStatus[story] === "backlog");
  if (nextBacklogStory) return `bmad-create-story (${nextBacklogStory})`;

  return "bmad-correct-course";
}

function getPackageSource(entry) {
  if (typeof entry === "string") return entry;
  if (entry && typeof entry === "object" && typeof entry.source === "string") return entry.source;
  return "";
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  const projectDir = resolve(options.projectDir);

  const paths = {
    projectDir,
    bmadDir: join(projectDir, "_bmad"),
    manifestPath: join(projectDir, "_bmad", "_config", "manifest.yaml"),
    planningDir: join(projectDir, "_bmad-output", "planning-artifacts"),
    implementationDir: join(projectDir, "_bmad-output", "implementation-artifacts"),
    testArtifactsDir: join(projectDir, "_bmad-output", "test-artifacts"),
    docsDir: join(projectDir, "docs"),
    designDir: join(projectDir, "design-artifacts"),
    settingsPath: join(projectDir, ".pi", "settings.json"),
    skillsDir: join(projectDir, ".pi", "skills"),
    sprintStatusPath: join(projectDir, "_bmad-output", "implementation-artifacts", "sprint-status.yaml"),
  };

  const settings = existsSync(paths.settingsPath) ? readJson(paths.settingsPath) : { packages: [] };
  const packageRefs = Array.isArray(settings.packages) ? settings.packages : [];
  const overlayEntry = packageRefs.find((entry) => getPackageSource(entry).includes("pi-bmad-flow"));
  const overlayInstalled = Boolean(overlayEntry);

  const skillNames = existsSync(paths.skillsDir)
    ? readdirSync(paths.skillsDir, { withFileTypes: true })
        .filter((entry) => entry.isDirectory())
        .map((entry) => entry.name)
        .sort()
    : [];

  const requiredSkills = [
    "bmad-create-prd",
    "bmad-create-ux-design",
    "bmad-create-architecture",
    "bmad-create-epics-and-stories",
    "bmad-sprint-planning",
    "bmad-create-story",
    "bmad-dev-story",
    "bmad-code-review",
    "bmad-testarch-test-review",
    "bmad-testarch-trace",
    "bmad-testarch-nfr",
  ];
  const missingSkills = requiredSkills.filter((skill) => !skillNames.includes(skill));

  const planningFiles = collectStructuredFiles(paths.planningDir);
  const implementationFiles = collectStructuredFiles(paths.implementationDir);
  const docsFiles = collectStructuredFiles(paths.docsDir);
  const designFiles = collectStructuredFiles(paths.designDir);
  const testFiles = collectStructuredFiles(paths.testArtifactsDir);
  const allContextFiles = [...planningFiles, ...implementationFiles, ...docsFiles, ...designFiles, ...testFiles];

  const resolvedSprintStatusPath = resolveSprintStatusPath(paths.sprintStatusPath);
  const sprint = parseSprintStatus(resolvedSprintStatusPath);
  const sprintStatusExists = existsSync(resolvedSprintStatusPath);
  const activeStoryLocation = sprintStatusExists ? resolveStoryLocation(resolvedSprintStatusPath, sprint) : undefined;
  const activeStoryFiles = activeStoryLocation ? collectStructuredFiles(activeStoryLocation) : [];

  const inventory = {
    prdFiles: matches(allContextFiles, /(^|\/)(prd|.*prd.*)\.md$/),
    uxFiles: matches(allContextFiles, /(ux|wds-|wireframe|storyboard|page-spec|page-specification|design-delivery|scenario)/),
    architectureFiles: matches(allContextFiles, /architecture|adr/),
    epicFiles: detectEpicFiles(planningFiles),
    storyFiles: detectStoryFiles(activeStoryFiles),
    projectContextFiles: matches(allContextFiles, /project-context/),
    wdsDeliveryFiles: matches(allContextFiles, /(design-deliver(y|ies)|\/deliveries\/|dd-\d+)/),
    wdsPageSpecFiles: matches(allContextFiles, /\/c-ux-scenarios\/.*(specifications\.md|page-spec|page-specification|\/frontend\/.*\.md)/),
    teaReviewFiles: matches(allContextFiles, /test-review/),
    teaTraceFiles: matches(allContextFiles, /traceability|gate-decision/),
    teaNfrFiles: matches(allContextFiles, /nfr-assessment|nfr-report/),
  };

  const nextAction = decideNextAction(inventory, sprintStatusExists, sprint, activeStoryLocation);

  console.log("pi-bmad-flow project audit");
  console.log(`project: ${projectDir}`);
  console.log(`bmad manifest: ${existsSync(paths.manifestPath) ? "present" : "missing"}`);
  console.log(`pi local settings: ${existsSync(paths.settingsPath) ? "present" : "missing"}`);
  console.log(`overlay installed: ${overlayInstalled ? "yes" : "no"}`);
  console.log(`registered package refs: ${packageRefs.length}`);
  console.log(`pi skills available: ${skillNames.length}`);
  console.log(`required workflow skills missing: ${missingSkills.length}`);

  if (missingSkills.length > 0) {
    console.log(`missing skills: ${missingSkills.join(", ")}`);
  }

  console.log("");
  console.log("artifacts:");
  console.log(`planning files: ${planningFiles.length}`);
  console.log(`implementation files: ${implementationFiles.length}`);
  console.log(`design files: ${designFiles.length}`);
  console.log(`docs files: ${docsFiles.length}`);
  console.log(`test artifact files: ${testFiles.length}`);
  console.log(`prd files: ${inventory.prdFiles.length}`);
  console.log(`ux files: ${inventory.uxFiles.length}`);
  console.log(`architecture files: ${inventory.architectureFiles.length}`);
  console.log(`epic files: ${inventory.epicFiles.length}`);
  console.log(`story files: ${inventory.storyFiles.length}`);
  console.log(`project-context files: ${inventory.projectContextFiles.length}`);
  console.log(`wds delivery files: ${inventory.wdsDeliveryFiles.length}`);
  console.log(`wds page spec files: ${inventory.wdsPageSpecFiles.length}`);
  console.log(`tea review files: ${inventory.teaReviewFiles.length}`);
  console.log(`tea trace files: ${inventory.teaTraceFiles.length}`);
  console.log(`tea nfr files: ${inventory.teaNfrFiles.length}`);

  console.log("");
  console.log("sprint:");
  console.log(`sprint status: ${sprintStatusExists ? "present" : "missing"}`);
  console.log(`status file: ${resolvedSprintStatusPath}`);
  console.log(`story order entries: ${sprint.storyOrder.length}`);
  console.log(`ready stories: ${sprint.storyOrder.filter((story) => sprint.developmentStatus[story] === "ready-for-dev").length}`);
  console.log(`active stories: ${sprint.storyOrder.filter((story) => sprint.developmentStatus[story] === "in-progress").length}`);
  console.log(`backlog stories: ${sprint.storyOrder.filter((story) => sprint.developmentStatus[story] === "backlog").length}`);
  if (sprint.storyLocation) {
    console.log(`story location: ${sprint.storyLocation}`);
  }
  if (activeStoryLocation) {
    console.log(`resolved story location: ${activeStoryLocation}`);
  }

  console.log("");
  console.log(`next action: ${nextAction}`);

  if (overlayInstalled) {
    const overlayRef = getPackageSource(overlayEntry);
    const resolvedOverlayPath = overlayRef ? resolve(projectDir, overlayRef) : "";
    if (resolvedOverlayPath && existsSync(resolvedOverlayPath)) {
      const stats = statSync(resolvedOverlayPath);
      console.log(`overlay path: ${relative(projectDir, resolvedOverlayPath) || "."} (${stats.isDirectory() ? "dir" : "file"})`);
    }
  }
}

main();
