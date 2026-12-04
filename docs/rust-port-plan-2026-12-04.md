# w2m roadmap

Date: 2026-12-04. Status: live.

w2m runs unmodified Windows x86-64 programs on Apple-silicon Macs. Its first program is Hail to the Rainbow (Steam app
1699230, build 24247624), a Unity 2019.4.40f1 game. This roadmap sets the order of work from the game's present state
on w2m to the game playable on this Mac at the speed it runs on Windows, and then to a product that installs and runs
the game from one command. The work follows the method in `docs/method-porting-by-observation-2026-12-03.md`: the
Windows recordings, the contracts, the runtime and the judge are extended together, one interval of the game at a
time, and an interval counts as done only when the judge has verified it.

## Against the goal

The goal is Hail to the Rainbow playable on this Mac at speed, then obtained, installed and run from the Mac command
line under the owner's Steam account (`windows_to_macos_research_direction_v0_2.md` §1, §12.1). Five milestones mark
the way.

| Milestone | Meaning |
|---|---|
| A | batch-mode parity: the game writes the same 168-line `unity.log` as on Windows; met |
| B | the game's first frame drawn through Metal and verified against the frames saved on the laptop |
| C | play: sessions of the game verified for their full length, at the laptop's speed |
| D | the product: `w2m steam run 1699230` obtains, prepares, runs, closes and relaunches the game, keeping its state |
| E | the Steam session: `SteamAPI_Init` succeeds and the game's Steam calls reach the Mac Steam client |

A milestone is met when the verified frontier reaches it, not when the runtime merely runs that far: every required
check must pass up to that point (the method §1.5).

The figures below come from the game running under Windows, on the laptop and on GitHub's runner.

| Figure | Value | Source |
|---|---|---|
| System calls in play | 314 NT and 18 win32k a frame at 113 frames a second: about 37,600 a second | `docs/plan-2026-10-09.md` 23-24 |
| Their three largest | NtDelayExecution 114 a frame, NtWaitForSingleObject 100, NtReleaseSemaphore 64: 278 of 332, scheduler work | the same, 24-25 |
| Instructions | 41 million a frame at 112 frames a second, about 4.6 billion a second | `docs/recentering-2026-10-14.md` 35 |
| Threads | six threads busy; the busiest carries 28.9% of the instructions, about 1.33 billion a second | the same, 35-36, 46 |
| The first scene | 325.4 billion instructions, 62 s | the same, 35 |
| kernel32 calls answered inside the VM | GetCurrentThreadId 27,773,497, TlsGetValue 23,291,261, QueryPerformanceCounter 16,912,633 in the 180 s batch run: about 154,000, 129,000 and 94,000 a second; Mono's HeapAlloc 987,170 | BLACKBOARD Decision 2026-10-09 ("Hot imports stay in the guest") |

If the 278 scheduler calls a frame are answered inside the VM, the host sees at most the other 54: about 6,100 a
second at 113 frames. That figure is derived, not measured, because the game has not yet run in play mode on w2m. The
host's design is held to two limits: 6,100 to 37,600 crossings to the host a second, and several hundred thousand
calls a second answered inside the VM under the runtime's locks, over six threads.

## Where w2m stands

The runtime has four working parts. The x86 translator conforms on 456 of 458 instruction classes over 250,840
generated cases; FSIN and FCOS differ in the last bit. The guest runtime implements 68 function families, which
conform on 273 of 275 stored Windows runs. The Rust host, `w2m-vm`, runs the guest on one virtual processor or on two,
with a thread per virtual processor. UnityPlayer.dll is translated ahead of time and installed from a cache, which
halved the batch run's compile time inside the VM to 678-694 ms.

