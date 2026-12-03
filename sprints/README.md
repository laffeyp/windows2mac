# sprints/ — the task cards

*Current as of 2026-12-03.* 387 cards, `sprint-NNN-subject.md`, numbered in order and never reused. Each card
carries a `status:` field. `scripts/gates.sh` and `scripts/pre-commit.sh` read `^status: active$` to find the
card a run belongs to, so `active` is the one value tooling keys on.

This index does not re-edit any card: a closed card does not change (the reorganizing guide's rule, and the
`WORKING_AGREEMENT.md` edit discipline). It records instead the status strings in use and maps them to one
closed vocabulary, so the drift is written down in one place rather than carried in 387 files.

## The closed vocabulary

`pending`, `active`, `closed`, `closed-partial`, `reverted`, `withdrawn`, `superseded`, `parked`.

## The strings in use, and what each means (2026-12-03)

Eight distinct strings name six states. `done` and `closed` both mean the work finished; `closed (partial)`
and `closed-partial` are one state under two spellings; the two `closed (CI run …)` strings are `closed` with
a CI-run note that rule 11 would put on a separate `status_note:` line.

| String in a card | Count | Closed-vocabulary state |
|---|---|---|
| `status: done` | 270 | closed |
| `status: closed` | 97 | closed |
| `status: closed-partial` | 14 | closed-partial |
| `status: closed (partial)` | 2 | closed-partial |
| `status: closed (CI run 38088432347 success on 0f889e5, 2026-10-10)` | 1 | closed (note belongs on `status_note:`) |
| `status: closed (CI run 38084406263 success on dab6274, 2026-10-10)` | 1 | closed (note belongs on `status_note:`) |
| `status: parked` | 1 | parked |
| `status: open` | 1 | active/pending (not yet closed) |

Of 387 cards, 384 are in a terminal state (closed or closed-partial), one is parked, one is open, and none is
`active` — no card is booked to a run right now.
