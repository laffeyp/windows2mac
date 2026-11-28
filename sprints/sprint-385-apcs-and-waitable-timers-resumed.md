# Sprint 385 — APCs and waitable timers, Sprint 370 resumed against the laptop's rows

```yaml
---
id: 385
status: active
phase: 6
pass_kind: functional
---
```

## scope

Sprint 370 closed partial at the stop of 2026-11-27 (`sprints/sprint-370-apcs-and-waitable-timers.md`, its result):
its probe ran on the laptop, `store/probe-runs/lap-20261127T210820791Z-b5a7cf3d/` (three bodies, 20 rows each,
Windows 11 25H2 build 26200), and its unfinished services (QueueUserAPC, CreateWaitableTimerA, SetWaitableTimer,
ids 307-309, the id pin over 309 rows; 8 files) are kept at tag `sprint-370-at-stop` (e5aa03f9d, also `stash@{0}`).
The Decision "The order after the stop" puts it after the re-takes, which closed at Sprint 384. This card finishes
Sprint 370's scope, one concept: the asynchronous procedure calls the alertable waits deliver, and the waitable
timer that queues one, held to the laptop's rows.

- **The checks first.** `crates/guest_runtime/src/api_ids.txt` still ends at id 306 (SignalObjectAndWait), and
  `probes/apcs_and_waitable_timers` is unchanged since the tag (`git diff sprint-370-at-stop HEAD --
  probes/apcs_and_waitable_timers` empty), so the laptop run's `probe.sha256` is the probe the tree builds; the card
  states both as checked. If the probe changed, the card waits on a laptop run, which waits on the user's Smart App
  Control answer.
- **The work.** The tag's own change (`git diff sprint-370-at-stop^ sprint-370-at-stop`, 8 files) applied onto HEAD,
  conflicts resolved against what Sprints 371-384 changed; the stash is left in place, not dropped. Then Sprint 370's scope as written:
  the four alertable waits (SleepEx, WaitForSingleObjectEx, WaitForMultipleObjectsEx, SignalObjectAndWait) deliver a
  queued APC in FIFO order and return WAIT_IO_COMPLETION (192); an unalertable wait runs none; the waitable timer,
  manual-reset and synchronization, named and unnamed, relative and absolute due times and a period, re-set and
  cancelled; SetWaitableTimer's completion routine queued to the setting thread.
- **The contract.** `contracts/windows.sync.apcs_and_waitable_timers/0.1.0.json` (the form of
  `windows.sync.named_objects`) from the laptop run's three bodies; rows the laptop's bodies give differently are
  dropped by a named row rule, as `windows_laptop_rows` does. The probe joins `store/family_runs/joined-2026-11-27.tsv`,
  held on one vCPU and two.
- **The forty-fourth review's items** (amended at grading, reviewer-4's sixty-second review, Medium 1). BLACKBOARD 59
  took that review's Medium "into card 370 ... it resumes with that work", but card 370's committed text holds none of
  its four items. The tag's code holds two: the APC queue under `W2M_HELD(sync)` and the routines run through
  `w2m_call_guest`'s frame. This card adds: (a) the wait's end order as a stated, tested property, the wait's state
  cleared, the routines run FIFO, then 192 returned, with a plant returning 192 before the routines run; (b) a
  w2m-only two-vCPU judge queueing 10,000 APCs from one vCPU to a thread in an alertable wait on the other, every one
  delivered, FIFO per thread, each wait returning 192, with a plant taking the queue outside `sync` (the family run
  queues one APC per row and cannot see a lost or reordered one); (c) the nested-wait rows, an APC routine that itself
  makes an alertable wait, named below as waiting.
- **Not here:** the timer queues and registered waits, the completion ports, the class's thread and module calls; the
  nested-wait rows, which the laptop run's 20 rows (apc.self to timer.named) do not hold: adding them changes the
  probe, which needs a laptop run, which waits on the user's Smart App Control answer.

## prerequisites

- 384 (closed)

## context_files

- `sprints/sprint-370-apcs-and-waitable-timers.md` (its scope, contracts and result), tag `sprint-370-at-stop`.
- `store/probe-runs/lap-20261127T210820791Z-b5a7cf3d/`, `probes/apcs_and_waitable_timers/` (source, `expected.jsonl`).
- `tools/guest_runtime/sync_objects.c`, `threads.c`, `processes.c` 180-260, `runtime.h`,
  `crates/guest_runtime/src/services.rs`, `api_ids.txt`, `crates/w2m_vm/src/kernel.rs`.
- `contracts/windows.sync.named_objects/0.1.0.json`, `store/family_runs/joined-2026-11-27.tsv`,
  `crates/w2m_vm/tests/family_runs.rs` 1-120.
- `grep -n "G3 met at Sprint 368\|The runtime's API ids fixed\|The order after the stop\|The values only the runner holds" BLACKBOARD.md`.
- `WORKING_AGREEMENT.md` lines 137-266 and 301.

## signal contract

### Emits

- None: services and a family run; no emit site changes. The family's run records are held to its contract.

### Invariants

- Every run as held: the batch run on one vCPU and two (G3, and the runner-only count at 5), the 274 family runs, the
  guests, the exit ledger. No id in `api_ids.txt` below 307 moves. A guest that never queues an APC sees every wait
  answer as before. No Windows run.

## artifact contract

### Files modified

- The tag's 8 files, the new contract, `joined-2026-11-27.tsv`, their tests; file count recorded (`WORKING_AGREEMENT.md`
  301).

### Command exit codes

- `scripts/gates.sh` returns 0
- `target/release/signal_report --check` returns 0 on the tree

## observation contract

- **Expected values:**
  - Each function's Microsoft Learn page quoted with its URL and date, and the alertable-wait pages.
  - The laptop run's rows, and w2m's run of the probe held to them on one vCPU and two.
  - Every existing run as held; G3 on one and two vCPUs with its runner-only count; the stream's rows unchanged, or
    each changed row measured and the stored stream regenerated by its rule.
- **Planted faults:**
  - (1) An APC run at an unalertable wait: the family judge fails naming the unalertable row.
  - (2) A periodic timer not re-armed after its first expiry: the period row differs, or its run waits to its limit.

## done criteria

QueueUserAPC, CreateWaitableTimerA and SetWaitableTimer are served, the four alertable waits deliver APCs as the
laptop does, and the family is held to the laptop's rows on one vCPU and two; every other run is unchanged.

## self-review checklist

- [x] Scope names one verifiable property: APC delivery and the timer, held to the laptop's rows.
- [x] context_files cite Sprint 370, the tag, the laptop run, the sources and the Decisions.
- [x] Emits: none, with its reason.
- [x] Artifact contract gradable by command; file count recorded.
- [x] Observation contract: the laptop's rows on w2m, every run held; numbered plants.
- [x] One concept: APCs and the timer that queues them.

## result

(builder fills)