On one virtual processor the host runs the game's batch-mode start-up, 80,321,378,591 instructions, in 24.6 s of
VM time, about 3.26 billion instructions a second, and 102 s of wall time; on two virtual processors the same run
takes 150 to 152 s. The instruction clock behind the 3.26 billion skips time when no guest thread can run, so the rate
under play's real waits is unknown. An exit to the host and its resume take 832 to 873 ns; the time to serve a host
request end to end has not been measured. A guest WFE instruction does not exit to the host, and a WFI does (Sprint
163).

All three frontiers lie at the end of the batch-mode start-up, in the Intro scene: 168 log lines, and the 217 calls the
main thread makes by then. The runtime stops there by rule, because the Windows recordings end there. Four gaps stand
between that point and play:

- The game has never run in play mode on w2m, and w2m draws nothing. A Windows play run (GitHub run 38113343972)
  leaves the batch path at its call 1538.
- The Windows recorder keeps only the first 32 calls of each function (`tools/jit_capture/call_trace.h` line 33):
  3,499 of 69,601,860 calls in laptop run `c8814547-01`. It records no memory behind pointers, no floating-point
  values and no COM calls.
- The call comparison accepts each value if any Windows run shows it, and compares kernel handles only as null or
  not null (`crates/call_compare/src/lib.rs` 8-11, 951-1010).
- Every game run's record carries the hash of empty bytes for its inputs, and the gates delete the record before the
  next run (`scripts/gates.sh` line 178).

The laptop is the only Windows reference, and its Smart App Control refuses every new unsigned binary with exit 4551
(CodeIntegrity event 3077; Sprints 379 and 381).

## Constraints

