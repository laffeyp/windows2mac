# Sprint 386 — The runtime word's waits measured by host request class (C2's measuring card)

```yaml
---
id: 386
status: done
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

- **Judge 3's count** (`run.rs`): at each `hvc #8` the run loop reads the runtime word's holder once
  (`monitor_code::runtime_word_holder`) and, when it is the requesting vCPU's owner, counts the request under its op in
  `Outcome::requests_under_word`, in every run, timed or not. `w2m-vm --game` writes it into the stop file after the
  exits, one row "requests under the word, <op>" an op; `batch_run.rs`
  `every_host_request_of_the_batch_run_is_made_under_the_word` holds the rows' sum to the `hvc 8` exits on one vCPU and
  on two. On one vCPU: 26 ops summing to 38,817, the run's `hvc 8` exits exactly (FILE_READ 31,389, FILE_STAT 1,428,
  VIRTUAL_ALLOC 1,114, FILE_LOOKUP 952, FILE_OPEN 675, VIRTUAL_FREE 665, FILE_CLOSE 658, VIRTUAL_QUERY 461, PROC 423,
  THREAD 391, MODULE 281, FILE_SIZE 188, FILE_WRITE 82, KERNEL 47 and 12 smaller). `store/batch_run/first-stop-2026-10-28.tsv`
  gained the 26 rows by `sed` and its header a Sprint 386 clause by a one-line `sed` (field counts 64 x 2 and 28 x 5 by
  `awk`). The one-vCPU call stream is the stored one's but rows 426 and 438, the varying cells; the untimed image and
  monitor code are unchanged (every change to them is inside `W2M_TIME_LOCKS` or `timed`).
- **The eighth word.** `monitor_code::RUNTIME_REQUEST` (MONITOR_DATA + 0x550) and, from the first amendment,
  `RUNTIME_SERVICE` (+ 0x558). In a timed run the host writes into the first, at each `hvc #8` made under the word, the
  request's class and call site (`run::request_word`: op in bits 7:0, the sub-request of THREAD, EXCEPTION and KERNEL in
  15:8, from bit 16 the call site's offset in the runtime image, `w2m_host`'s return address when the `hvc` is its own,
  else the `hvc` of the caller that inlined it); a timed bridge writes into the second its service, its thunk's index +
  1 (`guest::service_tag`). Both releases copy them into the entry's eighth word, the service in bits 63:48, and clear
  the request (`record_taking`, e + 56 and e + 62; `runtime.c` `word_released`, `e[7]`). `guest.rs`' test holds
  `W2M_WORD_REQUEST_OFF` and the C lines to the constants; `run::request_class_name` is held to `runtime.h`'s enums by
  `request_class_names_are_runtime_hs` (30 ops, 10 THREAD, 2 EXCEPTION, 13 KERNEL sub-requests).
- **The split** (`run::request_split`, `request_split_by`): each holding under its key, each wait under the keys of the
  other holdings that overlap it, by the overlapped ticks, the rest of a wait apart (`unoverlapped`: the host's own
  holdings, which the guest does not time, and the hand-over); keyed by class, by class and site, by service
  (`service_key`) or by holder (`holder_of`). Unit test `the_split_counts_a_wait_under_the_holdings_it_overlaps`.
- **The drain.** The game's two-vCPU batch run makes 66.4 to 67.9 million takings; the area holds 16,384. Drained at
  exits alone, the first timed run lost 33,446,943 of 66,510,140. `Guest::drain_runtime_word` drains under the word at an
  exit holding `DRAIN_AT` (4,096) and from a thread of the run every `DRAIN_PERIOD` (5 ms); lost after: 953 to 89,087 of
  about 66.7 million (0.001% to 0.13%), each named on stderr. The drain holds the run's lock 0.42% to 0.55% of a run,
  timed under its own kind and left out of card H's figure.
- **`GuestLock`.** `serve` returns `Held`, a guard that in a timed run reads the host's clock before the lock, after it
  and at its drop, by kind (`Held::of`), into `Outcome::guest_lock`; untimed it reads no clock.
