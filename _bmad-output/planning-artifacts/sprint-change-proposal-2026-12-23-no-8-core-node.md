# Sprint Change Proposal 2026-12-23: Story 4.15 without a node with 8 cores

- Status: applied 2026-12-23. Mode: batch.
- Trigger: Daniel, 2026-12-23: the lab cannot get more compute, and the loop must continue.
- Who decided what: Daniel gave the constraint. The agent wrote the new text and took it as the recommended option
  (`story-lifecycle.md` "Unattended loop"). Daniel can still change it.

## 1. Issue

Story 4.15 AC 3 asks for two `pass` rows of `perf:reeval` at 3,030 images on 8 CPU cores. The lab nodes that take a Pod
have 4 cores. So nobody can meet or fail this criterion in the lab.

## 2. What is known

- Smoke runs of 50 images on 4 cores pass on both paths (`perf/reeval/record.md`, rows 2026-12-23T17:07Z and 17:42Z).
- Projection for the Grype runs of 3,030 images, arithmetic only: 77 to 97 min on 4 cores, 39 to 49 min on 8 cores if it
  scales linearly. The bundle path adds about 9 min of import.
- **So the lab size is projected to miss NFR5 at 3,030 images, and 8 cores are projected to meet it. Neither is measured.**

## 3. Changes

1. **Story 4.15 AC 3:** the criterion becomes the two smoke rows on the lab, with the projection recorded as a projection.
2. **NFR5 does not change.** Its proof at the scale anchor stays open in DW-181 (high, owner Daniel). No document may say
   that NFR5 is proven.
3. **The 45-minute check of the full re-check (Story 4.8)** cannot run. The full re-check stays the design, because the
   delta was slower in each measurement. The delta code has no caller and stays until Daniel decides (DW-205).

## 4. Options not taken

- A full run at 3,030 images on 4 cores: it needs no new hardware and takes several hours. It is projected to miss the
  bound, so it cannot close DW-181, but it would replace the projection for 4 cores with a measurement.
- A smaller scale anchor, or a longer bound: this changes NFR5 in the PRD, so only Daniel can decide it.
