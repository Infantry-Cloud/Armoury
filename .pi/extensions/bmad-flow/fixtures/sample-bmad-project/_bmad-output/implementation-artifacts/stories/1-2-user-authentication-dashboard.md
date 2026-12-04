# Story 1.2: User Authentication Dashboard

Status: ready-for-dev

## Story

As an authenticated user,
I want a dashboard with account status and quick actions,
so that I can understand my state immediately after login.

## Acceptance Criteria

1. Authenticated users land on the dashboard after login.
2. Dashboard cards reflect current account state from the API.
3. Primary action buttons match the approved UI flow and component variants.

## Tasks / Subtasks

- [ ] Implement dashboard route guard
- [ ] Build dashboard card layout from approved page specification
- [ ] Connect quick actions using design-system buttons

## Dev Notes

- This story is UI-facing and uses WDS scenario and design-system artifacts.
- Existing regression history shows auth redirects are fragile.
