# Sprint 386 — The runtime word's waits measured by host request class (C2's measuring card)

```yaml
---
id: 386
status: active
phase: 6
pass_kind: functional
---
```

## scope

The Decision "G3 met at Sprint 368, and the order after it" puts the 26 waits and threads of
`docs/unserved-declared-imports-2026-11-27.md` first, then C2's measuring card. Sprint 385 served the APCs and the
waitable timer from a stored laptop run; every other waits-and-threads family needs a new laptop probe run, and the
Decision "What waits on the user's answer on Smart App Control" holds each of them on the user's answer. None of the
26 is reached by the reference (each "reference calls 0"), so no G3 run stops on one. So this card takes the next item
of that order that waits on nothing: C2's measuring card, card M of
`docs/design-host-requests-off-the-runtime-word-2026-11-26.md` (347-362), which names "Sprint 369" for a card that
never ran (Sprint 369 served the named sync objects). One concept: where the two-vCPU batch run waits on the runtime
word, split by the host request class held when it waits.

- **Judge 3's count**, `Outcome::requests_under_word` by op, made here.
- **The runtime word's takings**, their holds and waits split by host request class: a taking's entry has eight words
  and the reader reads seven (`run.rs` 266-289); the eighth holds the op of the last request made inside the taking,
  which the host writes into a word of the requesting vCPU's monitor data page at each `hvc #8`, and both releases
  (`record_taking`, `monitor_code.rs`; `word_released`, `runtime.c`) copy into the entry. A wait whose span overlaps
  another vCPU's holding of class X counts under X; every vCPU reads the one virtual counter.
- **`GuestLock`'s hold and wait**: the host's clock read before `serve`'s lock, after it and at the guard's drop, by
  exit kind and, for `hvc #8`, by op, on the record beside `turn_start_ns`.
- **The critical sections', SRW locks' and condition variables' holds of the word** (amended at grading, reviewer-4's
  sixty-fourth review, Medium 1). The Decision "G3 met at Sprint 368, and the order after it" (BLACKBOARD 365) orders
  "C2's measuring card (which also times the critical sections', SRW locks' and condition variables' holds of the
  word)" and places "the design of the critical sections, SRW locks and condition variables keyed by guest address"
  by that measurement. So on the same two-vCPU runs: the runtime word's takings by the services of those classes
  (EnterCriticalSection, LeaveCriticalSection, TryEnterCriticalSection, AcquireSRWLock*, ReleaseSRWLock*,
  SleepConditionVariable*, WakeConditionVariable* and their kin, whichever the game calls), their holds and the waits
  they cause on other vCPUs, split as the host-request classes are, by service; the card states where that design
  falls in the measured order.
- **The measurement's use**: the release cards of the design (card 4 first, then the others) are ordered by the
  measured wait, largest first, every one built (the Decision "Every C2 card is built; the measurement sets their
  order"); this card states the order the measurement gives and names the classes the two-vCPU runs show waiting at
  all. It changes no answer the game receives.
- **Not here:** the prerequisites and release cards themselves; any change to what holds the word.

## prerequisites

- 385 (closed)

## context_files

- `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` (all of it; card M at 347-362, the order at 325-345,
  the prerequisites at 363-389, the release cards from 390).
- `crates/w2m_vm/src/run.rs` (the takings' reader 266-289, `Outcome`), `crates/w2m_vm/src/monitor_code.rs`
  (`record_taking`, the lock timing 227-266), `tools/guest_runtime/runtime.c` (`word_released`), `runtime.h` 394-468.
- `docs/step-6-census-2026-10-30.md` (C2, G3, G4), `crates/w2m_vm/tests/batch_run.rs` (G3's runs).
- `grep -n "G3 met at Sprint 368\|G4's budget weighed again\|Every C2 card is built\|What waits on the user's answer on Smart App Control" BLACKBOARD.md`.
- `WORKING_AGREEMENT.md` lines 137-266 and 301.

## signal contract

### Emits

- `MEASUREMENT_RECORDED` (amended at grading, reviewer-4's sixty-fifth review, Medium 1; KIT_DIARY #115: a step's
  measurement off the record), on each measuring run's record through `measurement_line_on` with `vcpus` 2, as
  Sprints 356 and 358 did: the vocabulary's own metrics (0.14) `runtime_word_takings`, `runtime_word_hold_ns_p50`,
  `_p99`, `runtime_word_wait_ns_p50`, `_p99`, split by `holder` (`service`, `host_request`, `compile_install`,
  `turn_start`, `spin`), and `lock_*` for `GuestLock`. The finer split, by host request class and by service, goes in
  `variant` if its note admits a class's name; if not, it is a typed vocabulary proposal (0.15) ratified in this card,
  or a Decision that keeps the class split in the card's text with the totals on the record, its grounds named. The
  Signal Report's round trip checks that the tag fired.

### Invariants

- Every run as held: G3 on one vCPU and two with its runner-only count at 5, the 275 family runs, the guests, the exit
  ledger, the stored stream (a run with the lock timing on is a scratch run; the gates' batch run is unchanged). No
  answer the game receives moves. No Windows run.

## artifact contract

### Files modified

- `crates/w2m_vm/src/run.rs`, `crates/w2m_vm/src/monitor_code.rs`, `tools/guest_runtime/runtime.c`, their tests;
  file count recorded (`WORKING_AGREEMENT.md` 301).

### Command exit codes

- `scripts/gates.sh` returns 0
- `target/release/signal_report --check` returns 0 on the tree

## observation contract

- **Expected values:**
  - On the batch run on one vCPU, judge 3's count equal to its `hvc #8` exits, every request being under the word
    today.
  - On G3's batch run on two vCPUs, three runs or more: the word's takings, holds and waits by request class, and
    `GuestLock`'s hold and wait by exit kind and op, each as a table with the runs' spread; the order of the release
    cards the measurement gives, largest wait first.
  - Every existing run as held.
- **Planted faults:**
  - (1) The releases leave the eighth word unwritten: the split puts no holding under any request class while the count
    is above zero, and the card's test, which holds the split's request holdings to the count, fails naming it.

## done criteria

The two-vCPU batch run's waits on the runtime word and on `GuestLock` are measured by host request class, the count of
requests under the word is held equal to the `hvc #8` exits on one vCPU, and the release cards' order is stated from
the measurement.

## self-review checklist

- [x] Scope names one verifiable property: the word's waits split by request class, measured.
- [x] context_files cite the design's card M, the code, the census and the Decisions.
- [x] Emits: none, with the reason.
- [x] Artifact contract gradable by command; file count recorded.
- [x] Observation contract: the count, the tables, the order; a numbered plant.
- [x] One concept; three files, as the design names them.

## result

(builder fills)
