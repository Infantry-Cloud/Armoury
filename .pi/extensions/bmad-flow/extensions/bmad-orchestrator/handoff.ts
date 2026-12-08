// The hand-off: a working session finishes its own task, then the loop starts its next stage in a new session.
import { readLoopState, writeLoopState } from "./loop.ts";

export const READY_TOOL = "bmad_loop_ready";

/** The message that tells the agent of the armed session what to do and when to call the tool. */
export const HANDOFF_NOTE =
  `Daniel armed the BMAD loop hand-off for this session. Finish your current task first, with its checks and records. Start no new task. ` +
  `When the task is complete and no background task of this session still runs, call the tool \`${READY_TOOL}\` and end your turn. ` +
  `The loop then starts its next stage in a new session, and this session ends. Do not call the tool earlier.`;

/** Arms the hand-off for `sessionFile`; the loop itself stays off until the session is ready. */
export function armHandoff(cwd: string, sessionFile: string): void {
  writeLoopState(cwd, { ...readLoopState(cwd), handoffSessionFile: sessionFile, handoffReady: false });
}

/** Records that the armed session completed its task. False when this session is not the armed one. */
export function markHandoffReady(cwd: string, sessionFile: string | undefined): boolean {
  const loop = readLoopState(cwd);
  if (!sessionFile || loop.handoffSessionFile !== sessionFile) return false;
  writeLoopState(cwd, { ...loop, handoffReady: true });
  return true;
}

/** "wait" while the armed session still works, "start" one time when it is ready, else "none". */
export function settleHandoff(cwd: string, sessionFile: string | undefined, aborted: boolean): "none" | "wait" | "start" {
  const loop = readLoopState(cwd);
  if (!sessionFile || loop.handoffSessionFile !== sessionFile) return "none";
  if (aborted || !loop.handoffReady) return "wait";
  writeLoopState(cwd, { ...loop, handoffSessionFile: undefined, handoffReady: false });
  return "start";
}
