# w2m's roadmap: five increments to a verified frame and play

**Date:** 2026-12-04. **Status:** the order of work. It is a copy of `docs/rust-port-plan-2026-10-24.md`, edited, and
replaces it; that plan is history from today. Its goal, its figures, its sources, its finished steps 1 to 5 and its
milestones after play stand. Its steps 6 to 9 are replaced by the five increments of the method,
`docs/method-porting-by-observation-2026-12-03.md` §12, and every step is carried out under that method. The decisions
the 2026-10-24 plan kept still stand: all of w2m in Rust and Rust only (2026-10-21); no step runs Python and no Python
is written (2026-10-23); substrate stays the harness (2026-10-22); every design and plan passes
`target/release/design_check` (Sprint 128) before it lands.

The plan of 2026-10-24 held each step to a measurement of the game on Windows, and the judge that checked the steps
saw little of the game. The Windows recorder kept the first 32 calls of each function, in one scene in batch mode
(`tools/jit_capture/call_trace.h` line 33), and no recording was extended after Sprint 068. Steps 3 to 6 rebuilt the
host in Rust, translated UnityPlayer.dll ahead of time and ran the game on two virtual processors, and the game reached
no further point in the 320 sprints from Sprint 068 to Sprint 388. This plan orders the work so that the recordings,
the contracts, the runtime and the judge advance together, one interval of the game at a time
(`docs/method-and-theory-interrogated-2026-12-03.md`; the method §11.1).

## Against the goal

**The endpoint is milestone B, then the first scene.** The goal is Hail to the Rainbow (Steam app 1699230, build
24247624) playable on this Mac at speed (user, 2026-10-16). Milestone A is batch-mode parity: the game writes the
168-line `unity.log` the Windows runner wrote (Sprint 033); the Python host met it at Sprint 068, and the Rust host
meets it on one virtual processor and on two. Milestone B is the game's first frame through Metal, verified against
the laptop's saved frames (increment 4 below); milestone C is play (increment 5; `docs/plan-2026-10-09.md` 17-21). The
first scene closes B's path: the laptop reaches it after 325.4 billion instructions, in 62 s
(`docs/recentering-2026-10-14.md` 35). A milestone is met when the verified frontier reaches it, not the execution
frontier: the runtime must pass every required check up to that point (the method §1.5).
*Amended 2026-10-29 (Sprint 220; BLACKBOARD Decision 2026-10-29 user, "Milestones for the product slice, after
milestone C"):* the plan ended at play, and the research direction's goal is the product (v0.2 §1, §12.1): the game
obtained from the Mac command line under the user's account, prepared, run in its Steam session, its state kept,
closed and relaunched. Two milestones follow C. Milestone D is the product slice, `w2m steam run 1699230` (step 7).
Milestone E is the Steam session through the bridge (step 8). The game does not need a session before C: it runs on
when `SteamAPI_Init` fails, as the Windows runner, with no Steam client, shows (`docs/review-2026-10-09-progress.md`
174, 208). Its exe has no SteamStub wrapper (sections `.text .rdata .data .pdata .rsrc .reloc`), and the bridge's seam
is the one increment 4 builds for DXMT.

**The figures every step is held to** (the laptop running the game under Windows, and the Windows runner's batch run):

| Figure | Value | Source |
|---|---|---|
| System calls in play | 314 NT and 18 win32k a frame at 113 frames a second: about 37,600 a second | `docs/plan-2026-10-09.md` 23-24 (E3) |
| Their three largest | NtDelayExecution 114 a frame, NtWaitForSingleObject 100, NtReleaseSemaphore 64: 278 of 332, scheduler work | the same, 24-25 |
| Instructions | 41 million a frame at 112 frames a second, about 4.6 billion a second | `docs/recentering-2026-10-14.md` 35 |
| Threads | six threads busy; the busiest 28.9% of the instructions, about 1.33 billion a second | the same, 35-36, 46 |
| The first scene | 325.4 billion instructions, 62 s | the same, 35 |
| kernel32 calls answered in the guest | GetCurrentThreadId 27,773,497, TlsGetValue 23,291,261, QueryPerformanceCounter 16,912,633 in the 180 s batch run: about 154,000, 129,000 and 94,000 a second; Mono's HeapAlloc 987,170 | BLACKBOARD Decision 2026-10-09 ("Hot imports stay in the guest"), the feasibility review's F5 |

**Where w2m stands.** The Rust host on one virtual processor runs the batch interval, 80,321,378,591 instructions, in
24.6 s of VM time on the instruction clock, about 3.26 billion a second, and 102 s of wall time
(`build/batch_run/record-1795887618000000000`); on two virtual processors the same interval takes 150 to 152 s of wall
time. The one-processor rate exceeds the busiest thread's 1.33 billion and falls short of the game's 4.6 billion,
which arrive on six threads at once, so play needs the threads on several processors in parallel. The instruction
clock skips time when no thread can run, so the rate under play's real waits is not known. An exit and its resume take
832 to 873 ns (Sprint 132); the time to serve a host request end to end is not measured. The runtime has never run the
game in play mode and draws nothing. The evidence, verified and execution frontiers all lie at the end of the batch
interval, and the judge there saw the first 32 calls of each function: 3,499 of 69,601,860 calls in laptop run
`c8814547-01` (`docs/response-to-review-method-and-theory-2026-12-03.md` §1).

**Where the calls are answered.** To milestone B the game runs on w2m's own services, as today: its kernel32 calls
are answered by the C runtime inside the VM where it can (the waits, sleeps and releases, `tools/guest_runtime/
threads.c` and `sync_objects.c`, Sprints 094 to 097; the hot imports above), and by the host otherwise. The 37,600 NT
calls a second are what Windows's kernel sees for that work. If the 278 scheduler calls a frame stay inside the VM,
the host sees at most the other 54: about 6,100 a second at 113 frames (derived, not measured: no play stretch has run
under w2m). Two limits follow, and the host's design is judged against both: the crossings to the host (6,100 to
37,600 a second), and the calls answered inside the VM under the runtime's locks (several hundred thousand a second
over six threads, by the hot imports alone). Increment 2 measures both in play for the first time.