- **The measuring runs.** `scripts/batch-run-record.sh <root> --vcpus 2 --runtime-word` (new flag: `w2m-vm --game ...
  --runtime-word build/batch_run/runtime-word-<record>.json`, the judge and ledger off, a baseline line; the run's split
  copied into the record's `sidecar/runtime-word.tsv`, which substrate keeps out of the record's frames, CRC and
  replay). Three runs, one after another, nothing else running: `store/runs/w2m-vm-game-1795885886000000000`,
  `-1795886091000000000`, `-1795886280000000000`, each COMPARISON_COMPLETED "conforms", `check_records` "1 records; 0
  violations". Ten scratch runs before them (five without the service tag, five with) gave the same order; their
  figures are not on record.
- **On the record** (each of the three, MEASUREMENT_RECORDED with `vcpus` 2, through `record::word_measurement_line`):
  `runtime_word_takings` (66,643,967 to 66,765,283); `runtime_word_hold_ns_p50/_p99` and `runtime_word_wait_ns_p50/_p99`
  in total (hold p99 1,417-1,500 ns, wait p99 1,250-1,292 ns) and by holder: service (60.7 million takings, busy 1.26%-1.27%,
  hold p99 458 ns, wait p99 behind it 2,208-2,250 ns), host_request (101,170-131,904, busy 1.90%-1.94%, hold p99
  401-473 us, wait p99 385-403 us), compile_install (276,000, busy 0.83%-0.84%, hold p99 29.7-29.9 us, wait p99 46.3-48.8
  us). The finer split is `store/batch_run/runtime-word-split-2026-11-28.tsv` (1,505 rows of 12 fields), written by
  `batch_record.rs` `the_stored_runtime_word_split_holds_its_records_totals` from the records' sidecars and held to them
  row for row, the sidecar's execution to the record's, and its total and holder rows to the record's values.
