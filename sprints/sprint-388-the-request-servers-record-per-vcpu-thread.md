# Sprint 388 — The request server's record per vCPU thread (C2's prerequisite card 3)

```yaml
---
id: 388
status: active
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

(builder fills)