**How each increment closes.** Each increment applies the whole method once (the method §10): it extends the
inventory, the recordings, the contracts, the runtime and the judge only as far as its interval of the game requires.
Every sprint inside an increment states its objective, the present measured state, the state required at its close,
the checks that decide it, and the number of sprints allowed for it; it closes on those checks (the method's rule 13).
Every sprint's record reports the three frontiers. Decision 2026-10-15's condition ("host compiles take more than 1%
of a play stretch's wall time") can fire only once play runs, so its measure comes with increment 2.

## Against the systems that solved it

Each problem the port faces has been met before. The plan takes each system's answer, or says why not. The
quotes were copied from the sources on 2026-10-24.

- **A thread per vCPU, serving its own exits.** Firecracker runs "one or more vCPU threads (one per guest CPU core)",
  which "execute synchronous I/O and memory-mapped I/O operations on devices models"
  (https://github.com/firecracker-microvm/firecracker/blob/main/docs/design.md). crosvm names a thread
  `crosvm_vcpu{cpu_id}` per vCPU (`src/crosvm/sys/linux/vcpu.rs` 542) and locks each device, not the machine: "Each
  `BusDevice` is reference counted and wrapped in a mutex"
  (https://github.com/google/crosvm/blob/main/ARCHITECTURE.md). Taken whole, at steps 3 and 6.
- **Translation on many vCPUs with no global lock.** QEMU removed its translation-block lock in 3.0 (2018): "In
  !user-mode, each vCPU has its own TCG state, so no locks needed. Per-page locks are used to protect the page
  descriptors. Per-TB locks are used in both modes to protect TB jumps" (Emilio G. Cota,
  https://github.com/qemu/qemu/commit/0ac20318ce16f4de288969b2007ef5a654176058). Its
  design note: "Each vCPU has its own TCG context and associated TCG region, thereby requiring no locking during
  translation", and lookups go through QHT, "designed for lockless lookups"
  (https://gitlab.com/qemu-project/qemu/-/blob/master/docs/devel/multi-thread-tcg.rst). Taken at steps 1 and 4: a
  region per vCPU, a lock-free lookup, a lock per page of guest code.
- **Translating ahead of time.** Rosetta 2 "sets to work right from the moment your application is being installed",
  and "If Rosetta newly encounters code that haven't been translated at install time, then we'll compile it on the
  fly" (Apple, WWDC20 session 10686, https://developer.apple.com/videos/play/wwdc2020/10686/). FEX caches the host
  code its JIT makes: "any code that FEX's JIT generates is cached to the disk ... when FEX needs to JIT code
  subsequently, it will attempt to look up code from that FOZ database first" (FEX-2609,
  https://fex-emu.com/FEX-2609/, 2026-09-07). Taken at step 5, Rosetta's split: the PE images ahead of time, Mono's
  generated code at run time.
- **NT waits without a server round trip.** Wine's server holds every object, and "the clients must send requests to
  the Wine server"; a wait is a request the server leaves unanswered "before the wait condition has been satisfied"
  (Wine Developer's Guide, Architecture Overview,
  https://gitlab.winehq.org/wine/wine/-/wikis/Wine-Developer's-Guide/Architecture-Overview). Wine then spent seven
  years taking waits out of that server. esync (2018) aimed "to execute all synchronization operations in
  "user-space", that is, without going through wineserver" (https://github.com/zfigura/wine/blob/esync/README.esync).
  fsync (Proton 4.11-1b, 2019) moved them to futexes, "which can reduce CPU usage compared to esync"
  (https://github.com/ValveSoftware/Proton/releases/tag/proton-4.11-1b). ntsync, usable from Linux 6.14 (2025),
  "exists because implementation in user-space, using existing tools, cannot match Windows performance while offering
  accurate semantics" (https://docs.kernel.org/userspace-api/ntsync.html). LWN names what the server added: "an
  interprocess-communication overhead to every locking operation" (https://lwn.net/Articles/961884/). Its author
  reported "frame rate improvements of 50 to 150 percent" in some games (the same article). Taken at steps 1 and 6: waits on
  one process's objects are answered inside its VM, and the supervisor sees only what crosses processes.
- **A spinning vCPU and a preempted holder.** "If a guest kernel spins on a preempted lock, it could live out the
  remainder of its time slice spinning and accomplishing no work" (Uhlig, LeVasseur, Skoglund and Dannowski, VM '04,
  https://www.usenix.org/legacy/events/vm04/tech/full_papers/uhlig/uhlig.pdf). Arm lets a hypervisor trap the
  guest's WFE (HCR_EL2.TWE), and Intel's PAUSE-loop exiting makes "a series of executions of PAUSE" exit (Intel SDM
  vol. 3, table 27-7). Apple's documentation does not say whether Hypervisor.framework traps WFE; QEMU's HVF backend
  handles a WFx exit (`EC_WFX_TRAP` in `target/arm/hvf/hvf.c`), so step 1 measures it on this Mac before relying on it.
- **A judge that sees more than the program's own inputs.** Martignoni, Paleari, Fresi Roglia and Bruschi compared
  QEMU, Valgrind, Pin and BOCHS with physical processors on generated instruction tests and found defects in all four
  ("Testing CPU emulators", ISSTA 2009), though each had run real software for years. McKeeman named the method
  differential testing ("Differential testing for software", *Digital Technical Journal* 10(1), 1998). Taken at every
  increment: each function family is checked on generated and held-out inputs as well as the game's own
  (`docs/method-porting-by-observation-2026-12-03.md` rule 5).
- **Recording a Windows process whole.** Microsoft's Time Travel Debugging records every user-mode instruction a
  process executes, at "about a 10x-20x performance hit in typical recording scenarios"
  (https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-overview). Taken at increment 1
  as one of the recorder's witnesses and as the source of the basic blocks executed; its timing is never
  evidence of speed.

## Order

**Done.** The oracle frozen at `python-final` (Sprint 123); the first host design (Sprint 124); Rust reaching substrate
(125); the vocabulary in Rust (126); Signal Reports in Rust (127); the design check (128). Then the 2026-10-24 plan's
first five steps:

1. The host redesigned (`docs/design-rust-host-2026-10-24.md`): the runtime word guards the run table only, the
   runtime's state takes a lock per part, translation goes into per-vCPU regions with a lock-free lookup.
2. Vocabulary 0.10: the tags no code fired deprecated by typed proposal.
3. The walking skeleton: `w2m-vm` running a guest of `tests/data/timed_waits` on one vCPU (Sprint 158), with the
   measurement sprint its amendment of 2026-10-27 required.
4. One vCPU to the batch run: the batch interval conforming over what the trace held, 456 of 458 instruction classes,
   68 function families (`docs/step-4-census-2026-10-28.md`).
5. UnityPlayer.dll translated ahead of time: the batch run's in-VM compile time from 1,285-1,296 ms to 678-694 ms
   (Sprint 263; `docs/step-5-close-2026-10-30.md`).

**Stopped.** The 2026-10-24 plan's step 6, several vCPUs, ran from Sprint 269 to Sprint 388. Its gates G1 (the litmus
tests) and G3 (the batch run on two vCPUs, conforming) are met; G4 (Sprint 122's guests ending on two vCPUs), G5
(instructions a second on four vCPUs against the game's 4.6 billion) and G6 (the hot imports on six threads at once)
were never measured (`docs/step-6-census-2026-10-30.md`). The lock work stops here. Its figures are measured in play at
increment 2, and the lock work resumes only if that measurement shows the locks are what limit play.

**Before increment 1: the laptop admits new binaries.** Every increment begins with new recorder and probe builds run
on the laptop, the only Windows reference. Smart App Control on the laptop refuses every new unsigned binary with exit
4551 (CodeIntegrity event 3077; Sprints 379, 381), so it is turned off, and a stored function family's laptop results
are shown unchanged by the switch (`sprints/sprint-389-smart-app-control-off-on-the-laptop.md`).

The five increments follow the method §12. Each closes only when its interval of the game is verified.

1. **Increment 1: the batch frontier re-established on complete evidence.**
   - Every run's record carries the hashes of its actual inputs, its contract versions and its machine profiles, and
     is kept; the gates refuse a record without them and stop deleting records (`scripts/gates.sh` line 178).
   - The inventory of the game's seven x86-64 images: imports and delay imports by DLL and name or ordinal, the
     functions looked up at run time, the instructions reachable from the exception directory, exports and entry
     points, each item marked complete, partial, observed, documented or unknown (the method §5).
   - The recorder extended to the method's §6 for the batch interval: every call of every image with no 32-call limit,
     memory behind pointer arguments in both directions by each function's recording contract, callbacks, exceptions,
     late-loaded images, window messages and clock readings; its coverage checked by a test program with known event
     counts, an instruction-level witness over one interval, and a planted call that bypasses its hooks.
   - Batch sessions recorded on the laptop in both kinds, semantic and performance, each set of declared size.
   - The application-level judge rebuilt on `crates/call_compare`: it keeps the set of reference states consistent
     with the observations so far, pairs each object over its lifetime, applies the six comparison relations and gives
     the four verdicts (the method §7, §8).
   - Gate: the batch interval's observations counted by verdict over every call; a planted execution that combines
     values in a way the contract forbids is contradicted; a planted fault in the pairing of a closed handle's reused
     value is caught; the recorder's planted bypass is reported as missed.
2. **Increment 2: past the end of the batch path.**
   - Play sessions recorded on the laptop from a stored input script (`tools/windows_machine/input.cs`), through the
     main menu and into the first level, in both kinds.
   - The runtime runs the play session from the start past its call 1538, where the play run leaves the batch path
     (GitHub run 38113343972), and each stop is classified, built for and checked in turn (the method §10). The play
     path's first interval calls the window, IMM32 and raw-input functions. By a match of names, 43 of the 173
     distinct functions it calls have no implementation today, among them `ShowWindow`, `SetWindowPos`, `SetCursor`,
     `ImmGetContext` and `GetRawInputData`.
   - Each function family the interval uses gains generated and held-out inputs (the method's rule 5).
   - The first reproducible measurement of play: instructions a second per thread, host crossings a second, the calls
     answered inside the VM, and each virtual processor's idle and busy time, at one, two and four processors on the Mac,
     against a performance recording on the laptop. This measures the old step 6's G5 and G6 on the load they were
     meant for, and runs Sprint 122's guests on two processors for G4.
   - Gate: the verified frontier lies past call 1538; the play measurement is recorded and reproducible.
3. **Increment 3: the first Direct3D call.**
   - The recorder gains the COM interface calls of Direct3D 11 and DXGI, hooked on each interface's methods, checked by
     its witnesses.
   - The runtime runs the play session to the game's first DXGI or Direct3D 11 call, and the judge verifies the
     interval. A stub there would change every call after it, so the interval from that call to the first `Present` is
     verified in increment 4.
   - Snapshots of a run are built here if reruns from the start have become the slowest step of the loop; that time is
     measured first. A snapshot is used only for an interval whose whole state it contains (the method's rule 10).
   - Gate: the verified frontier reaches the first DXGI or Direct3D 11 call.
4. **Increment 4: the first verified frame, milestone B.**
   - The window on AppKit's main thread. The `w2m-vm` process's main thread, which today starts a thread per vCPU and
     waits for them (`crates/w2m_vm/src/run.rs` 1720-1755), runs the AppKit event loop and owns an `NSWindow` for each
     Windows window; the vCPU threads reach it by message, and the window's events return as Windows messages in the
     guest thread's queue. Check: a test guest's `CreateWindowExW` opens a window, and its messages arrive in the order
     the laptop's play recording holds them.
   - DXMT's imports, and winemetal served by the host. DXMT's d3d11.dll, dxgi.dll and winemetal.dll load as x86-64 PE
     DLLs and run translated. Their 200 imports were 69 implemented and 131 not on 2026-10-13, 89 of the 131 from the C
     runtime (`docs/superseded/milestone-playable-slice-2026-10-13.md` 53-84); the list is made again against today's
     implementations. Loading Microsoft's own msvcrt.dll or ucrtbase.dll would move those 131 onto that DLL's import
     list, which reaches the api-ms-win-core sets, kernelbase and ntdll; so those two DLLs' imports are listed too, from
     the laptop's System32, and the shorter list decides between implementing the 131 and loading the DLL. winemetal's
     unix calls reach the host through `NtQueryVirtualMemory`'s library handle and a dispatcher in w2m's ntdll, and
     winemetal built for arm64 answers them; the winemetal calls a frame and their time are measured on a Direct3D 11
     test guest. Check: the test guest's frame reaches a `CAMetalLayer`, and every pointer that crosses the seam is a
     `WMTMemoryPointer` the host translates.
   - The recorder captures dynamic buffer contents at `Unmap`, comparing only the bytes written since a
     `D3D11_MAP_WRITE_DISCARD` map.
   - The composition judge checks the effects that cross from the CPU to the GPU.
   - Gate: the game's first `Present` reaches Metal, and the frame judge finds the first frame within the contract's
     numerical tolerance of the laptop's saved frames. Then the first scene, measured against the laptop's 62 s and
     325.4 billion instructions.
5. **Increment 5: sustained play, milestone C.**
   - Longer play sessions recorded on the laptop, toward the fifteen minutes of the research paper's scenario (§6),
     and the verified frontier extended through them.
   - Play measured: frames a second and system calls a second against 112 and 37,600, host compile time as a share of
     a play interval (Decision 2026-10-15's condition), and the hot imports' rates in play.
   - Gate: a session of the declared length verified, and its speed recorded against the laptop's.

After increment 4, a second Unity 2019.4 game runs unchanged through the same loop, to test whether the runtime
transfers to another game. The owner chooses the game, and buys it if it is not owned. Its stops are counted and
classified, with what it needed that the first game did not.

6. **After the frame, off the critical path.** The C guest runtime (S5) and the compiler in the VM (S6) ported to
   Rust, `no_std` for `aarch64-unknown-none`, each with its judges (the stencil judges with S6); and Microsoft's DLLs
   over a w2m kernel inside the VM (Decision 2026-10-16 user, order item 7), each family moved to that path when its
   system-call trace conforms to the laptop's.
7. **Milestone D, the product slice** (amended 2026-10-29, Sprint 220). `w2m steam run 1699230` from the Mac command
   line performs v0.2 §12.1's operation: it resolves the Steam distribution and obtains the depot under the user's
   account, in Rust (SteamCMD's acquisition today, WORKING_AGREEMENT 120). It prepares the game, runs it, keeps its
   state, closes it and relaunches it. Update and removal are checked under the same lifecycle. The state has two homes
   that keep nothing today: the C: drive, which the file bridge removes when its run ends (`crates/w2m_vm/src/
   file_bridge.rs` 573), and the registry, of which `tools/guest_runtime/registry.c` 30 says "nothing persists between
   runs". Both are kept per game and user across runs. The output is a Mac application bundle (v0.2 §4.3), holding the
   launcher, the host signed with the Hypervisor entitlement, the guest runtime and the translated code. The product
   judge (the method §8) checks each operation of the lifecycle. Gate: the slice end to end on this Mac: install, run
   to the first scene, save, close, relaunch to the saved state, update, remove. A local launch is recorded apart from
   Steam acquisition and launch (§12.1).
8. **Milestone E, the Steam session** (amended 2026-10-29, Sprint 220). A guest `steamclient64.dll` whose interfaces
   forward to the Mac Steam client, the wrappers generated from the Steamworks SDK headers as Proton's `lsteamclient`
   generates them (`docs/superseded/solution-2026-10-16.md` §4.7). The guest DLL calls the host through the seam
   increment 4 builds for winemetal. The game's steam_api64.dll names 17 interface versions, which the generator covers:
   SteamClient017 and 020, SteamController008, SteamFriends017, SteamGameServer014, SteamGameServerStats001,
   SteamInput005, SteamMatchGameSearch001, SteamMatchMaking009, SteamMatchMakingServers002, SteamNetworking006,
   SteamNetworkingMessages002, SteamNetworkingSockets011, SteamNetworkingUtils004, SteamParties002, SteamUser021,
   SteamUtils010. Gate: `SteamAPI_Init` succeeds under w2m. The session's calls conform to a Windows run of the game
   with the Steam client running, captured on the laptop. A step moves ahead of increment 5, with its reason, if the
   play path needs `SteamAPI_Init` to succeed, or a save must persist within milestone C's play.

Each increment runs as a chain of sprints, one concept each (WORKING_AGREEMENT's hard rule 6 override). New code inside
the VM before step 6 is Rust; the C runtime changes only where an increment requires it.

## What carries over

From `docs/rust-port-plan-2026-10-24.md`: the goal and its figures, the systems and their sources, steps 1 to 5 as
done, and its steps 10 to 12 as steps 6 to 8 here. Its steps 7 and 8, the play path and milestone B, carry into
increments 2 to 4 with their checks. Its step 9, play measured, carries into increments 2 and 5.

From `docs/rust-port-plan-2026-10-21.md`, through the 2026-10-24 plan: the principle (keep the behavior, change the
shape), the seams S1 to S7 and their sizes, the set-up (toolchain 1.99.1 pinned, one workspace, Hypervisor.framework
bindings written from Apple's headers, signing by a cargo runner), and the vocabulary in Rust through generated types
(Sprint 126). The judges move with the code they judge.

From the method (`docs/method-porting-by-observation-2026-12-03.md`): the order of the increments, the judge's rules,
the three frontiers, and the record every sprint keeps.