- **By host request class** (three recorded runs, min-max; wait = the ticks of other vCPUs' waits a class's holdings
  overlap): FILE_READ 31,214-31,270 holdings, busy 0.20%, wait p99 349-353 us, wait 221.6-223.1 ms; VIRTUAL_FREE 666-669,
  wait p99 776-784 us, 16.0-25.8 ms; VIRTUAL_ALLOC 1,116-1,119, busy 0.37%, p99 1.86-1.90 ms, 15.6-18.7 ms; FILE_OPEN
  669, busy 0.63%, p99 527-578 us, 14.9-15.4 ms; FILE_STAT 1,428, p99 314-436 us, 6.0-7.4 ms; FILE_LOOKUP 273, p99
  180-193 us, 2.3-2.5 ms; THREAD/CONTEXT 57-29,586, p99 up to 29.0 ms, 0-72.8 ms (the GC's suspensions, varying by run);
  THREAD/STACK_GROW 167, p99 14.9-19.5 us, 0.6-0.7 ms; MODULE, FILE_CLOSE, FILE_WRITE, THREAD/CREATE, PROC, MODULE_AT,
  FILE_SIZE, EXCEPTION/CAPTURE_XMM under 0.8 ms each; THREAD/WAKE (86,912-88,354 lock serves) and the KERNEL classes no
  wait. No request ("none"): busy 3.30%-3.32%, wait p99 12.5-12.7 us, 561-576 ms.
- **By service, the critical sections', SRW locks' and condition variables'** (same runs): LeaveCriticalSection
  2.32 million takings, busy 0.164%-0.166%, 131,822-137,097 waits, wait p99 833 ns, 22.6-23.5 ms; EnterCriticalSection
  2.07 million, busy 0.055%-0.057%, 75,094-80,105 waits, p99 1.79-1.83 us, 7.95-8.33 ms; TryEnterCriticalSection 259,388-
  260,411, p99 500-625 ns, 0.09-0.10 ms; WakeAllConditionVariable 343, p99 3.5-31.0 us over 7-10 waits, 0.002 ms; the SRW
  lock calls (4,774-4,805 each), the initializations and DeleteCriticalSection under 0.01 ms each;
  SleepConditionVariableSRW, SleepConditionVariableCS and WakeConditionVariable not called. The family: busy 0.22%-0.23%,
  31.5, 31.9 and 30.6 ms.
- **`GuestLock` by kind** (same runs): busy 2.12%-2.13% of the run without the drain; every kind's wait p99 at most 208 ns;
  holds: the exit's diagnostics 243,000-275,000 serves, hold p99 9.7-11.4 us; a thread taken 167,000-169,000, 11.3-11.7
  us; turn start, 2.9-3.1 us; hvc 12, 3.5-3.7 us; hvc 8 by class: FILE_OPEN 675 serves, hold p99 47.9-48.6 ms, busy 0.60%;
  VIRTUAL_ALLOC 1.48-1.52 ms, busy 0.36%; VIRTUAL_FREE 789-797 us; FILE_READ 95-100 us, busy 0.15%; THREAD/WAKE 15.8-16.1
  us, busy 0.20%; hvc 10 or 11 544 serves, 1.65-1.69 ms. Waits in all: 29.5-31.2 ms a run.
- **The order the measurement gives** (by card, the waits its classes' holdings overlap, three recorded runs; the design's
  bounds per class, busy above 5% or p99 wait above 10 us): the prerequisites 1, 3, 2, then card 4 first of the release
  cards (37.9, 46.0, 105.9 ms; its VIRTUAL_ALLOC and VIRTUAL_FREE above the bound), then above a bound, largest first:
  **card 8** (file position; FILE_READ, FILE_WRITE, SetFilePointerEx's FILE_SIZE: 222.1-223.4 ms), **card 7** (the file
  table's slots: 17.6-18.1 ms), **card 5** (names' buffers, FILE_STAT: 6.0-7.4 ms), **card 6** (module buffers: 0.33-0.59
  ms); below both bounds, largest first: **the critical sections', SRW locks' and condition variables' design** (30.6-31.9
  ms, busy 0.23%, p99 under 2 us but WakeAll's few), **card H** (GuestLock: 29.5-31.2 ms, busy 2.1%, p99 at most 208 ns;
  below the critical sections' in all three recorded runs and in 4 of 5 scratch runs), **card 9** (no wait in the three;
  one MapViewOfFile wait of 574-654 us in 2 of 10 scratch runs), **card 10** (no wait in any run), **card 11** (no class
  of it reached); card 12 last. Classes waiting at all: the file, virtual-memory, module and thread classes above; none of
  KERNEL, THREAD/WAKE or MAP_VIEW in the recorded runs. The compile site (compile_install, 213-222 ms) and the no-request
  holdings (561-576 ms) wait more than any card but card 8, and are C3's and the word's own role, not C2's.
- **Plant 1** (the releases leave the eighth word unwritten: the stores to e + 56 and e + 62 deleted from
  `record_taking` and `e[7] = ...` from `runtime.c`, one-line `sed`s, backed up to `plants/386/`, restored by `cp`, `cmp`
  equal), `run_loop.rs` `the_splits_request_holdings_are_held_to_the_requests_under_the_word`, 3 of 3 runs on the final
  record_taking: "sleeper on 1 vCPUs: the split puts no holding under any request class while 8 requests were made under
  the word: the releases left the takings' eighth word unwritten". Each release alone, on the first form: the monitor's
  "left: {30: 2} right: {1: 2, 30: 5}", the C's "left: {1: 2, 30: 3} right: {1: 2, 30: 5}" (the holdings by op against
  the requests made under the word but ExitProcess's).
