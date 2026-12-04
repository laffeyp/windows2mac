# Sprint 388 — The request server's record per vCPU thread (C2's prerequisite card 3)

```yaml
---
id: 388
status: done
phase: 6
pass_kind: functional
---
```

## scope

Sprint 386 measured the order of the C2 cards: prerequisites 1, 3 and 2, then the release cards (the Decision "The
runtime word measured by request class, and the C2 cards' order"). Sprint 387 built card 1, each vCPU's own transport
page. This card is card 3 of `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` (382-388), one concept:
a child process's host requests reach the server on a record per vCPU, where today one record serves a child.

- **The records.** Words 910 to 973 of each child's slot, one record a vCPU; a `Client` posts on its own vCPU's
  record, and the `Server` serves each posted record (`crates/w2m_vm/src/cross_process.rs`; `host_request.rs`'s
  `child_request` passes the vCPU). It comes before any child's KERNEL 33 request lets its word go.
- **No run changes.** The runtime word is still held across every request, so the stream, the stop counts and every
  answer stay as held; any changed row is measured by its own batch run and named.
- **Between-sprint commits named.** This card's commit names `6ccc41fd2` (the documents reorganized into
  `docs/superseded/` with two indexes) and `e0559f596` (the first runbook) in `signal_report`'s `BETWEEN_SPRINTS`, and
  carries the runbook's round 2, `RUNBOOK-2026-12-03-w2m-r2.md`, with round 1 moved to `docs/superseded/`.
- **Not here:** card 2 (the host serving a request by what it touches), any release of the word.

## prerequisites

- 387 (closed)

## context_files

- `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` (the prerequisites 363-389; grep "Client", "Server",
  "910").
- `crates/w2m_vm/src/cross_process.rs`, `crates/w2m_vm/src/host_request.rs` (`child_request`), the Sprint 363
  two-process test (grep "PIPE_WRITE" in `crates/w2m_vm/tests/`).
- `RUNBOOK-2026-12-03-w2m-r2.md`, `docs/step-6-census-2026-10-30.md` (C2, C4).
- `grep -n "The runtime word measured by request class\|What C2 buys\|The order while the Smart App Control answer is pending" BLACKBOARD.md`.
- `WORKING_AGREEMENT.md` lines 137-266 and 301.

## signal contract

### Emits

- None declared: the request records' place changes, not what any run records; the gates' runs judge it.

### Invariants

- Every run as held: G3 on one vCPU and two with its runner-only count at 5, the 275 family runs, the guests, the exit
  ledger, the stored stream and stop counts. No answer the game receives moves. No Windows run.

## artifact contract

### Files modified

- `crates/w2m_vm/src/cross_process.rs`, `crates/w2m_vm/src/host_request.rs`, their tests; the card commit's
  `crates/signal_report/src/main.rs` (`BETWEEN_SPRINTS`), `RUNBOOK-2026-12-03-w2m-r2.md`, `README.md`,
  `docs/README.md`; file count recorded (`WORKING_AGREEMENT.md` 301).

### Command exit codes

- `scripts/gates.sh` returns 0
- `target/release/signal_report --check` returns 0 on the tree

## observation contract

- **Expected values:**
  - Sprint 363's two-process test with two writer threads in the second process, 10,000 PIPE_WRITEs each, each
    writer's bytes tagged: every writer's stream read whole and in order, on one vCPU and two.
  - Every existing run as held; G3 with its runner-only count.
- **Planted faults:**
  - (1) Both threads post on record 0: the order check or an answer fails, its text quoted.

## done criteria

A child's host requests are posted and served on a record per vCPU, the two-writer test reads every stream whole and in
order, every run is as held, and the plant is caught.

## self-review checklist

- [x] Scope names one verifiable property: a request record per vCPU in each child.
- [x] context_files cite the design's card 3, the code, the test it extends and the Decisions.
- [x] Emits: none, with the reason.
- [x] Artifact contract gradable by command; file count recorded.
- [x] Observation contract: the two-writer test, the runs held; a numbered plant.
- [x] One concept; the design's two files, with the card commit's bookkeeping named.

## result

