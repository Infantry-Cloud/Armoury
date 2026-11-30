# Deferred work

- source_spec: `_bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`
  summary: CodeQL does not scan script blocks in `.svelte` components, so UI surfaces bypass the SAST gate.
  evidence: An injected `eval(location.hash)` in a `.svelte` file produced no result (Decision 12); a compensating ESLint rule or a CodeQL workaround is needed before UI stories (1.5+).
- source_spec: `_bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`
  summary: `ci:e2e` deploys the PR preview from the branch tip, not the checked-out `GITHUB_SHA`, so a push during the run tests other code.
  evidence: `mise-tasks/ci/e2e` passes `--branch "$GITHUB_HEAD_REF"`; AC-13 specifies the branch, so a SHA-pinned deploy needs a contract change.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`
  summary: The generated rust-axum server crate (`armoury-httpapi`) is outside the workspace lints and calls `.unwrap()` on the request path.
  evidence: `control-plane/src/httpapi/server/generated/src/server/mod.rs:71,98,108`; generated code cannot be edited, so R2 needs a recorded generated-code exemption in AGENTS.md or a different generator template.
- source_spec: `_bmad-output/implementation-artifacts/spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`
  summary: `check/codeql` may pass when a language database is missing, because it skips folders without `codeql-database.yml`.
  evidence: Unverified (maybe-false, medium if true); settle it by forcing one extractor to fail under `--db-cluster` and checking whether the step still prints "no results".

## Deferred from: code review of spec-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md (2026-11-30)

- `docs/agent-readiness.md` CI design and Aggregate gate tables state phase 3 items (`contracts` job, report uploads, gitleaks full history, `cargo deny`, `npm audit signatures`) as current. Owner: Vera, at the RV hand-over or in AR phase 3.
- The nextest database group is `package(armoury) & kind(test)`, so any non-database integration test in `control-plane/tests/` runs only in `test-db`. Story 1.2 chooses the database-test selector with its first database tests.
- `ci.yml` has no `concurrency` group, so two runs can deploy and test the same `pr-<n>` preview. Correct Course r2 deferred it; the fix adds YAML logic that Boundaries limit to job `if:` conditions.
- No automated test proves that a CodeQL result fails `check/codeql` (VAL-17 is manual). Add `mise-tasks/check/codeql.test.mjs` with a `codeql` shim that writes one SARIF result when the step next changes.
- `AGENTS.md:74` and `project-context.md` let agents push non-`main` bookmarks (change `volrxxvv`), but the STORY-1.1 Assumption says "The user pushes; the agent never pushes." Needs a Correct Course or a recorded project decision.
