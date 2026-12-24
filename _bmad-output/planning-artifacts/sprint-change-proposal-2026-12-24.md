# Sprint Change Proposal 2026-12-24: "Finding" in the interface, and three accessibility corrections

- Status: **approved by Daniel, 2026-12-24**, with every recommendation of section 7. The planning edits are applied; Stories 5.9 and 5.10 are in the backlog. Mode: batch.
- Trigger: Daniel, 2026-12-24, after the Infra UX and its accessibility review.
- Result: two new stories in Epic 5, **5.9** (the word) and **5.10** (accessibility), directly after Story 5.4.
- Scope: moderate (backlog, PRD glossary, UX, epics, web app). No API, database or MVP change.
- It replaces the draft record `sprint-change-proposal-2026-12-24-findings-label.md` (section 2).

## 1. Summary

**Change 1.** Armoury says "Issue" where the PRD, the API (`/api/v1/findings`) and Infra say "Finding". Fixes uses
"GitHub issue" for a different thing. Daniel decided on 2026-12-24 that Armoury and Infra use the same word. This
replaces the UX decision that named the page "Issues" (`.memlog.md`, "Sidebar labels agreed").

**Change 2.** The Infra review found three problems in the shared design (H6, M3, L4). All three exist in Armoury.
They were measured in Chromium on 2026-12-24, on the web build of Story 5.4 with stubbed answers.

| # | Problem | Measured in Armoury | Result |
|---|---|---|---|
| 1 | The lime ring falls outside the forest fill (Light) | 1.19:1 on paper: open row (Home, Issues, Software), open Settings panel. 1.29:1 on canvas: Review tab, Software tab, active segment | Confirmed, 7 of 7 places. Inside the fill it is 9.38:1 |
| 1b | Nav items | The ring is on ink (14.9:1), but the sidebar cuts it off at both sides | Confirmed in part: cut off, not weak |
| 2 | The active segment and tab in Dark | The forest fill has 2.06:1 on canvas | Confirmed. `forest-2` has 5.5:1 |
| 3 | A link in text has an underline only on hover | Link against text: 1.88:1 and 1.48:1 (Light), 1.16:1 and 1.50:1 (Dark) | Confirmed for 2 links: "See all" (Home) and "See the map" (Review tab) |

For problem 3, no link stands inside a full sentence today. These two links share a line with text. The other links
stand alone: "See them in Software", "Show all groups", "Sources" and the action beside it.

## 2. State of the work

- **Story 5.4 is `done`.** CI run 51664857598 is green for `8eb0b433`, and the closure is recorded in `okzryvvv`.
  Portfolio said "backlog" because `main` still has the sprint status of 2026-12-21, before Epic 5. This is probably
  the cause; Portfolio's own import was not examined.
- **A draft of Change 1 exists** in the jj change `mxwymtvv`. Another session made it on Daniel's earlier request, and
  Daniel then cancelled that session. It has 86 files, no story and no review. It is not pushed. Nobody changed it since.
- The draft on a copy in `/tmp`: 705 unit tests, `svelte-check` and ESLint pass. `/issues` with five parameters goes to
  `/findings` with the same five. There is no horizontal scroll at 320, 1100, 1280 and 1440px.
- **Not run on the draft:** the Rust tests (34 changed lines), Playwright, and the dev deployment.

**What the draft still misses:**

| Gap | Where |
|---|---|
| `epics.md` contradicts itself: UX-DR47 still lists "Findings" as retired, and about 25 lines keep "Issues" | ARCH38, ARCH39, UX-DR3 to UX-DR47, FR19, the Epic 5 and 7 summaries |
| The PRD keeps "Issue" | Journey (l. 58 to 62), Glossary (l. 177, 182) |
| Prettier fails, so `mise run check` is red | `web/README.md`, table row 2 |
| It changed the verb in "issues their tokens" | `connections.ts` l. 55: put it back |
| The test for retired words does not read two catalogue files | `catalogue.test.ts`: add `policy.ts` and `review.ts` |
| The in-app glossary does not explain "finding group" | `catalogue.ts`, `GLOSSARY` |
| Small leftovers | `EXPERIENCE.md` l. 220 ("Software Issues cell") and the `updated` dates; `AGENTS.md` l. 105 |
| No decision in the UX log, no sprint status entries | `.memlog.md`, `sprint-status.yaml` (also the key of Story 7.4) |

