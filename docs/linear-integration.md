# Linear integration

Armoury tracks its BMAD work in one Linear Project. The agent instructions are in
`_bmad/custom/linear-workflow.md`.

## Not synced any more

Armoury was installed from the shared `bmad-customisations` repository with `sync.sh`. Since the
lean reset (2026-12-03, `_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-03-lean-reset.md`)
`_bmad/custom/`, `project-context.md`, `.pi/extensions/` and `.agents/skills/bmad-agent-steward/`
are project-local. Do not run `sync.sh` on Armoury: it restores the Acceptance Contract process,
its validator and its edit guard.

## Installed

- `.agents/skills/bmad-linear/SKILL.md`: Kickoff, Reconcile and Run an agreed step.
- `.mcp.json` and `.pi/mcp.json`: secret-free official Linear HTTP MCP connection.
- `_bmad/custom/linear-workflow.md`, `linear-setup.md`, `linear-mcp.json`: references.
- `_bmad/custom/scripts/linear_reconcile.py` and its tests: the reconcile helper.
- LP menus on the analyst, PM, architect and dev agents.
- `_bmad/linear/`: the project binding, the agreed plan and the issue manifest.

## Use

Grant project trust in Pi if needed, then `/reload`. Inspect `/mcp` and, if Linear requires
sign-in, use `/mcp login linear`. Authentication stays outside the repository.

Invoke `bmad-linear` or choose LP to reconcile approved work or to recover an interrupted
publish. Reuse existing IDs; never create a second issue for the same work.

## Story statuses

The story lifecycle is `_bmad/custom/story-lifecycle.md`. Linear follows it:

| Local event | Linear |
| --- | --- |
| Plan approved at Build CHECKPOINT 1 | Tasks published; story In Progress |
| Build complete, `mise run check` green | Story and tasks In Review, with an activity note |
| Review complete and CI `ci-gate` green | Story and tasks Done, with an activity note |
| Last story of an epic done | Epic In Review |
| Retrospective accepted | Epic Done, with a project status update |

These are agent instructions, not a sync daemon. An interrupted run needs Reconcile.

## Check

```sh
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest _bmad.custom.scripts.tests.test_linear_reconcile
```
