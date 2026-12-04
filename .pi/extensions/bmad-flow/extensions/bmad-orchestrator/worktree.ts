import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { StringEnum } from "@mariozechner/pi-ai";
import type { ExtensionAPI } from "@mariozechner/pi-coding-agent";
import { Type } from "@sinclair/typebox";

interface ExecResult {
  stdout: string;
  stderr: string;
  code: number;
}

interface WorktreeEntry {
  path: string;
  branch?: string;
  bare?: boolean;
}

interface WorktreePolicyConfig {
  defaultTargetBranch?: string;
}

function storyBranchName(storyKey: string): string {
  return `story/${storyKey}`;
}

function storyWorktreePath(cwd: string, storyKey: string): string {
  return join(cwd, ".pi", "bmad-worktrees", storyKey);
}

function policyConfigPath(cwd: string): string {
  return join(cwd, ".pi", "bmad", "worktree-policy.json");
}

function loadWorktreePolicy(cwd: string): WorktreePolicyConfig | undefined {
  const path = policyConfigPath(cwd);
  if (!existsSync(path)) return undefined;
  try {
    return JSON.parse(readFileSync(path, "utf8")) as WorktreePolicyConfig;
  } catch {
    return undefined;
  }
}

async function git(pi: ExtensionAPI, cwd: string, args: string[]): Promise<ExecResult> {
  const result = await pi.exec("git", args, { cwd });
  return {
    stdout: result.stdout,
    stderr: result.stderr,
    code: result.code ?? 1,
  };
}

async function gitRoot(pi: ExtensionAPI, cwd: string): Promise<string> {
  const result = await git(pi, cwd, ["rev-parse", "--show-toplevel"]);
  if (result.code !== 0) throw new Error("Not inside a git repository.");
  return result.stdout.trim();
}

async function currentBranch(pi: ExtensionAPI, cwd: string): Promise<string> {
  const result = await git(pi, cwd, ["branch", "--show-current"]);
  if (result.code !== 0) throw new Error("Could not determine current branch.");
  const branch = result.stdout.trim();
  if (!branch) throw new Error("Detached HEAD is not supported for BMAD worktree automation.");
  return branch;
}

async function branchExists(pi: ExtensionAPI, cwd: string, branch: string): Promise<boolean> {
  const result = await git(pi, cwd, ["show-ref", "--verify", "--quiet", `refs/heads/${branch}`]);
  return result.code === 0;
}