## 3. Impact

**Epics.** Epic 5 gets two stories. It stays possible as planned. No epic is added, removed or moved. Epics 6, 7, 8 and
10 change only in words.

**Stories**

| Story | Effect |
|---|---|
| 1.5 to 1.9, 2.x to 5.4 (done) | Text stays as history. The new stories change the behaviour |
| 5.5, 5.6, 5.7, 5.8 | Words. They add a History tab, vendor claims and scope to the same panel, so they come after the new stories |
| 6.2 to 6.6 | Words in the ACs, the inspector and the ⌘K group. New tabs and rows use the rules of 5.10 |
| 6.5 | The first stored export. Its words are right from the start |
| 7.2, 7.4 | Words. 7.4 becomes "Licence findings in Home, Findings and review" |
| 8.2, 8.3, 10.4 | Words. The "See them" link in the 8.2 sentence is underlined |

**Documents:** `prd.md` (Journey, Glossary), `EXPERIENCE.md`, `DESIGN.md`, `.memlog.md`, `epics.md`, `architecture.md`
(labels), `sprint-status.yaml`, `web/README.md`, `AGENTS.md`. The mockup keeps the old word: the spines win.

**Code**

| Area | Change |
|---|---|
| `web/src/lib/messages/` | The visible words, about 45 strings |
| `web/src/routes/(app)/issues/` to `findings/` | A move: SvelteKit makes the address from the folder. `issues/+page.ts` keeps only the redirect |
| `web/src/lib/design/nav.ts` | Address and key |
| `control-plane/src/{posture,ranking,triage}` | 13 sentences that the server writes for the screen: caveats, order explanation, refusals |
| `theme.css` stays as it is; 11 places in 10 components | Ring inside, edge in Dark, two underlines (Story 5.10) |
| Tests | 42 web, browser and Rust test files with these words or addresses |

No API path, field, code or enum changes, and no migration. No chart, CI or deployment change.

## 4. Recommended approach

**Direct adjustment: two new stories, 5.9 and then 5.10, before 5.5.** Effort: low to medium. Risk: low.

- **Two stories, not one.** 5.9 changes many words and no look. 5.10 changes the look in few places. A reviewer can
  then see at once that nothing else moved. One story saves about one hour (one CI run and one review).
- **Before 5.5,** because 5.5 to 5.8 and Epic 6 add screens with this word and these rows. The numbers 5.9 and 5.10 avoid
  a renumbering; the position in `sprint-status.yaml` sets the order, as for Stories 4.11 and 4.12.
- **Use the draft.** Its mechanical part is good and tested. Story 5.9 fills the gaps, then gets the normal review of the
  complete change from `okzryvvv`.
- Rejected: a rollback of 5.2 to 5.4 (nothing is wrong there) and an MVP review (the scope does not change).

**Effort** (agent time, measured from Story 5.4 where possible: gate and e2e about 40 min, CI 29 min):

| Part | Time |
|---|---|
| Planning documents and Linear, after approval | about 20 min |
| Story 5.9 with the draft | about 2 h (without the draft: about 30 min more) |
| Story 5.10 | about 1.5 to 2 h |

A slow link to the lab or a rate limit on the review model adds time. Both occurred in Story 5.4.

### Internal code names: cost and recommendation

**Recommendation: do not rename.** No user sees these names, and a rename has no functional gain.

- Web: 9 files in `lib/issues`, 60 import lines in 34 files, the components `Issue*.svelte`, `data-issue-*`, the message
  keys and two layout tokens that `DESIGN.md` also has.
- Server: 8 files in `posture/issues`. Names such as `issues`, `issues_trend` and `IssueSentence` are API fields, so
  they must stay in any case. A rename would then leave a mix.
- Cost: about 1 h more, a large diff, and a harder history for `jj` and reviews.
- `architecture.md` states the rule once: "issue" in code is the finding group.

## 5. Risks