- **Plant 2** (a stored split row changed: `w2m-vm-game-1795886091000000000`'s holder host_request wait p99 + 1), the
  totals judge: "w2m-vm-game-1795886091000000000: store/batch_run/runtime-word-split-2026-11-28.tsv's totals and holders
  against its record's". **Plant 3** (main's plant A again, the first class row's hold p99 1208 to 1209), 3 of 3 runs:
  "w2m-vm-game-1795885886000000000: store/batch_run/runtime-word-split-2026-11-28.tsv's row 0 of the record against its
  sidecar/runtime-word.tsv's". Each restored by `cp`, `cmp` equal.
- **Gates:** `scripts/gates.sh` exit 0 in 642 s at 17:50:43Z, root=709760d37, sprint 386, base=56f72ad24; 516 tests
  passed. G3: "the Rust host's 10513 calls: conforms, 0 defects ... 25 values Windows varies, 5 of them w2m shares with
  runner runs alone"; on two vCPUs "10582 calls: conforms, 0 defects ... 24 values Windows varies, 5 of them". Earlier
  passes at 16:55:42Z (627 s) and 17:32:51Z (630 s) on trees before the amendments; three runs stopped by the builder
  for amendments (rows kept, no pass row).
- **Files** (15 and three record directories, over 10: one concept, the measurement, in the design's three files and
  their tests, the record's writer, the measuring script and the measurement's stored outputs; a split would leave a
  record with no judge or a judge with no record): `crates/w2m_vm/src/{run.rs, monitor_code.rs, guest.rs, record.rs,
  bin/w2m-vm.rs}`, `tools/guest_runtime/{runtime.c, runtime.h}`, `crates/w2m_vm/tests/{run_loop.rs, batch_run.rs,
  batch_record.rs}`, `scripts/batch-run-record.sh`, `signals/proposals.json` (P33, P34 open),
  `store/batch_run/{first-stop-2026-10-28.tsv, runtime-word-split-2026-11-28.tsv}`, `store/runs/w2m-vm-game-{1795885886,
  1795886091, 1795886280}000000000/`, `WORKING_AGREEMENT.md` (the registry row of the runtime word's timing).
- **Decisions** (agent-resolved, 2026-11-28):
  - The eighth word carries the request's class and call site, not the op alone, and the service tag beside it. Grounds:
    project — the design's release cards are by site (its tables' rows), and FILE_READ, FILE_OPEN, FILE_CLOSE, FILE_SIZE,
    MODULE_PATH, THREAD/EXIT_CODE and THREAD/STACK_GROW are each made from sites of two cards; the card's amendment asks
    the services' split; SDD — AGENTS.md "Resolve-and-record"; practice — the call site measured, not inferred from the
    traced calls, which cover 10,500 of 110,000-196,000 requests. Revisit if: a card moves a request to a new site.
  - The timing area drained at exits and every 5 ms in the game's timed run. Grounds: project — the first run lost 50%
    of its takings; SDD — Addendum B4, "verify the verifier"; practice — n/a. Revisit if: a run loses above 1%.
  - A card's measured wait is the ticks of other vCPUs' waits its classes' holdings overlap; a class's bound read on its
    p99 over those waits and its busy share, per run. Grounds: project — the design 333-341; SDD — n/a; practice — n/a.
    Revisit if: a release card's gate measures its wait otherwise.
  - The record: runtime_word_takings in total (E15 puts holder on the four hold and wait metrics alone), the hold and
    wait metrics by the holders the guest timing sees, host_request, service and compile_install; turn_start and spin are
    the host's takes, which the guest does not time, and the switch stub's takings carry no holder; GuestLock's figures
    in the stored split, since E16 puts `lock` on every lock_* line and enum:lock names only the service table's leaf
    classes (P31); the class and service split in the stored split, held to the records; P33 (PAYLOAD_FIELD_PROPOSED,
    request_class and service) and P34 (ENUM_EXTENDED, lock += run) left open. Grounds: project — signals/0.14.json's
    MEASUREMENT_RECORDED note (no variant form on runtime_word_*), E15, E16, Sprints 357-358; SDD — AGENTS.md hard rules
    2 and 6, KIT_DIARY #115; practice — n/a. Revisit if: a card needs the class split on the record (P33's revisit).
  - The order above, as measured. Grounds: project — the Decision "Every C2 card is built; the measurement sets their
    order", the design 330-341, 363-396; SDD — n/a; practice — n/a. Revisit if: G5's or G6's runs (four and six threads)
    are measured, as the design's revisit asks.