async function listWorktrees(pi: ExtensionAPI, cwd: string): Promise<WorktreeEntry[]> {
  const result = await git(pi, cwd, ["worktree", "list", "--porcelain"]);
  if (result.code !== 0) throw new Error(`Could not list worktrees: ${result.stderr || result.stdout}`);

  const entries: WorktreeEntry[] = [];
  let current: WorktreeEntry | undefined;
  for (const line of result.stdout.split(/\r?\n/)) {
    if (!line.trim()) {
      if (current) entries.push(current);
      current = undefined;
      continue;
    }
    if (line.startsWith("worktree ")) {
      if (current) entries.push(current);
      current = { path: line.slice("worktree ".length).trim() };
      continue;
    }
    if (!current) continue;
    if (line.startsWith("branch ")) current.branch = line.slice("branch ".length).trim().replace(/^refs\/heads\//, "");
    if (line === "bare") current.bare = true;
  }
  if (current) entries.push(current);
  return entries;
}

async function gitStatusInfo(pi: ExtensionAPI, cwd: string): Promise<{ clean: boolean; porcelain: string }> {
  const result = await git(pi, cwd, ["status", "--porcelain"]);
  if (result.code !== 0) throw new Error(`Could not inspect git status at ${cwd}.`);
  return {
    clean: result.stdout.trim().length === 0,
    porcelain: result.stdout.trim(),
  };
}

async function ensureClean(pi: ExtensionAPI, cwd: string): Promise<void> {
  const status = await gitStatusInfo(pi, cwd);
  if (!status.clean) {
    throw new Error(`Git working tree is not clean at ${cwd}. Commit changes before finalize.\n${status.porcelain}`);
  }
}

async function resolveTargetBranch(pi: ExtensionAPI, root: string, requested?: string): Promise<string> {
  if (requested) {
    if (requested.startsWith("story/")) {
      throw new Error(`Refusing to merge into story branch ${requested}.`);
    }
    if (!(await branchExists(pi, root, requested))) {
      throw new Error(`Target branch ${requested} does not exist in ${root}.`);
    }
    return requested;
  }

  const policy = loadWorktreePolicy(root);
  const configured = policy?.defaultTargetBranch ?? "master";
  if (await branchExists(pi, root, configured)) return configured;

  throw new Error(`Default target branch ${configured} does not exist. Pass targetBranch explicitly or create .pi/bmad/worktree-policy.json.`);
}

export function registerWorktreeTool(pi: ExtensionAPI, cwd: string): void {
  pi.registerTool({
    name: "bmad_worktree",
    label: "BMAD Worktree",
    description: "Prepare, inspect, merge, and clean up story-specific git worktrees for BMAD epic automation.",
    promptSnippet: "Prepare, inspect, merge, and clean up BMAD story worktrees deterministically.",
    promptGuidelines: [
      "Use this tool for story branch/worktree lifecycle instead of improvising git worktree commands in bash.",
      "Use action=prepare before autonomous story implementation, action=status to resume, and action=finalize after review/gate passes.",
      "Finalize merges into master by default unless targetBranch is explicitly provided or overridden by .pi/bmad/worktree-policy.json.",
      "Finalize only merges committed clean work. If status is dirty, stop and fix the worktree before calling finalize.",
    ],
    parameters: Type.Object({
      action: StringEnum(["prepare", "status", "finalize"] as const),
      storyKey: Type.String({ description: "Story key such as 4-1-foo or rb4-1-bar." }),
      targetBranch: Type.Optional(Type.String({ description: "Explicit merge target branch for finalize. Defaults to master or .pi/bmad/worktree-policy.json." })),
      cleanup: Type.Optional(Type.Boolean({ description: "Remove the worktree after successful finalize. Defaults to true." })),
    }),
    async execute(_toolCallId, params) {
      const root = await gitRoot(pi, cwd);
      const branch = storyBranchName(params.storyKey);
      const expectedWorktreePath = storyWorktreePath(root, params.storyKey);
      mkdirSync(resolve(root, ".pi", "bmad-worktrees"), { recursive: true });

      const worktrees = await listWorktrees(pi, root);
      const found = worktrees.find((entry) => entry.path === expectedWorktreePath || entry.branch === branch);
      const worktreePath = found?.path ?? expectedWorktreePath;

      if (params.action === "status") {
        const rootStatus = await gitStatusInfo(pi, root);
        const worktreeStatus = found ? await gitStatusInfo(pi, worktreePath) : undefined;
        return {
          content: [
            {
              type: "text",
              text: found
                ? `Worktree ready at ${worktreePath} on ${found.branch ?? branch}. Clean=${worktreeStatus?.clean ? "yes" : "no"}.`
                : `No worktree found for ${params.storyKey}.`,
            },
          ],
          details: {
            storyKey: params.storyKey,
            branch,
            worktreePath,
            exists: Boolean(found),
            found,
            rootClean: rootStatus.clean,
            rootStatus: rootStatus.porcelain,
            worktreeClean: worktreeStatus?.clean,
            worktreeStatus: worktreeStatus?.porcelain,
          },
        };
      }

      if (params.action === "prepare") {
        if (found) {
          const worktreeStatus = await gitStatusInfo(pi, worktreePath);
          return {
            content: [{ type: "text", text: `Reusing worktree ${worktreePath} on ${found.branch ?? branch}. Clean=${worktreeStatus.clean ? "yes" : "no"}.` }],
            details: {
              storyKey: params.storyKey,
              branch: found.branch ?? branch,
              worktreePath,
              reused: true,
              baseBranch: await currentBranch(pi, root),
              worktreeClean: worktreeStatus.clean,
              worktreeStatus: worktreeStatus.porcelain,
            },
          };
        }

        const baseBranch = await currentBranch(pi, root);
        const exists = await branchExists(pi, root, branch);
        const args = exists ? ["worktree", "add", worktreePath, branch] : ["worktree", "add", "-b", branch, worktreePath, baseBranch];
        const result = await git(pi, root, args);
        if (result.code !== 0) {
          throw new Error(`Could not prepare worktree: ${result.stderr || result.stdout}`);
        }

        return {
          content: [{ type: "text", text: `Prepared worktree ${worktreePath} on ${branch} from ${baseBranch}.` }],
          details: {
            storyKey: params.storyKey,
            branch,
            worktreePath,
            reused: false,
            baseBranch,
          },
        };
      }

      await ensureClean(pi, root);
      if (!existsSync(worktreePath)) {
        throw new Error(`Worktree ${worktreePath} does not exist for ${params.storyKey}. Run action=prepare first.`);
      }
      await ensureClean(pi, worktreePath);

      const targetBranch = await resolveTargetBranch(pi, root, params.targetBranch);
      const rootBranch = await currentBranch(pi, root);
      if (rootBranch !== targetBranch) {
        const checkout = await git(pi, root, ["checkout", targetBranch]);
        if (checkout.code !== 0) throw new Error(`Could not checkout target branch ${targetBranch}: ${checkout.stderr || checkout.stdout}`);
      }

      const merge = await git(pi, root, ["merge", "--no-ff", branch]);
      if (merge.code !== 0) {
        throw new Error(`Could not merge ${branch} into ${targetBranch}: ${merge.stderr || merge.stdout}`);
      }

      const cleanup = params.cleanup !== false;
      if (cleanup) {
        const remove = await git(pi, root, ["worktree", "remove", worktreePath]);
        if (remove.code !== 0) {
          throw new Error(`Merged ${branch}, but could not remove worktree ${worktreePath}: ${remove.stderr || remove.stdout}`);
        }
      }

      return {
        content: [{ type: "text", text: `Merged ${branch} into ${targetBranch}${cleanup ? ` and removed ${worktreePath}` : ""}.` }],
        details: {
          storyKey: params.storyKey,
          branch,
          worktreePath,
          targetBranch,
          cleanup,
        },
      };
    },
  });
}