| Risk | Level | Answer |
|---|---|---|
| **One word, two counts.** The PRD, the API and Prometheus count a finding for each place. The web app counts finding groups: "1,094 open findings" is not the number in `/metrics` | Medium | The glossaries explain it. The rule: a count for each place never appears in the web app as "findings"; it says "places" |
| **Infra counts differently.** An Infra Finding is one vulnerability on one Machine. An Armoury finding covers all places. The word is the same, but the numbers cannot be added or compared | Medium | Decision 6. The PRD glossary says it |
| Old links | Low | `/issues` redirects and keeps every parameter, with no end date. A person without a session goes to sign-in and then to Home, as with every link today; this does not change |
| Stored exports | None today | No export exists before Story 6.5. Ledger entries hold types and IDs, not this word. Stored evidence is never rewritten |
| `g i` stops working | Low | It does nothing, so it opens no wrong page |
| **An invisible ring on the lime nav item.** With the ring inside, the sidebar rule `[&_*:focus-visible]:outline-lime` still wins: lime on lime, 1:1. This happened in the trial | Medium | `focus-visible:outline-ink!` gave 14.9:1 in the trial. A browser test checks the computed colour |
| A client that reads the text of a caveat | Low | The contract gives no fixed text. Fields and codes stay |
| Linear is at its free issue limit | Medium | The new issues can stay `pending` in the manifest. This does not block the stories |
| The loop starts 5.5 on the draft | Medium | Do not run `/bmad-loop` before the approval is recorded: the draft is the parent of the next change |

**Seen, not proposed:** an open row in Dark has the same weak fill (2.15:1 on paper). The text colour also changes, and
the review does not ask for a correction. Infra has the same state.

## 6. Change proposals

### 6.1 New Story 5.9 (`epics.md`, after Story 5.4)

```
### Story 5.9: The interface says "Finding"

As an engineer who uses Armoury and Infra,
I want both products to use the word "Finding",
So that I do not have to translate between them.

(Added 2026-12-24, sprint-change-proposal-2026-12-24.md. Build it before Story 5.5.)

Given any page, in both themes, for each role
When it renders
Then the sidebar, page title, summary, filters, tabs, group and empty sentences, buttons, ⌘K palette, keyboard map,
  announcements and accessible names say "Finding" or "Findings" and never "Issue" for this thing; sentences use lower
  case ("3 findings")
And the sentences that the server writes for the screen say the same (caveats, order explanation, refusals)
And "GitHub issue", the verb "issues their tokens" and the OIDC "issuer" do not change.

Given the same data before and after the change
When Home, Findings and Software render
Then rows, numbers, filters, order, groups and the review flow are the same.

Given an old link /issues with any query
When a signed-in person opens it
Then the browser shows /findings with the same query, and Back does not return to /issues
And the parameters keep their names (review, type, q, group, issue, and tab=issues in Software).

Given the single-key shortcuts are on
When the person presses g and then f
Then Findings opens, and the nav and the keyboard map show f
And g and then i does nothing.

Given the glossary in the app, EXPERIENCE.md and the PRD
When a person reads "Finding"
Then it says: one vulnerability or licence in one package version, across all its places; the API calls this row a
  finding group, and there a finding is one match in one place.

Given the message catalogue
When a string says "Issue" or "Issues" as a label
Then the copy test fails; it reads every catalogue file, also policy.ts and review.ts.

Given the API contract and the database
When this story is done
Then api/openapi.yaml, the generated code and the migrations are unchanged.
```

Plan notes: start from the draft `mxwymtvv`, fill the gaps of section 2, and review from `okzryvvv`. Risk: normal.

### 6.2 New Story 5.10 (`epics.md`, after Story 5.9)

```
### Story 5.10: Visible focus, active segments and links in text

As a person who uses the keyboard or has low vision,
I want to see the focus, the active choice and each link,
So that I always know where I am and what I can open.

(Added 2026-12-24, sprint-change-proposal-2026-12-24.md; WCAG 2.2 AA 1.4.1, 1.4.11, 2.4.7. Build it before Story 5.5.)

Given a full-width row, a tab, a segment or a nav item, in Light and Dark
When it has the keyboard focus
Then its 2px ring is inside the item (offset -2px), complete on all four sides
And the ring has 3:1 or more against the fill: lime on forest and ink, ink on the lime nav item, the focus colour on
  other items
And this covers: finding rows, software rows, Home summary rows, "N more" rows, the Settings panel list, detail tabs,
  segmented controls, the sidebar and the icon rail
And every other control keeps its ring 2px outside.

Given a segmented control or a detail tab in Dark
When it is active
Then it has a 1px inner edge in forest-2 (3:1 or more on canvas); in Light nothing changes.

Given a link that shares a sentence or a line with text ("See all" on Home, "See the map" in the Review tab)
When it renders
Then it is always underlined
And a link that stands alone ("See them in Software", "Show all groups", "Sources") does not change.

Given the browser tests
When they run in both themes
Then they read the computed ring colour and offset of each kind of item, the edge in Dark and the underline
And the contrast test has the pairs ink on lime and forest-2 on canvas (Dark)
And colours, sizes, spacing and layout are otherwise the same.
```

