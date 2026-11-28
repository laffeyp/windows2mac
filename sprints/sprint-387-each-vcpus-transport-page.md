# Sprint 387 — Each vCPU's transport page (C2's prerequisite card 1)

```yaml
---
id: 387
status: done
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

- **Where each page lives.** `VcpuPages::transport` (`crates/w2m_vm/src/lib.rs`): vCPU 0's the layout's,
  `MONITOR_SIZE + TRANSPORT_OFF`; vCPU k's the 19th page of its slot, `VCPU_AREA + k * VCPU_STRIDE + 18 * PAGE`,
  mapped by `Guest::private_chain` (`guest.rs`) at `PROCESS_VA + TRANSPORT_OFF`, its tables moved to `+ 19 * PAGE`
  (27 pages of 32); the page lies in the state block's 2 MB, so no table is added. `VcpuPages::private` resolves the
  page, so `Guest::offset` gives the served vCPU's.
- **The readers.** `host_request.rs`: the constant `TRANSPORT` replaced by `transport(guest)`, `served.vcpu.transport`,
  at the serve's reads, every second-answer write (`child_request`, `kernel_request`, MODULE_AT, the module requests,
  the virtual-memory requests, the file requests, MAP_VIEW) and the result. `run.rs`: the `hvc #8` path's op, class,
  sub-request and the exit ledger's answer from `pages.transport`; the exit ledger's row; `kick_and_wait`'s rewrite
  at `place.pages.transport`. `cases.rs`: `served.vcpu.transport` (vCPU 0's). `bin/w2m-vm.rs`: a host-request stop's
  arguments from `out.stopped_on`'s page. The guest's `w2m_host` text is unchanged: each vCPU's tables map
  `W2M_TRANSPORT_VA` to its own page.
- **Comments made true.** `runtime.c`'s `claim_runtime_word` and `w2m_host` comments, the two `sync_objects.c` takes
  for the page, `services.rs`'s clock-mode note: the page is each vCPU's own, and the word is still taken because the
  host serves every request under it (`GuestLock::serve`, until card 2). The runtime image's bytes are unchanged
  (new key a8f6df87..., bytes sha256 2c98f4fe..., the same as the untimed image before), so no runtime address moves.
- **Judges.** Judge 2, `tests/data/timed_waits/own_answers.{c,exe}` (GCC 16.2.0,
  `x86_64-w64-mingw32-gcc -O1 -nostdlib -Wl,-e,start -Wall -o own_answers.exe own_answers.c -lkernel32`): main thread
  and worker each make 100,000 VirtualQuery calls on a region of their own (64 KB, 192 KB) at a page that moves with
  the call; `run_loop.rs` `each_vcpus_requests_get_their_own_answers_on_one_vcpu_and_two`, 1 run on one vCPU and 20
  on two, each ExitProcess 0, "main: wrong 0 of 100000\nworker: wrong 0 of 100000\n", 6,601,029 instructions
  (limit 66,000,000), 200,000 VirtualQuery requests under the word, runs by vCPU about [100014, 100029]. Judge 1's
  page check: `private_chain.rs` loads `PROCESS_VA + TRANSPORT_OFF + 56` on two vCPUs of one VM, 0xC0C0 and 0xD1D1,
  each its own, and resolves `+ 48` on vCPU 1 into `slot + 18 * PAGE + 48`. The guest's held stop is
  `guest own_answers ExitProcess { code: 0 } - -` in `store/batch_run/first-stop-2026-10-28.tsv` (awk; 29 guest rows
  of 5 fields), the header noting it.
- **Artifact:** `scripts/gates.sh` exit 0 in 625 s, kept in `store/gates/passes.tsv` as sprint 387 at 283732258 with
  root=509a8284a, "rust=all python=0 samples=0", base=3a32cbc78 (Sprint 386's close); 517 tests passed, 1 skipped;
  batch run 98 s on one vCPU, 175 s on two; `signal_report --check` and `design_check` exit 0 before the run.
- **Runs held.** G3: "the Rust host's 10513 calls: conforms, 0 defects ... 25 values Windows varies, 5 of them w2m
  shares with runner runs alone"; on two vCPUs "the Rust host's 10489 calls on two vCPUs: conforms, 0 defects ... 24
  values Windows varies, 5 of them w2m shares with runner runs alone" (the runner-only count 5 on both, the adapter
  enumeration's). The stored stream, the held stop counts, the exit ledger, the family runs and every guest held,
  none rewritten but the new guest's row.
- **Plant 1**, the serve reading `VcpuPages::FIRST`'s page for every vCPU (`host_request.rs` `transport`), backed up
  in the scratchpad's `plants/387/`, run once, restored by `cp`, `cmp` equal: caught by judge 2 in 20 of 20 two-vCPU
  runs, not as a wrong-answer count but by a stop: "own_answers: 20 of 21 runs failed (one on one vCPU, 20 on two)",
  each "stop Untranslated { target: 68721705012, why: \"no operand template for INT3 at 0x1000220034 (cc)\" }, output
  \"\", 108 instructions": vCPU 1's first request answered from vCPU 0's page, its thread ran off into an INT3 before it
  printed. The one-vCPU run passed, as the plant leaves it alike. A second plant by the supervisor, every vCPU's
  transport mapped to the first vCPU's page (`guest.rs` 1302), caught at 18:32Z, 20 of 21 own_answers runs failing.
- **Files: 14**, and the gates' three row files (`store/gates/passes.tsv`, `steps.tsv`, `timing.tsv`), over 10, one
  concept: the six the design names (`lib.rs`, `guest.rs`, `host_request.rs`, `run.rs`,
  `cases.rs`, `bin/w2m-vm.rs`); three comment-only (`runtime.c`, `sync_objects.c`, `services.rs`); the two tests
  (`private_chain.rs`, `run_loop.rs`); the guest's source and binary; and the held stop file. Split, a
  second sprint would hold only the judge of the first.
- **Decisions.** (a) The kick's rewrite of the answer stays, at the vCPU's own page, where it writes the word the
  serve left; card 12 removes it with the kick's release and retake (the design's 463-468), card 1 being the readers'
  mechanical change (369-374). Revisit if: card 12 is built, or a judge finds the rewrite writing a word the serve did
  not. (b) Judge 2 holds each run's stop, output, instruction count and request count, so a plant that crosses answers
  fails it whether the asker counts a wrong answer or runs off; plant (1) failed it by the stop. Revisit if: card 4's
  rerun of this plant, with no word between requests, passes judge 2. (c) own_answers is held with "-" in its frozen
  columns, as condition_cs, the file's rule for a guest the frozen host never ran; its output is held by run_loop.rs.
  Revisit if: the held file's rule changes.
- **Rubber Duck Pass.** *Sequence narration:* no tag declared or fired. *Observation 1 (a judge's form):* the card
  expected plant (1) to show as wrong answers counted; it shows as a stop. Disposition: recorded, Decision (b).
  *Observation 2 (comments wider than the card):* two `sync_objects.c` comments and one `services.rs` comment called
  the page shared. Disposition: resolved-here. *Observation 3 (a held file the card did not name):* the gates hold
  every `tests/data/timed_waits` guest's stop, so the new guest needed its row. Disposition: resolved-here. No shell
  edit of a source file; the one TSV row by awk and the header by a one-line sed.
- **Not read in full:** `store/batch_run/runtime-word-split-2026-11-28.tsv` (161,959 bytes, 1,505 rows), its header
  and first rows read; the card's order comes from the Decision that quotes it.
