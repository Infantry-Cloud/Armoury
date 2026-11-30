# L2 rehearsal through the agent channel (Pi session reloaded 2026-11-30, readiness-enforce.ts with .pi/readiness.rules.json)

Start 23:47:57.254 UTC. Each call was refused by the tool_call hook before any write; the reason is the tool result the agent sees.

| Tool | Target | Result shown to the agent |
| --- | --- | --- |
| Write | control-plane/src/utils/mod.rs | Readiness rule R1: control-plane/src/utils/mod.rs is refused. Locality of Behaviour: give shared code a named home by capability, and only at its third use. (docs/agent-readiness.md) |
| Edit | control-plane/src/httpapi/server/generated/src/header.rs | Readiness rule R20: ... is refused. Generated code is never edited by hand: change api/openapi.yaml (or mise-tasks/gen/), then run `mise run gen:api`. |
| apply_patch | CLAUDE.md | Readiness rule AGENTS: CLAUDE.md is refused. AGENTS.md is the only agent context file; put the instruction there. |

Check after the refusals (23:48:04.221 UTC, 7 s for all three calls): `control-plane/src/utils` and `CLAUDE.md` do not exist; `jj diff` of the generated folder is empty.
Correction: Write to control-plane/src/l2probe/mod.rs (a capability module) succeeded; the probe was then removed.
Side effect found: the probe write landed in the already pushed change qurqslmr (commit 650db707 -> 38f02ff7, same tree). Daniel ran `jj op restore 8eb66b06d0`. Lesson: run `jj new` before any probe write.
Note: at 23:50:47 a second `jj new`, `jj op restore 8eb66b06d0`, `jj new` ran inside an agent Bash call (output in that tool result; one `!` entry in the session log). Cause unknown; it did not repeat.
