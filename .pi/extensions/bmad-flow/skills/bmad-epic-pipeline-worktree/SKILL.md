---
name: bmad-epic-pipeline-worktree
description: Deliver an entire epic autonomously using the Pi-native BMAD loop in git-isolated worktrees. Uses epics.md for planning, sprint-status.yaml plus story_location for active tracking, and runs story creation, start, dev, review, and gate sequentially until the epic is complete or a stop condition is hit.
argument-hint: <epic-id> e.g. 4 or rb4 (optional, auto-selects the smallest active epic if omitted)
---

# BMAD Epic Pipeline (Pi-native, autonomous)

Use this skill to deliver a whole epic with minimal supervision while staying aligned with the `pi-bmad-flow` orchestration layer.

## Git and worktree rules

This skill is worktree-oriented. Git isolation is required.

For each story:
- call `bmad_worktree` with `action=prepare` to create or reuse a dedicated worktree for that story
- use the returned dedicated story branch inside that worktree
- do implementation, review fixes, and test fixes inside that worktree only
- after review/gate pass, call `bmad_worktree` with `action=finalize` to merge back safely
- remove the temporary worktree only after finalize succeeds

Do not develop multiple stories on the same branch at the same time.
Do not mix work from different stories in one worktree.
Do not merge a story branch back to the main branch if the story is blocked, failing review, or failing gate.

If an existing story worktree already exists for an `in-progress` story, call `bmad_worktree` with `action=status` or `action=prepare` and resume that worktree instead of creating a new one.

## Core contract

Always use:
- `_bmad-output/planning-artifacts/epics.md` as the primary epic breakdown source when present
- `_bmad-output/implementation-artifacts/sprint-status.yaml` as the active delivery tracker
- `story_location` inside the sprint tracker as the active story directory

Do not infer the active track from legacy or rebuild directory names when `story_location` is present.
Do not bypass the Pi-native routing loop when the overlay commands can do the job.

## Autonomous operating mode

The goal is autonomy, not manual repetition.

Run the full story cycle for the epic in sequence and continue automatically unless a stop condition is hit.

Default stop conditions:
- story creation fails
- story implementation fails
- review finds blocking issues
- gate returns fail
- gate returns concerns on a risk-sensitive story
- story status cannot be reconciled with story files in `story_location`

If a story passes review and gate, continue to the next incomplete story automatically.

## Pre-step: determine target epic

If an epic argument is provided, use it.

If no epic argument is provided:
1. Read `_bmad-output/implementation-artifacts/sprint-status.yaml`
2. Resolve and remember `story_location`
3. Read `development_status`
4. Ignore entries that are already `done`
5. Ignore retrospective entries
6. Group remaining story keys by epic prefix
7. Auto-select the smallest active epic with incomplete stories

Examples:
- `4-3-foo` belongs to epic `4`
- `rb4-3-foo` belongs to epic `rb4`

Report the selected epic before continuing.

## Story loop

For the selected epic, process stories in ascending story order.

For each story:

### 1. Re-read live tracker state
Always re-read:
- `sprint-status.yaml`
- `story_location`
- `development_status`

Do not rely on stale conversational state between stories.

### 2. Determine story state
Possible relevant states:
- `backlog`
- `ready-for-dev`
- `in-progress`
- `review`
- `done`

### 3. Backlog story path
If the story is `backlog`:
- run `bmad-create-story <story-key>`
- re-read the tracker
- verify the story is now represented correctly in the active story directory or tracker state
- continue automatically

### 4. Ready story path
If the story is `ready-for-dev`:
- call `bmad_worktree` with `action=prepare`
- ensure the returned story worktree and branch are used for the story
- run `/bmad-start`
- let the overlay pick the packet mode and story session behavior
- then run `bmad-dev-story <story-key>` inside that story worktree
- continue automatically into review and gate

### 5. In-progress story path
If the story is `in-progress`:
- call `bmad_worktree` with `action=status`
- if no worktree exists, call `bmad_worktree` with `action=prepare`
- resume the current story implementation path
- run `bmad-dev-story <story-key>` inside that story worktree
- do not start a different story first

### 6. Review path
After implementation for a story:
- run `/bmad-review`

### 7. Gate path
Then run:
- `/bmad-gate`

### 8. Decide whether to continue
If the story passes:
- call `bmad_worktree` with `action=finalize`
- merge the story branch back to the main branch or designated integration branch
- update tracker state as needed
- remove the temporary worktree if finalize succeeds
- continue to the next incomplete story in the epic

If the story fails or has blocking concerns:
- keep the worktree and branch intact for investigation
- stop and report clearly

## Status and control rules

Before each story cycle, prefer these overlay commands for control-plane checks:
- `/bmad-status`
- `/bmad-next`

Prefer these BMAD commands for execution:
- `bmad-create-story`
- `bmad-dev-story`

Use the overlay for:
- story start
- review
- gate
- status
- next-step routing

## Session behavior

Prefer one story at a time.
If `/bmad-start` creates or shifts into a dedicated story session, keep the work focused on that story until review and gate are complete.
Do not mix multiple stories in one implementation session unless forced by the environment.

## Progress output

At the start of the epic run, print:
- selected epic
- active sprint tracker path
- resolved `story_location`
- number of incomplete stories in the epic

For each story, print:
- ordinal position in epic sequence
- story key
- current status before action
- action taken
- final outcome

At the end, print:
- completed stories
- remaining stories
- first blocking story if any
- whether the epic completed fully or partially

## Failure behavior

If any story blocks:
- stop the loop
- report the failing story key
- report the last successful story
- report whether the blocker happened in create, dev, review, or gate
- report the worktree path and branch if available
- preserve the failing story worktree for manual recovery
- do not silently skip to the next story

## Optimization goals

This skill should preserve the benefits of `pi-bmad-flow` while automating the repetitive epic loop:
- use the active tracker instead of guessing
- use `story_location` instead of scanning old story trees
- let `/bmad-start` choose lean vs full packet mode
- let the overlay apply model and thinking presets automatically
- keep human intervention to exception paths rather than every story
