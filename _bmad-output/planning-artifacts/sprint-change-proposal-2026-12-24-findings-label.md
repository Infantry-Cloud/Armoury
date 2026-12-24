# Sprint Change Proposal 2026-12-24: the label "Issues" becomes "Findings"

- Status: **superseded** by `sprint-change-proposal-2026-12-24.md` (2026-12-24). It was a draft: its code change is input to Story 5.9.
- Trigger: Daniel, 2026-12-24, during the close of Story 5.4: "can we change issues in the ui to findings please".
- Who decided what: Daniel asked for the change and approved it ("close this out then make the change and record the
  decision"). The agent proposed the scope in section 2, and Daniel did not change it.

## 1. What it reverses

`EXPERIENCE.md` had "Findings" as a retired label since 2026-11-06, with "Issues / issue" as the plain label.
A test of the message catalogue enforced it. Both now say the opposite: "Finding" is the label, "Issue" is retired.

## 2. Decision

1. **Word:** the web app says "Finding" and "Findings" in every place where it said "Issue" and "Issues". This includes
   the sentences that the server writes for the screen (data caveats, the order explanation, refusals).
2. **Address:** the surface is at `/findings`. `/issues` redirects to it and keeps the filters and the selected row, so
   saved links work.
3. **Key:** `g` then `f` opens Findings. `g` then `i` does nothing.
4. **Unchanged:** the API (`/api/v1/findings` already had the word), its field names, the ledger, the database, the code
   names (`lib/issues`, `IssueRow`, `data-issue-row`, `--spacing-list-width-issues`) and the URL parameters `issue=` and
   `tab=issues`. A later change can rename them; no reader sees the code names.

## 3. One word, two meanings

In the web app a **finding** is one vulnerability or licence in one package version, over all its places. In the
database and in `architecture.md` that is a **finding group**, and a finding there is one match on one artifact (a
place). Counts on the screen count finding groups, as before. No number changes.

## 4. Changes in the planning files

- `EXPERIENCE.md`, `DESIGN.md`: the label, the glossary, the retired labels, the address and the key. The section
  "Changes from ux-Armoury-2026-06-12" is history and keeps its words.
- `epics.md`: the open stories, from Story 5.5. Story 7.4 has a new title. The stories that are done keep their words.
- `architecture.md`: the label only. The sections "Issue order" and "Issues and review" keep their names, because other
  files refer to them.
- The mockups keep the old word. The spines win over a mockup.
- Linear: the changed stories need Reconcile (`_bmad/custom/linear-workflow.md`).
