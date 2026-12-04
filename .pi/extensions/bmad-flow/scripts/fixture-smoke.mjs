import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

const root = resolve(process.cwd());
const fixtureRoot = resolve(root, "fixtures", "sample-bmad-project");

function assert(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

function readText(path) {
  return readFileSync(path, "utf8");
}

function main() {
  assert(existsSync(fixtureRoot), "Missing sample fixture root");

  const requiredFiles = [
    "_bmad/_config/manifest.yaml",
    "_bmad-output/planning-artifacts/prd.md",
    "_bmad-output/planning-artifacts/architecture.md",
    "_bmad-output/planning-artifacts/epic-1-auth-dashboard.md",
    "_bmad-output/implementation-artifacts/sprint-status.yaml",
    "_bmad-output/implementation-artifacts/stories/1-2-user-authentication-dashboard.md",
    "docs/project-context.md",
    "design-artifacts/C-UX-Scenarios/01-user-onboarding/00-scenario-overview.md",
    "design-artifacts/C-UX-Scenarios/01-user-onboarding/1.2-authentication-dashboard/Frontend/specifications.md",
    "design-artifacts/D-Design-System/components/dashboard-primary-button.md",
    "design-artifacts/E-PRD/Design-Deliveries/DD-001-auth-dashboard.yaml",
    "_bmad-output/test-artifacts/test-review.md",
    "_bmad-output/test-artifacts/traceability-matrix.md",
    "_bmad-output/test-artifacts/nfr-assessment.md",
  ];

  for (const relativePath of requiredFiles) {
    assert(existsSync(resolve(fixtureRoot, relativePath)), `Missing fixture file: ${relativePath}`);
  }

  const sprintStatus = readText(resolve(fixtureRoot, "_bmad-output/implementation-artifacts/sprint-status.yaml"));
  assert(sprintStatus.includes('story_location: "_bmad-output/implementation-artifacts/stories"'), "Fixture sprint-status must declare story_location");
  assert(sprintStatus.includes("1-2-user-authentication-dashboard: ready-for-dev"), "Fixture should expose a ready story");

  const delivery = readText(resolve(fixtureRoot, "design-artifacts/E-PRD/Design-Deliveries/DD-001-auth-dashboard.yaml"));
  assert(delivery.includes("C-UX-Scenarios/01-user-onboarding/"), "Fixture delivery should reference WDS scenario");
  assert(delivery.includes("Dashboard Primary Button"), "Fixture delivery should reference design-system component");

  const trace = readText(resolve(fixtureRoot, "_bmad-output/test-artifacts/traceability-matrix.md"));
  assert(trace.toLowerCase().includes("gap"), "Fixture trace matrix should include a coverage gap");

  console.log("fixture smoke passed");
}

main();
