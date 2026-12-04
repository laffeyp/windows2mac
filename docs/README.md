# docs/ — index

*Current as of 2026-12-03.* One row per file. These are the project's working documents: designs, plans,
reviews, postmortems, research, census and step reports, and the rolling archives of `BLACKBOARD.md`. Names
carry type and date, so the folder is flat by design (the reorganizing guide's rule 2). Status is `live` (the
current document for its subject), `complete` (a point-in-time record that does not change), or `archive`
(appended by `signal_report`'s `blackboard_roll`). Dead rounds sit in `superseded/`, listed at the end.

## The documents

| File | What it is | Status |
|---|---|---|
| `README.md` | this index | live |
| `rust-port-plan-2026-12-04.md` | the roadmap: the five increments of the method to a verified frame and play, then the product and the Steam session; the project's order of work | live (replaced `rust-port-plan-2026-10-24.md`) |
| `rust-port-plan-2026-10-24.md` | the roadmap from 2026-10-24 to 2026-12-03, kept at its path because the Decision of 2026-10-24 marked Architecture names it | history from 2026-12-04 (replaced by `rust-port-plan-2026-12-04.md`) |
| `reorganize-files-and-folders-2026-12-02.md` | plan: apply the reorganizing-files guide to this repository | live |
| `design-rust-host-2026-10-24.md` | design: who owns each piece of host state and which lock guards it | live (replaced `superseded/design-rust-host-2026-10-23.md`) |
| `design-several-vcpus-2026-10-17.md` | design: several vCPUs, the first cut | complete (in `design_check`'s HISTORY) |
| `design-translation-cache-2026-10-30.md` | design: the ahead-of-time translation cache | live |
| `design-host-compile-path-2026-10-24.md` | design: the host's compile-and-install path for the cache | live |
| `design-guest-memory-on-several-vcpus-2026-10-31.md` | design: guest memory under several vCPUs | live |
| `design-each-vcpus-own-pages-2026-10-31.md` | design: a page table per vCPU | live |
| `design-run-loop-on-several-vcpus-2026-10-31.md` | design: the run loop on several vCPUs | live |
| `design-handles-and-sync-objects-2026-11-26.md` | design: the handle table and the sync objects | live |
| `design-host-requests-off-the-runtime-word-2026-11-26.md` | design: host requests off the shared runtime word | live |
| `design-a-process-that-starts-another-2026-11-26.md` | design: one guest process starting another | live |
| `recentering-2026-10-14.md` | recentering: the frame's figures (`design_check` cites it for the goal) | live (source) |
| `recentering-2026-10-16-knowable-first.md` | recentering: enter the knowable facts first | complete |
| `postmortem-2026-10-21.md` | postmortem: the Python host untested against the game's call rate; the Rust rewrite | complete |
| `postmortem-windows-runs-off-the-laptop-2026-11-27.md` | postmortem: the Windows reference runs moved off the laptop | complete |
| `research-paper-growing-a-runtime-from-observation-2026-10-18.md` | research paper draft: growing a runtime from observation | live |
| `windows-reference-machine-2026-10-12.md` | the Windows reference machine: its configuration and spec | live (reference) |
| `unserved-declared-imports-2026-11-27.md` | report: imports the guest declares but does not yet serve | complete |
| `step-4-census-2026-10-28.md` | census of plan step 4 (one vCPU to the batch run) | complete |
| `step-5-close-2026-10-30.md` | the close of plan step 5 (the translation cache gate) | complete |
| `step-6-census-2026-10-30.md` | census of plan step 6 (the runtime's lock split) | complete |
| `review-2026-10-03-research-direction-v0_1.md` | review of research direction v0.1 | complete |
| `review-2026-10-08-decoder-theory.md` | review: the decoder's theory | complete |
| `review-2026-10-08-project.md` | review: the whole project | complete |
| `review-2026-10-09-local-vm.md` | review: the local VM | complete |
| `review-2026-10-09-progress.md` | review: progress | complete |
| `review-2026-10-09-project.md` | review: the whole project | complete |
| `review-2026-10-10-deep-dive.md` | review: a deep dive | complete |
| `review-2026-10-10-feasibility.md` | review: feasibility | complete |
| `review-2026-10-11-ground-up.md` | review: building ground up | complete |
| `review-2026-10-11-ground-up-verification.md` | review: ground-up verification | complete |
| `review-2026-10-11-sprint-054.md` | review: Sprint 054 | complete |
| `review-2026-10-12.md` | review of 2026-10-12 | complete |
| `review-2026-10-16-full.md` | the full review that made the plan the roadmap (received from the user) | complete |
| `review-2026-10-17-360.md` | review: a 360 of the project | complete |
| `review-2026-10-17-sdd-hardening.md` | review: hardening the SDD discipline | complete |
| `method-porting-by-observation-2026-12-03.md` | how w2m ports a Windows program to the Mac: correctness, evidence and growth; contract, runtime and judge; terms; thirteen rules; the static inventory; Windows recordings; the comparison relations and the judge's model; verdicts and test levels; measures of progress and the three frontiers; the work loop; where each part comes from; the plan for Hail to the Rainbow in five increments | live |
| `review-2026-12-03-method-porting-by-observation.md` | review of the method, kept as received, with its verification against the code and the sources and where each point was applied | complete |
| `review-2026-12-04-method-porting-by-observation-r2.md` | second review of the method, a verification and an editorial review against White and Orwell, kept as received, with their verification and where each point was applied | complete |
| `response-to-review-method-and-theory-2026-12-03.md` | response to the review: what the recordings, the judges, the speed figures and the graphics path show against the whole project, and what must be done | complete |
| `method-and-theory-interrogated-2026-12-03.md` | analysis: each claim of the method and the theory tested against what the project built and measured, with a verdict | complete |
| `review-2026-12-03-method-and-theory-r2.md` | review: the method, the theory, the speed arithmetic and the four risks to play (round 2) | complete (verified and applied at Sprint 389's card; two corrections in `BLACKBOARD.md` `## Surfaced for review`, 2026-12-04) |
| `built-archive-2026-10-30.md` | `BLACKBOARD.md` `## Built`, rolled out of the tail | archive |
| `decisions-archive-2026-10-30.md` | `BLACKBOARD.md` `## Decisions`, rolled out of the tail | archive |
| `surfaced-archive-2026-10-30.md` | `BLACKBOARD.md` `## Surfaced for review`, rolled out of the tail | archive |
| `sprint-tail-archive-2026-10-08.md` | `BLACKBOARD.md` `## Sprint tail`, rolled out of the tail | archive |

The four `*-archive-*.md` files keep their flat names because `crates/signal_report/src/bin/blackboard_roll.rs`
reads and writes them by path.

## superseded/

Dead rounds of a document, each kept whole with its "History from …" head. Nothing cites them as live; the
successor is named in each head and in `BLACKBOARD.md`'s `## Decisions`.

| File | Superseded by |
|---|---|
| `superseded/rust-port-plan-2026-10-21.md` | `rust-port-plan-2026-10-24.md` |
| `superseded/design-rust-host-2026-10-23.md` | `design-rust-host-2026-10-24.md` |
| `superseded/plan-2026-10-09.md` | the `rust-port-plan` series |
| `superseded/solution-2026-10-16.md` | `plan-2026-10-09.md`, then the `rust-port-plan` series |
| `superseded/milestone-playable-slice-2026-10-13.md` | `plan-2026-10-09.md` |
| `superseded/RUNBOOK-2026-12-03-w2m-r1.md` | `RUNBOOK-2026-12-03-w2m-r2.md` at the repository root (Sprint 388's card) |
| `superseded/review-2026-12-03-method-and-theory.md` | `review-2026-12-03-method-and-theory-r2.md` (Sprint 389's card) |

## Moves made 2026-12-03 (applying the reorganizing guide)

Names did not change, so any citation of an old path resolves by `find . -name <file>`. The move is a rename
in git (`R` in `git status`), so `git log --follow` keeps each file's history.

| Old path | New path |
|---|---|
| `docs/rust-port-plan-2026-10-21.md` | `docs/superseded/rust-port-plan-2026-10-21.md` |
| `docs/design-rust-host-2026-10-23.md` | `docs/superseded/design-rust-host-2026-10-23.md` |
| `docs/plan-2026-10-09.md` | `docs/superseded/plan-2026-10-09.md` |
| `docs/solution-2026-10-16.md` | `docs/superseded/solution-2026-10-16.md` |
| `docs/milestone-playable-slice-2026-10-13.md` | `docs/superseded/milestone-playable-slice-2026-10-13.md` |
| `sidecar/` (empty) | removed |
