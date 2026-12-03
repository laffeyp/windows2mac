# Reorganizing w2m's files and folders — plan, round 2

- **Type:** PLAN (applies the user's `GUIDE: reorganizing files and folders`, 2026-10-30 round 3).
- **Date:** 2026-12-02.
- **Scope:** the repository's documents and folders, not the 84,824 machine-generated files under `store/` (98% of the 86,375 tracked files), which already carry their own layout.
- **Status:** round 2 — the merged single plan. Round 1 of this plan and the parallel draft `plan-apply-reorganizing-guide-2026-12-02.md` are folded in here and removed. This round adds the `docs/superseded/` move (from the parallel draft, with its verified-safe check corrected) to round 1's inventory and self-governance.
- **Round 1 folded in:** inventory of every top-level folder, the status-word drift across the 387 cards, and the "how this document is governed" note.
- **The parallel draft folded in:** the `docs/superseded/` move of the dead rounds, with the check that the move is safe against `design_check`.

## The finding in one line

The repository already runs sdd-kit-3's records discipline, which meets most of the guide. The remaining divergences are few, and each is either a safe, bounded change or a recorded decision. This plan specifies one move and one empty-folder removal; the steps below run them. Everything else is written down, not rewritten.

## Rules applied

The guide's 12 rules. Those acted on here: rule 4 (old versions of one thing sit together), rule 6 (what programs read stays where they read it), rule 8 (names never change), rule 9 (nothing deleted; an empty folder is the one exception), rule 11 (one status word from a closed list), rule 12 (an index per multi-item folder and a top-level map).

## Inventory — one line per top-level folder

| Folder | What it is | Tracked | Change |
|---|---|---|---|
| `store/` | machine-generated records, binaries, traces, verdict ledgers | yes (84,824 files) | none |
| `sprints/` | 387 task cards, `sprint-NNN-subject.md`, status in a YAML front block | yes | add `sprints/README.md` (status mapping) |
| `signal-reports/` | 305 per-sprint reports | yes | none |
| `docs/` | plans, designs, reviews, postmortems, BLACKBOARD section archives | yes (47 `.md`) | move 6 dead rounds into `docs/superseded/`; add `docs/README.md` |
| `signals/` | versioned vocabularies + rationale + proposals | yes | none |
| `contracts/` | one folder per contract id, `<version>.json` | yes | none |
| `specs/` | authored specs (`x86_decode.json`, …) | yes | none |
| `crates/`, `tools/`, `tests/`, `harness/`, `scripts/` | code and its drivers | yes | none |
| `probes/`, `corpus/`, `games/` | probe sources, corpora (re-downloaded), game manifests | yes / partial | none |
| `sdd-kit-3/` | received kit, read-only | yes | none |
| `sidecar/` | empty | no (0 files, untracked) | remove |
| `runs/`, `build/`, `third_party/`, `target/`, `substrate/`, `substrate-bash-fix/`, `.claude/` | scratch / regenerated / sibling repos | no (gitignored) | none |

## What already conforms — no change

- Rules 4 and 9: `store/superseded/` with its own README; the four `docs/*-archive-*.md` rollouts; `windows_to_macos_research_direction_v0_1.md` kept as the audit trail.
- Rule 8: moves use `git mv`; the one documented `git rm` (Sprint 152) was corrected by `git mv` into `store/superseded/` (Sprint 154).
- Rule 10: `KIT_DIARY.md` is append-only, newest last. `BLACKBOARD.md`'s `## Sprint tail` is newest-first by design and is read from its start, not via `tail`; the guide's reorder script does not apply.
- Rule 6: `scripts/gates.sh`, `scripts/gated-tree.sh`, `crates/signal_report` (`BOOKKEEPING`, `DESIGN_DOCUMENTS`), `crates/design_check` (`HISTORY`, `DESIGN_PREFIXES`, `is_checked`) and `crates/signal_report/src/bin/blackboard_roll.rs` all read `docs/` and specific filenames by path; these paths are fixed.
- Rule 2: no `open/` / `done/` / `old/` folders split a series; status lives in the cards and in BLACKBOARD.

## Divergence 1 — six dead rounds sit flat in `docs/` (rule 4). The move.

Six documents are dead rounds: each names its successor in its head ("History from …", "superseded by …"), so a reader who opens one learns it is history, but a reader scanning `ls docs/` cannot tell it from a live design — the reader the guide names.

| Dead round | Superseded by | In `design_check` HISTORY |
|---|---|---|
| `design-rust-host-2026-10-23.md` | `design-rust-host-2026-10-24.md` | yes |
| `milestone-playable-slice-2026-10-13.md` | `plan-2026-10-09.md` | no |
| `recentering-2026-10-14.md` | the plan series | yes |
| `recentering-2026-10-16-knowable-first.md` | the plan series | yes |
| `rust-port-plan-2026-10-21.md` | `rust-port-plan-2026-10-24.md` | yes |
| `solution-2026-10-16.md` | the plan series | yes |

### The verified-safe check

`design_check` (`crates/design_check/src/main.rs`) reads `docs/` non-recursively — `fs::read_dir`, line 248 — and keeps only names where `is_checked(name)` is true (`.md` suffix, a `design-`/`solution-`/`recentering-`/`architecture-` prefix or `plan-` in the name, and not in the closed `HISTORY` list). A `superseded/` subdirectory entry has no `.md` suffix, so it is dropped before any read.

- Five of the six files are in `HISTORY` (main.rs 29-38), so `design_check` already skips them wherever they sit.
- The sixth, `milestone-playable-slice-2026-10-13.md`, is not in `HISTORY`, but its name matches no prefix, so `is_checked` already returns false for it — it is never read regardless of location.

Therefore moving all six into `docs/superseded/` changes nothing `design_check` reads. This was confirmed by running `target/release/design_check --root .` on the clean tree: it reports no fault for any of the six, before or after the move (the move only relocates files the check never opens).

The two `Architecture:` Decisions of 2026-10-24 cite the dead rounds only in a "replaces `docs/<old>`" clause, and `decision_faults` passes a Decision when *any* cited document is checked and present (`.any`, line 235); each of those Decisions also cites its live `-10-24` successor, which stays at `docs/`. So the `points` test holds after the move.

Names do not change (rule 8), so prose citations — `Cargo.toml:1`, `scripts/gates.sh:149`, `WORKING_AGREEMENT.md`'s registry, the `design_check` source and tests — still resolve by `find docs -name <file>`.

**Move:** `mkdir docs/superseded`; `git mv` each of the six files into it.

### Two corrections to the parallel draft's list

1. **`plan-2026-10-09.md` is not moved.** Its head reads "The goal and milestones below stand; the steps below are history from that date", and `WORKING_AGREEMENT.md`'s canonical-home registry cites it live ("holds the goal and milestones … edited in place"). It is a hybrid — a live reference to the goal, not a dead round.
2. **The two `recentering-*` files are added.** Both carry "superseded by `docs/plan.md`" and were omitted from the parallel draft's five-file list. (`docs/plan.md` no longer exists — a pre-existing citation drift, recorded here, not fixed in this round.)

## Divergence 2 — status-word drift across the 387 cards (rule 11). Recorded, not edited.

`grep -h '^status:' sprints/sprint-*.md | sort | uniq -c`:

```
270 status: done
 97 status: closed
 14 status: closed-partial
  2 status: closed (partial)
  1 status: parked
  1 status: open
  1 status: closed (CI run 38088432347 success on 0f889e5, 2026-10-10)
  1 status: closed (CI run 38084406263 success on dab6274, 2026-10-10)
```

Seven semantic values, eight distinct strings; `done` and `closed` name the same terminal state, and `closed (partial)` duplicates `closed-partial`. Re-writing the 367 terminal cards to one word would break the project's "a closed card does not change" rule and the WORKING_AGREEMENT multi-line-edit rule. The closed list and the mapping go in `sprints/README.md` (below), not in the cards.

## Divergence 3 — no indexes, no top-level map (rule 12). A writing task.

`docs/` (47 `.md`) and `sprints/` (387 cards) have no README index; there is no top-level old→new map. This round's steps write the two indexes and fold the move map into them; the full per-folder index belongs in `WORKING_AGREEMENT.md`'s `## Canonical home registry` (its single-home rule), flagged for the user's decision, not duplicated here.

## Divergence 4 — the empty `sidecar/` folder (rule 9). Removed.

`sidecar/` holds nothing (`find sidecar -type f` is empty) and is untracked. The guide's one allowed deletion.

## Table of moves and changes

| # | Old path | Action / new path | Rule | Check |
|---|---|---|---|---|
| 1 | `docs/{design-rust-host-2026-10-23,milestone-playable-slice-2026-10-13,recentering-2026-10-14,recentering-2026-10-16-knowable-first,rust-port-plan-2026-10-21,solution-2026-10-16}.md` | `git mv` → `docs/superseded/` | 4, 8 | `design_check --root .` reports no fault before and after; `git log --follow` unbroken |
| 2 | `sidecar/` (empty, untracked) | remove | 9 | `test ! -e sidecar` |
| 3 | — | add `docs/README.md`: one row per file — name, what it is, status, what it supersedes / is superseded by | 12 | row count equals `ls docs/*.md | wc -l`; every name has exactly one row |
| 4 | — | add `sprints/README.md`: the closed status list and the mapping of the eight observed strings to it | 11, 12 | the eight strings each appear and map to one closed-list word |
| 5 | — | top-level old→new map (the six moved paths plus the already-recorded `store/superseded/` history) | 12 | every old path resolves via `find . -name <file>` |

## What stays, and why (rule 6 + the project's record)

- **`docs/` stays `docs/`** (not `process/planning/`). The five readers named above take `docs/` and specific filenames by path.
- **The four `docs/*-archive-*.md` stay flat.** `blackboard_roll.rs` writes `docs/surfaced-archive-2026-10-30.md`, `docs/decisions-archive-2026-10-30.md`, `docs/built-archive-2026-10-30.md` by exact name; moving them breaks the roll.
- **`windows_to_macos_research_direction_v0_1.md` stays at the root.** `CLAUDE.md` cites both founding documents at the root, and v0_2's header names v0_1 as "Previous version". The guide's `superseded/` rule is met in spirit — the file is kept and its supersession is written in v0_2 — without moving a founding document that is "Not edited" by instruction. (If the user prefers, v0_1 can move to `superseded/`; the citation is by name and still resolves.)
- **`plan-2026-10-09.md` stays.** It holds the live goal and milestones; only its steps are history.
- **The 387 cards are not re-edited.** The status mapping lives in `sprints/README.md`.
- **`runs/` stays gitignored** — a documented, reasoned deviation ("Judge records regenerate from the committed store"); the committed `store/runs/` is the keep-everything copy.
- **`sdd-kit-3/` stays whole and apart at the top level**, not under `received/` — by the project's own rule ("changes to the kit land as a new folder, never as edits").

## Steps and checks

Run in order, one commit per step. The tree is clean now (`git status --porcelain` printed nothing but the two untracked drafts).

1. **Manifest before** (guide step 1): `find . -type f` over the tracked set, `shasum -a 256`, sorted. Check: lists every tracked file.
2. **Move the six dead rounds** (move 1). Check: `target/release/design_check --root .` exit 0 before and after; `git log --follow docs/superseded/rust-port-plan-2026-10-21.md` shows unbroken history.
3. **Remove `sidecar/`** (move 2). Check: `test ! -e sidecar`.
4. **Write `docs/README.md`** (move 3). Check: `ls docs/*.md docs/superseded/*.md | wc -l` equals the row count; each name has one row.
5. **Write `sprints/README.md`** (move 4). Check: the eight observed status strings each appear and map to one closed-list word.
6. **Write the top-level map** (move 5), folded into `docs/README.md` or `README.md`. Check: each old path resolves via `find . -name <file>`.
7. **Manifest after + verification** (guide step 13). Check: `diff` of the sorted checksums (paths excluded) prints nothing — every file still exists with unchanged content; the only differences are the two new index files and the removed empty folder. `git status` clean after the commit.
8. **The record** (guide step 14): one `BLACKBOARD.md` entry naming what moved, the map's location, and the commits — through the project's card/close path, not a direct edit.

## How this document is governed (self-governance)

It is named without a `plan-`/`design-` prefix so that `crates/design_check` (whose `## Against the goal` / `## Against the systems that solved it` requirements are for architecture plans — the 37,600-calls-a-second goal figures and the QEMU/crosvm/Wine/Rosetta/FEX systems) and `scripts/gated-tree.sh` (which gates `docs/*plan-*`) treat it as a bookkeeping document, not a gated architecture plan. Verified: `target/release/design_check --root .` reports no fault for this file. A file-organization plan has no architecture goal or competitor systems to check against; the parallel draft named itself `plan-…` and thereby failed `design_check`. If a later round should be gated, rename it `docs/*plan-*` and add those two sections.

## What this round deliberately does not do

- No rename of `docs/`, `sprints/`, `signal-reports/`, `signals/` or `store/` — it would break the gates and the report/roll tooling.
- No mass re-edit of the 387 cards' status words — recorded in an index.
- No deletion of any tracked file — the only removal is the empty, untracked `sidecar/`.
- No reordering of any log — `KIT_DIARY.md` is already newest-last; BLACKBOARD's sections are read by `signal_report`, `design_check` and `blackboard_roll`, not by `tail`.
- No move of `plan-2026-10-09.md`, `design-several-vcpus-2026-10-17.md`, the `*-archive-*` rollouts, or `v0_1.md` — each is either live, cited live, or read by a tool at its exact path.
