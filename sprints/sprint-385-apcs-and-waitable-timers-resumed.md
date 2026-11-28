# Sprint 385 — APCs and waitable timers, Sprint 370 resumed against the laptop's rows

```yaml
---
id: 385
status: done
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

- **The checks first, both held.** `api_ids.txt` ended at 306 (SignalObjectAndWait) at HEAD 3811197af, and
  `git diff sprint-370-at-stop HEAD -- probes/apcs_and_waitable_timers` printed nothing: the laptop run's
  `probe.sha256` (4d655151...b950) is the binary the tree builds, stored under `store/binaries/` and in the walk fixture
  since the stop. No Windows run was made.
- **The tag applied.** `git diff sprint-370-at-stop^ sprint-370-at-stop | git apply --3way` applied all 8 files cleanly
  onto HEAD; `stash@{0}` is left in place. Run on the laptop's binary, the tag's code differed from the laptop's rows in
  two, on one vCPU and two alike: `apc.signaled` ("wait":0,"ran":0,"drain":192 where the laptop gives 192, 1, 0) and
  `apc.invalid` ("ended":1,"ended_error":0 where 0 and 31).
- **Three fixes to the tag's code** (`tools/guest_runtime/sync_objects.c`): (1) every alertable wait not granted takes a
  due APC before it reads its objects' state (`wait_one`, `wait_one_held`, `wait_any`, `wait_any_held`, `wait_all`,
  `wait_all_held`), so a signaled object is left as it is and the wait answers 192, as row `apc.signaled` shows;
  (2) QueueUserAPC to another thread reads the thread's end, queues and readies it in one holding of the runtime word,
  which W2mThreadEnd's bridge holds through `w2m_apcs_ended`, and an ended thread answers 0 and ERROR_GEN_FAILURE (31),
  row `apc.invalid`; (3) `apcs_start` holds the runtime word around the APC frame and the first guest call: the CALL
  stub's page (`guest_calls.c` `w2m_guest_stubs`, asked of the host at a process's first guest call) and the frame's
  stack grow are host requests, and a guest whose first APC ran from WaitForSingleObjectEx, a bridge of lock class
  sync objects, stopped the host on "a served exit's lock taken without the runtime word" (op 31 sub 1, found by the
  new guest below; the probe's first APC ran from SleepEx, whose bridge holds the word). With them, three paths that
  follow a park clear both deadline words (`wait_over`), where the tag cleared `wait_deadline` alone and left a timer
  APC's `wait_timeout` for the next wait.
- **The contract and the tables.** `contracts/windows.sync.apcs_and_waitable_timers/0.1.0.json`, its 20 rows made by
  `jq` from body-1 and equal to it line for line, the three bodies byte for byte alike (sha256 63dc9be2...9947); every
  cell `expected.jsonl` states (all but 17 silent) agreed with the laptop. No row rule: the bodies do not differ, and
  w2m gave body-1 byte for byte on 12 runs (6 on one vCPU, 6 on two) before the gates. `joined-2026-11-27.tsv` gained
  the family's row by printf, `known-2026-10-29.tsv` the row `family_known` prints for it (every import answered, rule
  raw). The judge: 273 of 275 family runs conform, 69 of 70 families in every run; on two vCPUs 275 of 275 held as on
  one, 273 conforming.
- **The forty-fourth review's items** (the amendment). (a) and (b) are `tests/data/timed_waits/apc_delivery` (built
  `x86_64-w64-mingw32-gcc -O1 -nostdlib -Wl,-e,start -Wall -o apc_delivery.exe apc_delivery.c -lkernel32`, GCC 16.2.0)
  and its judge `run_loop.rs` `the_apc_guest_delivers_every_apc_fifo_each_wait_192_on_one_vcpu_and_two`, one run on one vCPU and
  20 on two, and its line in `store/batch_run/first-stop-2026-10-28.tsv` for the gates' guest step. The end order: a
  worker parked in WaitForSingleObjectEx(never, INFINITE, TRUE) gets APC 1, which queues 2 and 3 to its own thread and
  makes an unalertable 20 ms wait; "end: order 123 inner 258 wait 192 calls 3", the inner 258 showing the outer wait's
  INFINITE deadline cleared before the routines ran. The sleep: a worker in SleepEx(5000, TRUE) with nothing queued
  gets one APC once asleep; "sleep: 192 calls 1 early 1", the routine run and the sleep ended in under 1000 ms
  (Microsoft Learn, SleepEx: "the function returns when either the time-out period has elapsed or when the APC function
  is called"). The flood: 10,000 APCs from the main thread to a worker in alertable INFINITE waits, at most 32
  outstanding (w2m's queue holds 64 and stops the run by name past it); "flood: delivered 10000 out_of_order 0 not_192
  0 queue_failed 0" on 21 of 21 runs, 232,677 to 232,873 instructions on two vCPUs, runs by vCPU about [10,050, 60].
  The judge holds delivery, FIFO and 192 for every APC on one vCPU and two; it does not hold the queue's lock (plant
  4). (c) stands under "Not here".
- **SleepEx** (main's grading of the one unlocked reader): the tag took the plain sleep for an alertable SleepEx with a
  finite time when a relaxed read found no entry queued to any thread. The sleep case above was written to show an APC
  queued during such a sleep left unrun; on the unfixed runtime it printed "sleep: 192 calls 1 early 1" on one vCPU and
  two: QueueUserAPC readies the sleeping thread, whose call is made again and reads the queue. Changed anyway, as
  ordered: every alertable SleepEx takes `w2m_sleep_alertable`, its check under `sync`, and `w2m_apcs_queued` is
  static, read by a thread's end alone, where a missed entry cannot leave a thread asleep past its APC (the end and
  another thread's QueueUserAPC to it each hold the runtime word). The game makes 128 SleepEx calls in the stream,
  every one alertable (96 of 0 ms, 32 of 9 ms, from row 5266), each answered 0: one batch run with the change moved
  none of them, only DefWindowProcW's 15 runtime addresses, 0x28 lower.
- **The word spans a thread's end** (reviewer-4, at grading): held by the source judge, no flag needed. QueueUserAPC
  to another thread reads its end and queues in one holding of the runtime word; W2mThreadEnd's bridge holds the word
  for its whole call. Its class is the runtime word (it is in no leaf list in `services.rs`), and a bridge of that
  class takes the word before its `blr` into the service and lets it go after (`crates/w2m_vm/src/guest.rs` 616-629,
  `word` then `take_runtime` / `release_runtime`). Inside, every C take finds the word held and lets go nothing
  (`tools/guest_runtime/runtime.c` 115-135: `w2m_take_runtime_word` answers 0 to the owning vCPU,
  `w2m_let_runtime_word_go(0)` stores nothing), so `w2m_mutexes_abandoned`'s `W2M_HELD(sync)` and its word's guard
  between `w2m_apcs_ended` and `host(W2M_THREAD_END, ...)` (threads.c 408-410) let go nothing. `scoped_locks.rs`
  `the_runtime_word_spans_a_threads_end_from_its_apcs_drop_to_the_hosts_end` holds the class in clock modes 0, 1 and
  2, the order of the two calls, and no take or release by hand between them. Its plants (14:54:00-14:54:09Z, each a
  one-line sed restored by `cp`, `cmp` equal): `w2m_let_runtime_word_go(1)` after `w2m_apcs_ended`, "left:
  [\"threads.c:408: w2m_let_runtime_word_go\"]"; W2mThreadEnd put in `NO_LOCK` for TlsSetValue, "W2mThreadEnd's
  bridge in clock mode 0 does not hold the runtime word".
- **The stored stream** (`store/batch_run/first-stop-calls-2026-11-28.tsv`, regenerated by its rule, a "# Sprint 385"
  line, the run of record record-1795877127000000000): 107 cells in 105 rows differ from Sprint 384's, every one a
  guest-runtime image address (GetProcAddress's RtlGrowFunctionTable answers from row 661, DefWindowProcW's column 10
  from row 2535), later by 0x3000, 0x2398 or 0x4e10 as the image grew; no return, last error, call or order moved,
  10,513 rows, the stop's counts the held ones. Measured one batch run a change: the tag alone (the same 107 cells),
  the two fixes (addresses alone), the word in `apcs_start` and the alertable SleepEx (DefWindowProcW's delta 0x2364,
  then 0x23c0, then 0x2398).
- **Plants**, each a one-line `sed`, the file backed up to the scratchpad's `plants/385/` and restored by `cp`, `cmp`
  equal; all four run again on the final tree, 14:47:41-14:51:44Z
  (`scratchpad/plants-385.sh`):
- **Plant 1** (an APC run at an unalertable wait: WaitForSingleObjectEx given 1 for its flag), the family judge:
    "row \"apc.unalertable\": ran_wait reference 0, target 1 (windows.sync.apcs_and_waitable_timers@0.1.0)".
- **Plant 2** (a periodic timer not re-armed: `timer_run`'s period branch never taken), the family judge:
    "row \"timer.periodic\": second reference 0, target 258 (windows.sync.apcs_and_waitable_timers@0.1.0)".
- **Plant 3** (192 returned before the routines run: `apcs_start` answering at its top), the APC judge: "apc_delivery:
    21 of 21 runs failed", each "output \"end: order 0 inner 0 wait 192 calls 0\\nsleep: 192 calls 0 early 1\\n\"" and
    a step-limit stop.
- **Plant 4** (QueueUserAPC's append outside `sync`, its guard declared unheld), the source judge
    `crates/guest_runtime/tests/scoped_locks.rs` `the_apc_queue_is_read_and_written_only_under_the_sync_objects_lock`:
    "sync_objects.c:1204: k32_QueueUserAPC napcs: if (napcs == APCS) {", then lines 1208-1209 for `apcs`, `napcs`
    and `apc_seq`; the guard judge beside it, "sync let go where it is not held, sync_objects.c:1205:
    W2M_LET_GO_EARLY(sync);". The new judge walks every function of `sync_objects.c` and names each token of the
    queue's state (`apcs`, `napcs`, `apc_seq`) where `sync` is held neither by a guard in scope nor on entry by every
    caller (the fixed point `judge` computed, factored out as `held_on_entry`); `w2m_apcs_queued`'s relaxed load at a
    thread's end is the one named unlocked reader. Unplanted, the three fields are read in six functions, every other
    one under the lock. Before it, the APC judge did not catch this plant: 0 of 126 runs failed: 3 judge runs
    of the guest as committed and 3 of a scratch build with a window of 60 and a spinning producer, each 21 runs,
    10,000 appends a run. The two-vCPU runs count 231,929 to 232,058 instructions, as one vCPU's 236,278, and the
    spinning producer added none: it never filled its window. Each QueueUserAPC to another thread makes two host
    requests under the word (the thread's exit code and the clock), so appends come far apart and the span the plant
    leaves unlocked, two stores, never met the worker's take. The judge holds delivery, FIFO and 192; it does not hold
    the lock.
- **Decisions** (agent-resolved, 2026-11-28):
  - An alertable wait with a due APC answers 192 before it reads its objects' state, on all four alertable waits.
    Grounds: project — the laptop's row `apc.signaled` (WaitForSingleObjectEx); practice — Microsoft Learn names no
    order (SignalObjectAndWait, updated 2024-02-22: "tests the object's state, checks for queued completion routines or
    APCs, and returns immediately"; Asynchronous Procedure Calls, 2025-04-15, silent). Revisit if: a laptop row with a
    signaled object and a queued APC on WaitForMultipleObjectsEx, SignalObjectAndWait or SleepEx answers otherwise.
  - QueueUserAPC to an ended thread fails with 31, its end read under the runtime word. Grounds: project — row
    `apc.invalid`; practice — Learn, QueueUserAPC (2025-07-01): "When the thread is in the process of being
    terminated, calling QueueUserAPC to add to the thread's APC queue will fail with (31) ERROR_GEN_FAILURE". Revisit
    if: a row queues to a thread as it ends.
  - The family's rows raw, no row rule. Grounds: project — the three bodies byte-equal and w2m's 12 runs equal to them;
    SDD — rows a rule drops only where a run shows them vary. Revisit if: a laptop run's body differs in a timing row.
  - Every alertable SleepEx takes the queue's path, `w2m_apcs_queued` read by a thread's end alone. Grounds: project —
    main's grading of the unlocked reader; the queue's design (`sync_lock`'s, its one unlocked read named in
    `scoped_locks.rs`); practice — Learn, SleepEx (2024-02-22). Measured: no game row moved. Revisit if: a laptop row
    shows an alertable sleep's 0 ms answer differing from a yield's.
  - The flood keeps at most 32 APCs outstanding. Grounds: project — `APCS` 64, past which the run stops by name; Learn
    states no limit. Revisit if: a game run queues more than 64 to one thread.
- **File count:** 17 (the tag's 8; the contract; the joined and known tables; the stored stream and the held stop
  file; `apc_delivery.c`, `.exe`; `run_loop.rs`; `scoped_locks.rs`), over 10 and one concept: the queue, the timer
  and their judges.
- **Gates:** `scripts/gates.sh` exit 0 in 610 s at 2026-11-28T15:04:42Z, root=7bea7b628, base=8fa8ab570, rust=all,
  511 tests passed (1 skipped). G3: "the Rust host's 10513 calls: conforms, 0 defects, 0 past the cut (0 for the
  frozen host's same rows), 0 scheduling, 25 values Windows varies, 5 of them w2m shares with runner runs alone"; on
  two vCPUs "the Rust host's 10478 calls on two vCPUs: conforms, 0 defects, 0 past the cut, 0 scheduling, 24 values
  Windows varies, 5 of them w2m shares with runner runs alone"; the batch runs 95 s and 174 s, `load_at_start` "load
  averages 2.52 2.72 2.64; busy: mds_stores 97%; other w2m: none". Earlier passes stand for nothing: 600 s at
  14:05:04Z (root=8f6472fae) before the amendment; 607 s at 14:31:58Z (root=844cb4041) before the source judge and
  SleepEx. Two runs were stopped at their batch-run step with no pass row: about 14:44Z, when main found the SleepEx
  read, and about 14:53Z, when the thread-end check changed `scoped_locks.rs`.
