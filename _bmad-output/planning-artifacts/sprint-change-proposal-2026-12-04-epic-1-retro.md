# Sprint Change Proposal 2026-12-04: Epic 1 retrospective actions

- Status: approved by Daniel, 2026-12-04 (scope: moderate; process and one Story 2.1 AC)
- Trigger: `_bmad-output/implementation-artifacts/epic-1-retro-2026-12-04.md`, action items AI-2 to
  AI-5 and decisions DD-2 to DD-7
- Mode: batch. Daniel approved the four items below in one answer.

## 1. Issue summary

The unattended loop finished Epic 1 (Stories 1.3 to 1.9) in about 12 hours. The retrospective found
four problems:

- CodeQL was red for 12 hours, from Story 1.3 to the epic end. SD-19 had moved CodeQL outside
  `ci-gate`, and no stage owned the fix (retro A1).
- The loop took the recommended option at each checkpoint, but nothing showed those decisions to
  Daniel at the epic end (B6).
- `deferred-work.md` only grows: 56 entries, 35 open items without an owner story (E1).
- The bundled SeaweedFS serves its filer and WebDAV ports without authentication, and Story 2.1
  stores evidence in it next (E3, S1).

## 2. Impact analysis

| Area | Impact |
| --- | --- |
| Epics | Story 2.1 gets one new AC (S1). No story moves. |
| PRD, architecture, UX | No change. |
| Lifecycle | CodeQL in `ci-gate`; TEA test review and AC-to-test table for high-risk stories; trace and decision report at each epic end. |
| Loop extension | New `test-review` and `trace` stages; the close stage reads CodeQL; a decision report at the epic end. |
| CI | `codeql` is a job of `ci.yml` again and `ci-gate` needs it. `codeql.yml` is removed. |
| Deferred work | `deferred-work.md` becomes a ledger: each entry has an ID, a status and an owner. |
| Linear | Story 2.1 (INF-31) description and a change note. |

## 3. Approach

Direct adjustment. Each change names the Epic 1 defect that it prevents. No locked tests, digests
or evidence logs come back (retro round 2).

## 4. Changes

1. **AI-2 and AI-3 (Daniel: "yes please").**
   - CodeQL runs in `ci.yml` and `ci-gate` needs it (DD-4). This reverses SD-19; SD-21 records it.
   - A high-risk story runs `mise run check:codeql` before its push.
   - Each spec has an AC-to-test table; the Acceptance Auditor checks it (DD-3).
   - A high-risk story gets a TEA test review stage after Code Review (DD-3).
   - Each epic ends with a trace stage (`bmad-testarch-trace`) and the epic end steps (DD-3, DD-7).
2. **AI-5, S1 only (Daniel: "story 2.1").** Story 2.1 gets an AC: an ingress NetworkPolicy so that only
   the control plane reaches SeaweedFS, unused ports turned off, and an e2e probe. The other AI-5
   items (an auth-hardening story for S2 to S8 and S10, S9 in Story 10.3, P5 and P6) are not part of
   this change; their deferred entries name AI-5 as the owner.
3. **AI-4 (Daniel: "alright").** `deferred-work.md` becomes a ledger. The plan step lists the open
   entries for the story; the close step resolves or re-owns them; Build checks for a duplicate
   before it appends.
4. **Decision report (Daniel: "yes please").** At each epic end, the loop writes
   `epic-<n>-unattended-decisions.md`: every `Unattended:` decision and every open deferred entry
   of the epic, in one file for Daniel (DD-2).

## 5. Handoff

- Owner: Developer agent (this session). Daniel reviews the diff.
- Success criteria: `mise run check` and `mise run check:test-tasks` pass; the loop test covers the
  new stages; Linear INF-31 shows the new AC; the Epic 1 decision report exists.