A child's KERNEL 33 requests now post on a request record per vCPU, and the runtime word is still held across every
request, so no run changed.

- **Where each vCPU's record lives.** `cross_process.rs`: words 910 to 973 of the child's slot, eight words a record
  (`R_STATE`, `R_ARGS` four words, `R_RESULT`, `R_SECOND`, `R_WOKE`), `MAX_VCPUS` (8) records, `record(slot, vcpu, w)`;
  the slot's old ARGS, RESULT, SECOND, WOKE and REQUEST words are gone, and the slot keeps STATE and MESSAGE for the
  child's end and stop alone. `Client::request(vcpu, a)` posts on that vCPU's record; `serve_posted` serves each
  posted record, then each slot message, under `kernel`, one at a time. `VcpuPages` gains `index` (0 for
  `VcpuPages::FIRST`, `k` for `private_chain(k)`), and `host_request.rs`'s `child_request` passes
  `guest.served.vcpu.index`. Files changed: 4 (`cross_process.rs`, `host_request.rs`, `lib.rs`, `guest.rs`).
- **The two-writer test.** `two_writer_threads_of_another_process_each_arrive_whole_and_in_order_on_their_own_records`:
  the second process runs two writer threads, writer `k` on vCPU `k`'s record, 10,000 PIPE_WRITEs each, each byte
  tagged with its writer in the top bit; the reader splits what it read by tag and holds each writer's stream whole
  and in order. Result: 505,000 bytes each, every request made, medians 8,000 and 7,875 ns, p99 57,250 and 55,667 ns.
  The one-writer tests (the original and the paused-answer one) are the one-vCPU case, on record 0, and pass.
- **Runs held.** `scripts/gates.sh` exit 0 in 654 s (`store/gates/passes.tsv`, root=dfc65944d); 350 nextest tests
  passed; G3: "the Rust host's 10513 calls: conforms, 0 defects ... 25 values Windows varies, 5 of them w2m shares with
  runner runs alone", on two vCPUs "10477 calls: conforms, 0 defects ... 5 of them"; the stored stream, stop counts,
  family runs, guests and exit ledger held.
- **Plant 1** (both threads post on record 0, `Client::request` given `let vcpu = 0;`): caught in 13 of 13 runs, each
  failing "the pipe not broken after 120 s". It shows as a hang to the test's 120 s limit, not as an out-of-order read:
  two writers on one record leave one writer waiting on an answer the other consumed. The loop was stopped at 13 of
  the planned 20 on the supervisor's word. Restored by removing the line with the Edit tool, not by cp: the backup of
  the file in `plants/388/` is the pre-card original and would have dropped the work (the edited copy is
  `plants/388/cross_process.rs.edited`).
- The supervisor's own plant, a second form of plant 1 (every child answer written to vCPU 0's record, `cross_process.rs` 646): caught,
  "writer 0: the bytes read against the bytes written".
- **Blind spot, recorded.** A plant of `child_request` passing record 0 instead of `served.vcpu.index` reaches no
  judge: the word is held across each request, so two threads of a child never overlap in a game run, and no test
  makes two vCPUs of a child request at once. It becomes catchable when a release card lets the word go across a
  child's KERNEL 33.

Decisions:

- Agent-resolved. Question: the "one vCPU and two" of the observation contract. Decision: one vCPU is the one-writer
  tests (record 0), two is the two-writer test (records 0 and 1). Grounds: project, the card's observation contract;
  SDD, WORKING_AGREEMENT 300 (a plant names its reach). Revisit if: a card runs a child's two threads on two vCPUs at
  once through the game.
- Agent-resolved. Question: where a request's `woke` word lives. Decision: the record's eighth (spare) word, since one
  slot-level word shared by two in-flight requests would be overwritten. Grounds: project, the design's card 3 ("eight
  words each ... one spare"). Revisit if: a record needs the spare for another word.
- Agent-resolved. Question: the reader's limit. Decision: 120 s, down from 600 s, since the writers take about 2 s and
  a plant that hangs would otherwise cost 10 minutes a run. Grounds: project, the measured 0.83 s test time. Revisit
  if: a loaded gates run nears the limit.

COMPREHENSION_AFFIRMATION: not first session; not written.