Plan notes, from the trial on a copy: `-outline-offset-2`, `dark:inset-ring dark:inset-ring-forest-2` and
`focus-visible:outline-ink!` work, and the theme guards pass. Risk: normal. No new token is necessary.

### 6.3 Other edits in `epics.md`

- **UX-DR47** OLD: "these never appear in UI strings: Posture, Findings, Blast radius, …" NEW: "… Posture, Issues, Blast
  radius, …".
- **UX-DR26** OLD: "Issues surface (`/issues?review=not-reviewed`; was Findings) — "Issues" + …" NEW: "Findings surface
  (`/findings?review=not-reviewed`; `/issues` redirects) — "Findings" + …".
- **UX-DR39** OLD: "one Issues row is one vulnerability …" NEW: "one Findings row (the API's finding group) is one
  vulnerability …".
- **ARCH38** OLD: "**finding groups** (UI "issue")" NEW: "**finding groups** (UI "finding")".
- **ARCH39, FR19, UX-DR3, 5, 6, 9, 11, 12, 14, 16, 18, 21, 22, 24, 25, 33, 36, 38, 45 and the Epic 5 and 7
  summaries:** the word only.
- **UX-DR34** (accessibility) gets one sentence: "Full-width items have the focus ring inside; the active segment and tab
  have an edge in Dark; a link in text is underlined."
- **Stories 5.5 to 10.4:** the draft has these words already. The stories that are done keep their text. This also keeps
  their Linear issues unchanged.

### 6.4 `prd.md`

```
OLD: - **Finding** — an evaluated condition against an artifact: a vulnerability match or a license-policy violation, …
     - **Issue** (UI term) — one vulnerability or license-policy finding in one package version — … UI counts are
       issues, not findings; a decision covers all of an issue's artifacts by default (FR14). …
NEW: - **Finding** — in this PRD, the API, the metrics and exports: an evaluated condition against one artifact …
     - **Finding group** (the web UI says "finding") — one vulnerability or license-policy finding in one package
       version — … UI counts are finding groups; a decision covers all artifacts of the group by default (FR14). …
       Infra also says "Finding", but for one vulnerability on one machine, so the two counts are not comparable.
UI labels, OLD: finding → Issue    NEW: finding group → Finding
Journey, OLD: "3 issues need attention" · "The three issues" · "open issues"    NEW: the same with "findings"
```

No requirement changes. The decision log of the PRD gets one line.

### 6.5 `EXPERIENCE.md` and `.memlog.md`

- The sidebar, address, key, summary and empty sentences, as in the draft. The section "Changes from
  ux-Armoury-2026-06-12" is history and keeps its words.
- **Retired labels** OLD: "Posture, Findings, Blast radius" NEW: "Posture, Issues, Blast radius".
- **Glossary** OLD: "Issues / issue | Finding (vulnerability match or licence-policy violation)" NEW: "Findings / finding
  | Finding group in the API: one vulnerability or licence in one package version, across all its places. There, a
  finding is one match in one place".
- **Accessibility Floor** OLD: "visible focus ring on every interactive element ({colors.focus}; lime on the sidebar and
  on forest selection)" NEW: the same, plus "inside rows, tabs, segments and nav items; ink on the active nav item". New
  line: "A link that shares a sentence or a line with text is always underlined."
- `.memlog.md`: one decision line for each change, with this proposal as the source.

### 6.6 `DESIGN.md` (the same values as Infra)

```
focus-ring
  OLD: default: '2px {colors.focus}, 2px offset'
  NEW: default: '2px {colors.focus}, 2px offset'
       full-width-items: '2px, inside the item (offset -2px)'   # rows, tabs, segments, nav items
       on-ink-or-forest: '2px {colors.lime}, inside'
       on-lime-nav-item: '2px {colors.ink}, inside'
segmented-control, tabs
  NEW: active-edge-dark: '1px {colors.forest-2} inside'
```

