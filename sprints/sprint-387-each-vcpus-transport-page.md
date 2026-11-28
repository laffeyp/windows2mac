# Sprint 387 — Each vCPU's transport page (C2's prerequisite card 1)

```yaml
---
id: 387
status: active
phase: 6
pass_kind: functional
---
```

## scope

Sprint 386 measured the runtime word on two vCPUs and set the C2 cards' order (the Decision "The runtime word measured
by request class, and the C2 cards' order"): the prerequisites first, card 1, card 3, card 2, then the release cards.
This card is card 1 of `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` (369-374), one concept: each
vCPU has its own host-request transport page, where today one page serves a whole process (`PROCESS_VA +
TRANSPORT_OFF`, `crates/guest_runtime/src/layout.rs`; the census's C2).

- **The page.** `VcpuPages::transport` and `private` (`lib.rs`), `private_chain`'s 19th page (`guest.rs`), and the
  host's readers (`host_request.rs`, `run.rs`, `cases.rs`, `bin/w2m-vm.rs`): each request read from and answered on the
  requesting vCPU's own page. `runtime.c`'s comment naming the page as the vCPU's own is made true, and the guest
  runtime's writes go to the page of the vCPU it runs on.
- **No run changes.** The runtime word is still held across every `hvc #8`, so the stream, the stop counts and every
  answer stay as held; any changed row is measured by its own batch run and named.
- **Not here:** card 3 (the request server's record per vCPU thread), card 2 (the host serving a request by what it
  touches), any release of the word.

## prerequisites

- 386 (closed)

## context_files

- `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` (the prerequisites 363-389, and what it says of the
  transport page elsewhere; grep "transport").
- `crates/guest_runtime/src/layout.rs` (`TRANSPORT_OFF`), `crates/w2m_vm/src/lib.rs` (`VcpuPages`),
  `crates/w2m_vm/src/guest.rs` (`private_chain`), `crates/w2m_vm/src/host_request.rs`, `run.rs`, `cases.rs`,
  `bin/w2m-vm.rs`, `tools/guest_runtime/runtime.c` (the transport's writer, the comment at its top).
- `docs/step-6-census-2026-10-30.md` (C2), `store/batch_run/runtime-word-split-2026-11-28.tsv` (the measurement).
- `grep -n "The runtime word measured by request class\|The order while the Smart App Control answer is pending\|Every C2 card is built" BLACKBOARD.md`.
- `WORKING_AGREEMENT.md` lines 137-266 and 301.

## signal contract

### Emits

- None declared: the transport's place changes, not what any run records; the gates' runs judge it.

### Invariants

- Every run as held: G3 on one vCPU and two with its runner-only count at 5, the 275 family runs, the guests, the exit
  ledger, the stored stream and stop counts. No answer the game receives moves. No Windows run.

## artifact contract

### Files modified

- The files the design names, their tests; file count recorded (`WORKING_AGREEMENT.md` 301).

### Command exit codes

- `scripts/gates.sh` returns 0
- `target/release/signal_report --check` returns 0 on the tree

## observation contract

- **Expected values:**
  - Each vCPU's transport page at its own address, named, and the host reading each request on the requesting vCPU's
    page (judge 1 with G3's runs; judge 2 with VirtualQuery, as the design names them).
  - Every existing run as held; the stored stream unchanged, or each moved cell measured and named.
- **Planted faults:**
  - (1) The serve reads `VcpuPages::FIRST`'s page for every vCPU: vCPU 1's requests are answered from vCPU 0's stale
    words, and judge 2 counts wrong answers above 0 (or the judge that catches it is named, with its text).

## done criteria

Every vCPU makes and is answered on its own transport page, every run is as held, and the plant is caught.

## self-review checklist

- [x] Scope names one verifiable property: each vCPU's own transport page.
- [x] context_files cite the design's card 1, the code, the census, the measurement and the Decisions.
- [x] Emits: none, with the reason.
- [x] Artifact contract gradable by command; file count recorded.
- [x] Observation contract: the page per vCPU, the runs held; a numbered plant.
- [x] One concept; the design's four files and their readers.

## result

(builder fills)
