import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

const root = resolve(process.cwd());

function assert(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function readText(path) {
  return readFileSync(path, "utf8");
}

function main() {
  const packageJsonPath = resolve(root, "package.json");
  assert(existsSync(packageJsonPath), "Missing package.json");
  const pkg = readJson(packageJsonPath);

  assert(Array.isArray(pkg.keywords) && pkg.keywords.includes("pi-package"), "package.json must include pi-package keyword");
  assert(pkg.pi?.extensions?.length, "package.json must declare pi.extensions");
  assert(pkg.pi?.skills?.length, "package.json must declare pi.skills");

  const requiredPaths = [
    "README.md",
    "docs/install-model.md",
    "docs/workflow-wireframe.md",
    "extensions/bmad-orchestrator/index.ts",
    "extensions/bmad-orchestrator/commands.ts",
    "extensions/bmad-orchestrator/detector.ts",
    "extensions/bmad-orchestrator/packets.ts",
    "extensions/bmad-orchestrator/policy.ts",
    "extensions/bmad-orchestrator/tool.ts",
    "extensions/bmad-orchestrator/ui.ts",
    "extensions/bmad-orchestrator/worktree.ts",
    "scripts/bootstrap.mjs",
    "scripts/audit-project.mjs",
    "scripts/fixture-smoke.mjs",
    "fixtures/sample-bmad-project/_bmad/_config/manifest.yaml",
    "skills/bmad-epic-pipeline-worktree/SKILL.md",
    "skills/bmad-phase-handoff/SKILL.md",
    "skills/bmad-story-full/SKILL.md",
    "skills/bmad-story-lean/SKILL.md",
  ];

  for (const relativePath of requiredPaths) {
    assert(existsSync(resolve(root, relativePath)), `Missing required file: ${relativePath}`);
  }

  const commandsText = readText(resolve(root, "extensions/bmad-orchestrator/commands.ts"));
  for (const command of ["bmad-status", "bmad-phase", "bmad-next", "bmad-start", "bmad-review", "bmad-gate"]) {
    assert(commandsText.includes(`"${command}"`), `Command not registered: ${command}`);
  }

  const indexText = readText(resolve(root, "extensions/bmad-orchestrator/index.ts"));
  assert(indexText.includes("session_before_compact"), "BMAD compaction hook must be registered");
  assert(indexText.includes('pi.on("input"'), "BMAD input routing hook must be registered");

  console.log("pi-bmad-flow check passed");
}

main();
