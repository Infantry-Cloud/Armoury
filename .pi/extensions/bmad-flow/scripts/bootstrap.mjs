import { existsSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = dirname(fileURLToPath(import.meta.url));
const packageRoot = resolve(scriptDir, "..");

function parseArgs(argv) {
  const options = {
    projectDir: process.cwd(),
    overlayDir: packageRoot,
    skipBmad: false,
    skipPiInstall: false,
    dryRun: false,
  };

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--project-dir" && argv[i + 1]) {
      options.projectDir = resolve(argv[i + 1]);
      i += 1;
      continue;
    }
    if (arg === "--overlay-dir" && argv[i + 1]) {
      options.overlayDir = resolve(argv[i + 1]);
      i += 1;
      continue;
    }
    if (arg === "--skip-bmad") {
      options.skipBmad = true;
      continue;
    }
    if (arg === "--skip-pi-install") {
      options.skipPiInstall = true;
      continue;
    }
    if (arg === "--dry-run") {
      options.dryRun = true;
    }
  }

  return options;
}

function runOrPrint(command, cwd, dryRun) {
  const piAgentDir = resolve(cwd, ".pi", "agent");
  const env = command[0] === "pi" ? { ...process.env, PI_CODING_AGENT_DIR: piAgentDir } : process.env;
  const envPrefix = command[0] === "pi" ? `PI_CODING_AGENT_DIR=${piAgentDir} ` : "";
  const printable = `${envPrefix}${command.join(" ")}`;
  if (dryRun) {
    console.log(`[dry-run] (${cwd}) ${printable}`);
    return;
  }

  const result = spawnSync(command[0], command.slice(1), {
    cwd,
    env,
    stdio: "inherit",
  });

  if (result.status !== 0) {
    throw new Error(`Command failed: ${printable}`);
  }
}

function main() {
  const options = parseArgs(process.argv.slice(2));

  console.log("pi-bmad-flow bootstrap");
  console.log(`project: ${options.projectDir}`);
  console.log(`overlay: ${options.overlayDir}`);

  if (!existsSync(options.projectDir)) {
    throw new Error(`Project directory does not exist: ${options.projectDir}`);
  }
  if (!existsSync(options.overlayDir)) {
    throw new Error(`Overlay directory does not exist: ${options.overlayDir}`);
  }

  const steps = [];

  if (!options.skipBmad) {
    steps.push({
      command: ["npx", "bmad-method", "install"],
      cwd: options.projectDir,
    });
  }

  if (!options.skipPiInstall) {
    steps.push({
      command: ["pi", "install", "-l", options.overlayDir],
      cwd: options.projectDir,
    });
  }

  for (const step of steps) {
    runOrPrint(step.command, step.cwd, options.dryRun);
  }

  console.log("");
  console.log("next:");
  console.log(`cd ${options.projectDir}`);
  console.log("pi");
  console.log("Run /bmad-status, then /bmad-next");
}

main();