- All of w2m is Rust. No step runs Python, and no Python is written.
- substrate is the harness for runs and records.
- Every plan and design passes `target/release/design_check` before it lands.
- Every probe and every game run on Windows runs on the laptop.
- Each sprint is one concept. Its card states the objective, the present measured state, the state required at its
  close, the checks that decide it and the number of sprints allowed for it, and the sprint closes on those checks
  (the method's rule 13). Every sprint's record reports the evidence, verified and execution frontiers.
- Before the guest runtime moves to Rust (step 7), new code inside the VM is Rust, and the C guest runtime changes only
  where a step requires it.

## Order of work

1. **The laptop admits new binaries.** Smart App Control is turned off on the laptop, and a function family whose
   laptop results are stored is run again to show the results unchanged
   (`sprints/sprint-389-smart-app-control-off-on-the-laptop.md`). Gate: a probe binary that Smart App Control refused
   before now runs, and the family's results match the stored ones byte for byte.
2. **The batch frontier on complete evidence.**
   - Every run's record carries the hashes of its actual inputs, its contract versions and its machine profiles, and
     is kept; the gates refuse a record without them.
   - The inventory of the game's seven x86-64 images (the method §5): imports and delay imports by DLL and name or
     ordinal, functions looked up at run time, instructions reachable from the exception directory, exports and entry
     points, each marked complete, partial, observed, documented or unknown.
   - The recorder extended to the method's §6 for the batch interval: every call of every image with no limit on their
     number, the memory behind pointer arguments in both directions, callbacks, exceptions, late-loaded images, window
     messages and clock readings. Its coverage is checked by a test program with known event counts, by an
     instruction-level record of one interval, and by a planted call that bypasses its hooks.
   - Batch sessions recorded on the laptop as semantic and as performance recordings, each set of declared size.
   - The application-level judge, built from `crates/call_compare`, keeps the set of reference states consistent with
     the observations so far, pairs each object over its lifetime, applies the six comparison relations and gives the
     four verdicts (the method §7, §8).
   - Gate: the batch interval's observations counted by verdict over every call; a planted execution that combines
     values in a way the contract forbids is contradicted; a planted fault in the pairing of a closed handle's reused
     value is caught; the recorder's planted bypass is reported as missed.
3. **Past the end of the batch path.**
   - Play sessions recorded on the laptop from a stored input script (`tools/windows_machine/input.cs`), through the
     main menu and into the first level, as semantic and as performance recordings.
   - The runtime runs the play session past call 1538, and each stop is classified, built for and checked in turn
     (the method §10). This interval calls the window, IMM32 and raw-input functions. By a match of names, 43 of the
     173 distinct functions it calls have no implementation, among them `ShowWindow`, `SetWindowPos`, `SetCursor`,
     `ImmGetContext` and `GetRawInputData`.
   - Each function family the interval uses gains generated and held-out inputs (the method's rule 5).
   - The first measurement of play: instructions a second per thread, host crossings a second, calls answered inside
     the VM, and each virtual processor's idle and busy time, at one, two and four virtual processors on the Mac,
     against a performance recording on the laptop; and the guests of `tests/data/timed_waits` (handshake, busychild,
     crosswake, pingpong, statsize) ending on two virtual processors. Further work on the runtime's locks waits for
     this measurement, and goes ahead only if it shows the locks limit play.
   - Gate: the verified frontier lies past call 1538, and the play measurement is recorded and reproducible.
4. **The first Direct3D call.**
   - The recorder captures the COM interface calls of Direct3D 11 and DXGI, hooked on each interface's methods,
     checked by its witnesses.
   - The runtime runs the play session to the game's first DXGI or Direct3D 11 call, and the judge verifies the
     interval. A stub at that call would change every call after it, so the interval from there to the first `Present`
     belongs to step 5.
   - Snapshots of a run are built in this step if reruns from the start have become the slowest part of the loop, which
     is measured first. A snapshot is used only for an interval whose whole state it contains (the method's rule 10).
   - Gate: the verified frontier reaches the first DXGI or Direct3D 11 call.
5. **The first verified frame: milestone B.**
   - The window on AppKit's main thread. The `w2m-vm` process's main thread, which now starts a thread per virtual
     processor and waits for them (`crates/w2m_vm/src/run.rs` 1720-1755), runs the AppKit event loop and owns an
     `NSWindow` for each Windows window. The virtual-processor threads reach it by message, and the window's events
     return as Windows messages in the guest thread's queue. Check: a test guest's `CreateWindowExW` opens a window,
     and its messages arrive in the order the laptop's play recording holds them.
   - Direct3D 11 through DXMT. DXMT's d3d11.dll, dxgi.dll and winemetal.dll load as x86-64 PE DLLs and run translated.
     They import 200 functions; on 2026-10-13, 69 were implemented and 131 were not, 89 of the 131 from the C runtime
     (`docs/superseded/milestone-playable-slice-2026-10-13.md` 53-84). The list is made again against today's
     implementations. Loading Microsoft's msvcrt.dll or ucrtbase.dll instead would replace those 131 with that DLL's
     own imports, which reach the api-ms-win-core sets, kernelbase and ntdll, so both DLLs' imports are listed from the
     laptop's System32, and the shorter list decides between implementing the 131 and loading the DLL. winemetal reaches
     its native half through `NtQueryVirtualMemory`'s library handle and a dispatcher in w2m's ntdll, and winemetal
     built for arm64 answers each call in the host. The number of winemetal calls a frame and their time are measured on
     a Direct3D 11 test guest. Check: the test guest's frame reaches a `CAMetalLayer`, and every pointer that crosses
     the boundary is a `WMTMemoryPointer` the host translates.
   - The recorder captures dynamic buffer contents at `Unmap`, and the judge compares only the bytes written since a
     `D3D11_MAP_WRITE_DISCARD` map.
   - The composition judge checks the effects that cross from the CPU to the GPU.
   - Gate: the game's first `Present` reaches Metal, and the frame judge finds the first frame within the contract's
     numerical tolerance of the laptop's saved frames. The first scene is then measured against the laptop's 62 s and
     325.4 billion instructions.
6. **Sustained play: milestone C.**
   - Longer play sessions recorded on the laptop, toward the fifteen minutes of the research paper's scenario
     (`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md` §6), and the verified frontier extended
     through them.
   - Play measured: frames a second against 112, system calls a second against 37,600, host compile time as a share of
     a play interval, and the hot imports' rates in play.
   - Gate: a session of the declared length verified, with its speed recorded against the laptop's.
   - After step 5, a second Unity 2019.4 game runs unchanged through the same loop, to test whether the runtime
     transfers. The owner chooses the game, and buys it if it is not owned. Its stops are counted and classified, with
     what it needed that Hail to the Rainbow did not.
7. **The guest runtime in Rust.** The C guest runtime and the compiler inside the VM are ported to Rust, `no_std` for
   `aarch64-unknown-none`, each with its judges; and Microsoft's own DLLs run over a w2m kernel inside the VM, each
   function family moved to that path once its system-call trace conforms to the laptop's. This work is off the path
   to milestone C and may run beside steps 5 and 6.
8. **The product: milestone D.** `w2m steam run 1699230` resolves the game's Steam distribution and obtains the depot
   under the owner's account, in Rust (SteamCMD does this today, WORKING_AGREEMENT 120), then prepares the game, runs
   it, keeps its state, closes it and relaunches it; update and removal follow the same lifecycle. The game's state has
   two homes that keep nothing today: the C: drive, which the file bridge removes when a run ends
   (`crates/w2m_vm/src/file_bridge.rs` 573), and the registry, of which `tools/guest_runtime/registry.c` line 30 says
   "nothing persists between runs". Both are kept per game and user. The output is a Mac application bundle holding
   the launcher, the host signed with the Hypervisor entitlement, the guest runtime and the translated code. The
   product judge (the method §8) checks each operation. Gate: install, run to the first scene, save, close, relaunch to
   the saved state, update and remove, end to end on this Mac, with a local launch recorded apart from Steam
   acquisition.
9. **The Steam session: milestone E.** A guest `steamclient64.dll` whose interfaces forward to the Mac Steam client,
   its wrappers generated from the Steamworks SDK headers as Proton's `lsteamclient` generates them. The guest DLL
   calls the host through the boundary step 5 builds for winemetal. The game's steam_api64.dll names 17 interface
   versions, all covered by the generator: SteamClient017 and 020, SteamController008, SteamFriends017,
   SteamGameServer014, SteamGameServerStats001, SteamInput005, SteamMatchGameSearch001, SteamMatchMaking009,
   SteamMatchMakingServers002, SteamNetworking006, SteamNetworkingMessages002, SteamNetworkingSockets011,
   SteamNetworkingUtils004, SteamParties002, SteamUser021, SteamUtils010. The game runs without a Steam session until
   then: it continues when `SteamAPI_Init` fails, as the runner with no Steam client shows
   (`docs/review-2026-10-09-progress.md` 174, 208), and its executable has no SteamStub wrapper. Gate: `SteamAPI_Init`
   succeeds under w2m, and the session's calls conform to a laptop run of the game with the Steam client running. This
   step moves ahead of step 6 if play needs `SteamAPI_Init` to succeed or a save must persist within milestone C.

Each step runs as a chain of sprints, one concept each.

## Against the systems that solved it

Each problem in this roadmap has been met by another system. w2m takes each system's answer, or says why not.

- **A thread per virtual processor, serving its own exits.** Firecracker runs "one or more vCPU threads (one per
  guest CPU core)", which "execute synchronous I/O and memory-mapped I/O operations on devices models"
  (https://github.com/firecracker-microvm/firecracker/blob/main/docs/design.md). crosvm names a thread
  `crosvm_vcpu{cpu_id}` per vCPU and locks each device, not the machine: "Each `BusDevice` is reference counted and
  wrapped in a mutex" (https://github.com/google/crosvm/blob/main/ARCHITECTURE.md). w2m's host runs a thread per
  virtual processor (`crates/w2m_vm/src/run.rs` 1720-1755).
- **Translation on many processors with no global lock.** QEMU removed its translation-block lock in 3.0 (2018): "In
  !user-mode, each vCPU has its own TCG state, so no locks needed. Per-page locks are used to protect the page
  descriptors. Per-TB locks are used in both modes to protect TB jumps"
  (https://github.com/qemu/qemu/commit/0ac20318ce16f4de288969b2007ef5a654176058). Its design note: "Each vCPU has its
  own TCG context and associated TCG region, thereby requiring no locking during translation"
  (https://gitlab.com/qemu-project/qemu/-/blob/master/docs/devel/multi-thread-tcg.rst). w2m's host design takes a
  region per virtual processor and a lock-free lookup (`docs/design-rust-host-2026-10-24.md`).
- **Translating ahead of time.** Rosetta 2 "sets to work right from the moment your application is being installed",
  and "If Rosetta newly encounters code that haven't been translated at install time, then we'll compile it on the
  fly" (Apple, WWDC20 session 10686, https://developer.apple.com/videos/play/wwdc2020/10686/). FEX caches the host
  code its JIT makes: "any code that FEX's JIT generates is cached to the disk"
  (https://fex-emu.com/FEX-2609/). w2m takes Rosetta's split: the game's PE images ahead of time, Mono's generated code
  at run time.
- **NT waits without a server round trip.** Wine's server holds every object, and "the clients must send requests to
  the Wine server" (https://gitlab.winehq.org/wine/wine/-/wikis/Wine-Developer's-Guide/Architecture-Overview). esync
  (2018) aimed "to execute all synchronization operations in "user-space", that is, without going through wineserver"
  (https://github.com/zfigura/wine/blob/esync/README.esync). ntsync, usable from Linux 6.14 (2025), "exists because
  implementation in user-space, using existing tools, cannot match Windows performance while offering accurate
  semantics" (https://docs.kernel.org/userspace-api/ntsync.html), and its author reported "frame rate improvements of
  50 to 150 percent" in some games (https://lwn.net/Articles/961884/). w2m answers waits on one process's objects
  inside its VM (`tools/guest_runtime/threads.c`, `sync_objects.c`).
- **A spinning processor and a preempted lock holder.** "If a guest kernel spins on a preempted lock, it could live
  out the remainder of its time slice spinning and accomplishing no work" (Uhlig, LeVasseur, Skoglund and Dannowski,
  VM '04, https://www.usenix.org/legacy/events/vm04/tech/full_papers/uhlig/uhlig.pdf). Arm lets a hypervisor trap the
  guest's WFE, and QEMU's HVF backend handles a WFx exit (`EC_WFX_TRAP` in `target/arm/hvf/hvf.c`). On this Mac a guest
  WFE does not exit and a WFI does (Sprint 163), so a spinning guest thread yields by WFI or by a host request, not by
  WFE.
- **A judge that sees more than the program's own inputs.** Martignoni, Paleari, Fresi Roglia and Bruschi compared
  QEMU, Valgrind, Pin and BOCHS with physical processors on generated instruction tests and found defects in all four
  ("Testing CPU emulators", ISSTA 2009, https://www.academia.edu/181677895/Testing_CPU_emulators), though each had run
  real software for years. w2m tests each function family on generated and held-out inputs as well as the game's own.
- **Recording a Windows process whole.** Microsoft's Time Travel Debugging records every user-mode instruction a
  process executes, at "about a 10x-20x performance hit in typical recording scenarios"
  (https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-overview). w2m uses it as one of
  the recorder's witnesses and as the source of the basic blocks executed, never as evidence of speed.

## Sources

- The method: `docs/method-porting-by-observation-2026-12-03.md`.
- The research direction: `windows_to_macos_research_direction_v0_2.md`.
- The research paper: `docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md`.
- The facts of the recordings, the judges and the speed figures:
  `docs/response-to-review-method-and-theory-2026-12-03.md`.
- The host's design: `docs/design-rust-host-2026-10-24.md`.
- Earlier roadmaps: `docs/rust-port-plan-2026-10-24.md`, `docs/superseded/rust-port-plan-2026-10-21.md`.