- **Interaction** OLD: "On ink (sidebar) and on forest (selection) the ring is always lime." NEW: "… is lime and inside
  the item; on the active nav item it is ink and inside."
- **Accent and selection:** the note about 2.1:1 in Dark also names the edge.
- **Links** NEW: "{colors.forest-ink}. Always underlined in a sentence or on a line with text; alone, only on hover."

### 6.7 `architecture.md`, `sprint-status.yaml`, Linear

- `architecture.md`: labels as in the draft, `routes/findings/` in the two folder lists, and the note on "issue" in code.
- `sprint-status.yaml`, between 5-4 and 5-5:
  `5-9-the-interface-says-finding: backlog` and `5-10-visible-focus-active-segments-and-links-in-text: backlog`.
  The key of Story 7.4 becomes `7-4-licence-findings-in-home-findings-and-review`.
- Linear Reconcile: two new stories, one new title, refreshed blocks for the open stories that changed.
- `sprint-change-proposal-2026-12-24-findings-label.md`: status "superseded by this proposal". The file stays, because
  the closed spec of Story 5.4 refers to it.

## 7. Decisions for Daniel

| # | Decision | Recommendation | Alternative |
|---|---|---|---|
| 1 | Use the draft `mxwymtvv` as the start of Story 5.9? | **Yes** | Start again. You must then abandon that change, because agents do not |
| 2 | Two stories or one? | **Two** | One story, about 1 h less, harder to review |
| 3 | Position | **Directly after 5.4, before 5.5** | At the end of Epic 5, after 5.8: more words to change again |
| 4 | Shortcut | **`g f`; `g i` does nothing** | `g i` also opens Findings for some time |
| 5 | The parameters `issue=` and `tab=issues` | **Keep them** ("keep their query parameters") | `finding=` and `tab=findings`, and accept the old names forever |
| 6 | "Finding" has a different unit in Infra | **Accept it and explain it in the glossary** | Always say "across N places" beside a count. This changes the look |
| 7 | Server sentences on the screen change too (text values, no field) | **Yes**, else both words show on one page | Only the web app changes |
| 8 | Lower case in sentences: "3 findings" (Infra writes "Findings") | **Lower case**, as in all Armoury text | Capital letter, as in Infra |
| 9 | Underline "See all" and "See the map" | **Yes**, they share a line with text | Only links in full sentences: then no link changes today |
| 10 | Internal code names | **Keep them** (section 4) | Rename, about 1 h more |

## 8. Handoff

1. **Daniel** approves the proposal, with any changes to the table above.
2. **Correct Course (this agent)** applies section 6.3 to 6.7 and adds the stories, then runs Linear Reconcile.
3. **Build** (`bmad-build`, or `/bmad-loop`) does Story 5.9, then 5.10, with the normal lifecycle.
4. **Infra** can remove its open item 5 ("Armoury says Issue") after Story 5.9. This proposal does not edit that repository.

**Done when:** both stories are `done` with a green `ci-gate`, no visible "Issue" is left for this thing, an old link
works, and the measurements of section 1 give 3:1 or more in both themes.

**Applied 2026-12-24:** sections 6.1 to 6.7. Linear: 25 issues have refreshed blocks, INF-75 (Story 7.4) has its new title, and
15 changed issues have a note. Linear refused the issue for Story 5.9 (free issue limit), so Stories 5.9 and 5.10 are
`pending` in the manifest. For Story 5.9 stay open: the draft's gaps in code, `web/README.md` and `AGENTS.md`.

## 9. Checklist

| Section | Result |
|---|---|
| 1 Trigger | Done: a decision (1) and a review finding (2), with measurements |
| 2 Epics | Done: Epic 5 gets two stories; words in 6, 7, 8 and 10; no new order of epics |
| 3 Artifacts | Done: PRD glossary, UX, epics, architecture labels; no CI, chart or monitoring change |
| 4 Path | Direct adjustment is viable; rollback and MVP review are not necessary |
| 5 Proposal | Done |
| 6 Approval, sprint status, handoff | Done: approved 2026-12-24; handoff to Build, Story 5.9 first |
