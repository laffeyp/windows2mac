# Response to the review of the method and theory — what works, and what must be done

Date: 2026-12-03. Status: response. It answers `docs/review-2026-12-03-method-and-theory-r2.md` against the whole
project: the code, the stored Windows runs, the roadmap (`docs/rust-port-plan-2026-10-24.md`), the founding direction
(`windows_to_macos_research_direction_v0_2.md`) and the research paper
(`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md`). Every figure was read from the tree on
2026-12-03; the path follows it. Where a figure could not be settled, the text says so.

The review lists four things between here and a played game and calls them the remaining work. This response treats
them, and the review's other gaps, as necessities. Until they are met, w2m is proven on one slice of one game, and
work built on that slice serves a small part of the goal.

## 1. What the project is proven on: one slice of one game

**The Windows recordings.** `store/game-runs/` holds 48 recordings of Hail to the Rainbow on Windows: 10 from GitHub
runners and 38 from the laptop. 40 are batch runs (`-batchmode -nographics`); 8 are play runs with a window. Every
batch run stops in the Intro scene; its log stops growing 90 to 96 s in (`curve.tsv`). Four play runs reach the first
level, `Level_1_Musey`, and end at "CutScene_1_End"; nothing recorded goes further. No recording is longer than 300 s,
and no recorded input session is stored, though the laptop's tools can record and replay keyboard and mouse
(`tools/windows_machine/input.cs`, loaded by `run-job.ps1`).

**What a recording holds.** The trace hooks every import of UnityPlayer.dll and mono-2.0-bdwgc.dll and keeps only the
first 32 calls of each function (`tools/jit_capture/call_trace.h` 33, `TRACE_CALLS 32`); later calls are only counted.
Laptop run `lap-20261014T032442034Z-c8814547-01` counted 69,601,860 import calls and traced 3,499 of them, 0.005%.
Calls through COM interfaces are not hooked at all, so Direct3D 11 and DXGI methods, `Present` among them, appear in no
trace; the play runs show d3d11 and dxgi only as `GetProcAddress` lookups. No Windows batch run carries an instruction
count; the one count of instructions on Windows is play run `lap-20261014T041748433Z-73c66e6a-01` (458.7 billion over
90 s across 71 threads).

**What w2m is compared against.** The game's call comparison (`crates/call_compare`) judges w2m against 14 batch runs:
runner run 38216081440 and laptop runs `c8814547-01` to `-10` and `33b6423b-01` to `-03`. No play run is in the set, and
no contract cites one. w2m's own run is batch mode and stops when its log holds the reference's 168 lines and the main
thread has made its 217 calls (`crates/w2m_vm/src/batch_stop.rs`, `harness/w2m-vm-game.toml`): 80.3 billion
instructions and 10,513 traced calls on one vCPU, 77.8 billion and 10,477 on two.

So "conforms" means that the first 32 calls of each imported function, made in the Intro scene in batch mode, agree
with Windows. The check is exact over what it sees. It sees almost nothing of the game. The play path, which
leaves the batch path at call 1538 of play run 38113343972, has never run under w2m.

## 2. What really works

- x86 instruction semantics: 458 instruction classes over 250,840 cases, every encoding the encoding generator
  makes, with starting states drawn at random from width, sign and floating-point boundaries and a page-edge fault case
  for each memory form; 456 classes conform, FSIN and FCOS open in the last bit (`store/case_runner/class-runs-2026-10-29.json`,
  `crates/w2m_vm/src/bin/class_judge.rs`). These cases are generated, not taken from the game, so this judge already
  meets the review's generalisation rule for the CPU. The reference results come from GitHub runners' Intel CPUs, not
  the laptop.
- Windows functions, as far as their probes go: 68 families over 275 stored runs, 273 conforming. Each probe is
  hand-written C with one fixed scenario per row, built around the game's own calls (for example
  `probes/create_file/create_file.c`), so this judge certifies the functions on the game's own inputs only.
- The game's batch stretch: it runs to its reference stop on one vCPU and two, conforming over what the trace
  holds (section 1).
- Ahead-of-time translation: UnityPlayer.dll is translated before the run and installed from a cache. The batch
  run's in-VM compile time fell from 1,285-1,296 ms to 678-694 ms (Sprint 263), and a worst frame's compiles from 54,996
  to 19,201 (Sprint 266).
- One vCPU's speed: 80,321,378,591 instructions in 24.6 s inside the VM, about 3.26 billion a second, on the
  instruction clock (`build/batch_run/record-1795887618000000000`); an exit and its resume cost 832 to 873 ns (Sprint 132).
- The checking discipline: each check is trusted only after a planted fault has made it fail; the gates rerun the
  class runs, the family runs and the batch run on every change; each run leaves a record the gates check and replay.

## 3. The review's points, against the project

### 3.1 The method

The review describes the frontier (the game run until it stops, the missing piece built and judged against Windows)
and the plan's ordered steps. Both are as the records show: the first stop was `GetSystemTimeAsFileTime` 13
instructions in (Sprint 038), and 80.9 billion instructions were reached within the paper's record of 7 to 14 October.
The review does not say how little of the game the judge sees (section 1). Windows can judge only what was recorded
on Windows.

**The parallel form of the frontier is not built.** Nothing in `crates/` or `scripts/` saves, restores or forks a run;
"snapshot" appears only as a copy-on-write record of image pages (`crates/virtual_memory/src/lib.rs` 523, 530). Every
fix reruns the game from its first instruction. The paper's cost model (§4.3) makes that quadratic in the number of
stops: the batch stretch is 80 billion instructions, and the run to the first scene is 325.4 billion. substrate offers
replay (`projections/replay.py`), state at any point of a record (`projections/inspect.py`), resuming a record, and a
best-of-N topology (`topologies/applications/best_of_n_verified.py`); none of it snapshots a guest.

### 3.2 The theory

The observable-relation contract (v0.2 §3) and earliest-valid-stage compilation (v0.2 §2, §6) are as the review states,
and the second is enacted: the translation cache moves UnityPlayer.dll's translation ahead of the run. The first is
enacted for values and orders: the call comparison holds values exactly and treats scheduling as set-valued. The
distribution-shaped limit (paper §4.1, after Angluin 1988) is real, and section 1 shows how narrow the distribution
is: one scene, batch mode, 32 calls a function.

### 3.3 Where the project stands

The review's figures hold, with two corrections. The game's comparison is not Windows alone: 5 of the values it accepts
are backed only by runner run 38216081440, all of them the display adapter enumeration, which waits on a laptop probe.
And of the 108 KERNEL32 functions the game declares but the reference never called
(`docs/unserved-declared-imports-2026-11-27.md`), 9 are served since: CreateMutexW, OpenEventA, OpenEventW,
OpenMutexW, OpenSemaphoreW, SignalObjectAndWait, QueueUserAPC, CreateWaitableTimerA and SetWaitableTimer
(`crates/guest_runtime/src/api_ids.txt` 301-309); five Rtl unwind functions on the list have runtime ids too, under
another import, not checked further. Across every DLL the game imports, about 349 of 588 distinct names have no service,
by a match of names that ordinal imports may skew.

### 3.4 The speed arithmetic

The review derives that one vCPU at 3.2 billion a second clears the busiest thread's 1.33 billion 2.4 times, and that
the game's 4.6 billion needs about 1.4 vCPUs. The arithmetic holds and the inputs are measured. Three facts limit it.

- The 3.2 billion is on the instruction clock, which skips time when no thread can run (`tools/guest_runtime/runtime.h`
  296-298): 24.6 s of VM time for a run that takes 102 s of wall time. On two vCPUs and the wall clock the same work
  takes 150-152 s. The two-vCPU records give 211 s of "host hvc 12" summed over both vCPUs, and a single such interval
  can span time while the other vCPU runs a thread (`crates/w2m_vm/src/run.rs` 2112, 2279-2283), so busy and idle time
  are not separable from the records.
- No run has used four vCPUs or six busy threads. The census's G5 (four vCPUs against the game's 4.6 billion) and G6
  (the hot imports on six threads at once) are unmeasured, and G4 (Sprint 122's guests ending on two vCPUs) is absent:
  crosswake and handshake have sources in `tests/data/timed_waits/` and no test.
- The demand figures are play figures; w2m has run only batch mode. The plan's budget of 6,100 to 37,600 host crossings
  a second has no play stretch to be measured on.

### 3.5 The four risks

1. **The graphics path is unbuilt.** The guest runtime's windows are records (`tools/guest_runtime/windows.c`: "nothing
   is drawn"); `dxgi.c` enumerates adapters and outputs and serves no device; there is no Direct3D 11 code; no DXMT,
   winemetal, Metal, CAMetalLayer or AppKit code is in the repository, and the only framework bound is
   Hypervisor.framework. The play path from call 1538 makes 2,531 more calls in run 38113343972, and 43 of its 173
   distinct functions have no service (a name match). DXMT, the plan's graphics boundary, is a Wine-based Direct3D 11
   to Metal layer whose README calls it not ready for end users ([DXMT](https://github.com/3Shain/dxmt)). The first
   frame is the test of the founding premise (v0.2 §1), and nothing toward it exists.
2. **Several-vCPU speed is unmeasured** (section 3.4).
3. **The guarantee covers the recorded runs' distribution only.** The function probes take the game's own inputs; no
   family has rows from generated inputs or held-out rows; no second game has run. The class judge is the exception
   (section 2).
4. **The judge ends where the recording ends.** Past w2m's stop nothing is judged: calls w2m makes past a Windows
   thread's count are not compared, and the run stops at the reference's 168 lines (`crates/call_compare/src/lib.rs`
   663-708, 1150-1176; `batch_stop.rs`). With recordings that end in the Intro, the judge ends in the Intro.

## 4. What must be done

Each item is necessary before the project can claim more than the Intro in batch mode. They are listed in the order
the dependencies set: the evidence first, since every later step is judged against it.

1. **Record the game on Windows completely, and far longer.**
   - Every call, not the first 32 of each: the trace's `TRACE_CALLS` limit lifted or the calls streamed to a file,
     with the cost measured on the laptop.
   - The COM calls: Direct3D 11 and DXGI methods, `Present` first, hooked on their interfaces.
   - Play mode, with a recorded input session played back by `input.cs`, through the menu, the first level and well
     past the first scene, toward the paper's 15-minute session (§6).
   - Instruction coverage of the same stretch, for the paper's growth measure (§5.4): Microsoft's Time Travel
     Debugging records every instruction a process executes, needs administrator rights and writes large files
     ([TTD.exe](https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-ttd-exe-command-line-util)).
2. **Judge w2m against the play recordings.** The play path's calls served and compared, from call 1538 to the first
   Direct3D call (the roadmap's step 7), so the comparison set includes play runs.
3. **Rows from more than the game's own inputs.** For every function family, generated inputs over the argument space
   the documentation defines and held-out rows the implementation's writer did not see (paper §5.5), as the class
   judge already does for instructions.
4. **A second game.** A second Unity 2019.4 game, run unchanged, counting the new stops and families it needs (paper
   §7). Which game, and buying it if it is not owned, are the owner's to choose.
5. **A rule past the recording's end.** Longer recordings push the boundary out (item 1); past it, answers stay marked as
   hypotheses until a probe confirms them (paper §5.3, rule 4), and the growth measure reports how much of what Windows
   executed w2m has reached.
6. **The graphics path to the first frame.** The window on AppKit's main thread, the Direct3D 11 boundary to Metal,
   and the game's first `Present` reaching Metal (roadmap steps 8a to 8c).
7. **Speed measured under play-shaped load.** G4 counted, the two-vCPU run's idle and busy time separated, G5 on four
   vCPUs and G6 on six threads, then frames a second and crossings a second in play against 112 and 37,600 (roadmap
   step 9).
8. **The frontier made parallel.** Snapshots of a run, invalidated by what their prefix used, then forking over
   candidate answers at a stop (paper §4.2-4.3, §5.2). Without them each fix reruns the game from its start, and the
   cost grows with the square of the stops as the recordings lengthen.

## 5. What this changes

Since Sprint 269 the work has gone into step 6, several vCPUs, measured on the batch stretch, because the batch stretch
is the only place the judge works. Items 1 and 2 widen the judge. Until they are done, every step is measured on the
same slice and cannot show progress toward play. So the evidence comes first: complete, longer Windows recordings, then
the play path judged against them, then the rest in the order above.

## 6. The graphics path to the first frame, in detail

Item 6 of section 4 is three steps of the roadmap (`docs/rust-port-plan-2026-10-24.md` 176-190): the window on
AppKit's main thread (8a), the Direct3D 11 boundary to Metal (8b), and the game's first `Present` reaching Metal (8c).
This section says why they are needed, what each must do, what exists today, and what is not yet known.

### Why the frame matters

The founding direction's premise is that the Windows game runs on the Mac as a Mac program (v0.2 §1), and a game that
draws nothing is not running. The frame is also the first place w2m's correctness meets the GPU: until then every check
is of CPU instructions and Windows calls. In play, the game draws about 113 frames a second on the laptop, each with one
`NtGdiDdDDIPresent`, five `NtGdiDdDDISubmitCommandToHwQueue` and about 310 other system calls
(`store/laptop-traces/frame-calls-hail-to-the-rainbow.tsv`: 1,132 frames in 10.0 s). Unity 2019.4.40f1 runs Direct3D 11.0
at feature level 11.1 there, on the laptop's NVIDIA GeForce RTX 3050 (the play runs' `unity.log`).

### What exists today

Nothing that draws. The guest runtime keeps a window as a record in memory (`tools/guest_runtime/windows.c`: "nothing is
drawn"); a window message it has no rule for stops the run. `tools/guest_runtime/dxgi.c` answers `CreateDXGIFactory`
and enumerates the laptop's three adapters and one output, and serves no device, swap chain or `Present`. No Direct3D 11
function is served, and no Metal, CAMetalLayer, AppKit or DXMT code is in the repository. The batch run never reaches a
device: Unity, started with `-nographics`, forces a null graphics device.

### 8a. The window on AppKit's main thread

What it must do. A Mac window belongs to the process's main thread, which runs AppKit's event loop. In `w2m-vm` the
main thread today starts a thread per vCPU and the host's helper threads, then waits for them to end
(`crates/w2m_vm/src/run.rs` 1720-1755); it runs no event loop. So the main thread becomes the window's owner,
and the vCPU threads reach it by message: a guest's `CreateWindowExW`, `ShowWindow` or `SetWindowPos` becomes a request
the main thread carries out on an `NSWindow`, and the window's events (keys, mouse, resize, focus, close) come back as
Windows messages in the guest thread's queue, `WM_KEYDOWN`, `WM_MOUSEMOVE`, `WM_SIZE`, `WM_INPUT` among them. Each
Windows window needs a Mac view that a graphics layer can attach to, since DXMT finds its drawing surface from the
window handle (winemetal's `CreateMetalViewFromHWND`).

What the game needs. Play run 38113343972 leaves the batch path at call 1538 and makes 2,531 more calls; 43 of the 173
distinct functions it calls have no service, among them `ShowWindow` (called once in the trace), `SetWindowPos` (4), `SetCursor`,
`ImmGetContext` and `GetRawInputData` (each at the trace's limit of 32), none in `crates/guest_runtime/src/api_ids.txt`.
The window itself is not new: batch run `c8814547-01` also calls `RegisterClassExW` and `CreateWindowExW` once each, and
the guest runtime serves both (`windows.c` 7-11). What is new is showing the window, sizing it, the input method editor
(IMM32) and raw input.

How it is judged. The roadmap's gate is a test guest whose window opens and whose messages arrive in the order the
laptop's play run recorded them. That needs a play recording that holds every message call, which the trace's 32-call
limit does not give (section 1), so the recording work of section 4, item 1 comes first.

### 8b. The Direct3D 11 boundary to Metal

The chosen part. DXMT, "a Metal-based translation layer for Direct3D 11 and 10" ([DXMT](https://github.com/3Shain/dxmt)),
ships as two halves: Windows DLLs (`d3d11.dll`, `dxgi.dll`, `d3d10core.dll`, `winemetal.dll`, x86-64 PE files built with
mingw) and a native library that drives Metal. Its Windows half reaches its native half through Wine's unix calls. Under
Wine on macOS both halves run in one Mac process. Under w2m the Windows half runs translated inside the VM, as
UnityPlayer.dll does, and the native half runs in the host, built for arm64 (`docs/superseded/milestone-playable-slice-2026-10-13.md`
53-84, the study of DXMT v0.80 of 2026-04-23). DXMT's README calls it not ready for end users.

The seam. `winemetal.dll` reaches its native half the Wine 9 way: it asks `NtQueryVirtualMemory` for the library's
handle, then calls through `__wine_unix_call_dispatcher`, a pointer ntdll exports. w2m needs three pieces there: its
`NtQueryVirtualMemory` answering that query, a dispatcher in w2m's own ntdll, and each unix call turned into a host
request that the arm64 library answers. The seam is narrow and typed: `winemetal_thunks.h` declares 64 parameter
structures, and every pointer that crosses is a `WMTMemoryPointer`, so the host knows which values are guest addresses to
translate. `winemetal.dll` exports 131 functions.

What DXMT's DLLs import. Against the 297 functions w2m served on 2026-10-13, `d3d11.dll`, `dxgi.dll` and `winemetal.dll`
import 200 distinct functions, 69 served and 131 not: 89 of the C runtime through the api-ms-win-crt sets, 17 of GDI32's
D3DKMT kernel thunks, 14 of USER32, 6 of KERNEL32, 3 of ADVAPI32 and 2 of ntdll. The roadmap leaves a choice: serve the
131, or load Microsoft's own `msvcrt.dll` or `ucrtbase.dll` and serve what those import instead, whichever list is
shorter. Neither list has been made against today's services (313 lines in `api_ids.txt`).

What is not yet known.
- Which winemetal calls the game reaches, and how many a frame. Each is a host request. The whole batch run makes
  38,817 host requests on one vCPU (Sprint 386's count of `hvc #8` exits). An exit and its resume alone take 832 to 873 ns (Sprint 132); the time to serve a request end to end is not
  measured. The count a frame, and that time, decide whether the seam needs a cheaper path than today's request.
- Whether Metal can use guest memory without copying. Guest memory is host memory, mapped into the VM, so a vertex
  buffer or texture the game writes already lies in the host's address space. Metal's no-copy buffers need
  page-aligned memory, and the host's pages are 16 KB where the guest's are 4 KB; which buffers can be used in place is
  not measured.
- The shaders. Unity's Direct3D 11 shaders are DXBC bytecode, which DXMT's native half compiles to Metal. That compiler
  runs in the host, at native speed; its coverage of the game's shaders is not measured.
- The adapter the game sees. Today `dxgi.c` reports the laptop's Intel and NVIDIA adapters. DXMT's `dxgi.dll` reports
  the Mac's GPU. The game chooses its settings from what it is told, so this choice changes what the game does next,
  and the contract for it (the laptop's adapters, or the Mac's) is not settled.
- DXMT's build for arm64 outside Wine, and its licence, are not checked here.

How it is judged. The roadmap's gate is a Direct3D 11 test guest whose frame reaches a `CAMetalLayer`, with every
pointer that crosses the seam a `WMTMemoryPointer` the host translates. The game's own Direct3D calls cannot yet be
judged against Windows, since the trace records no COM call (section 1): the recording must hook the device's and the
swap chain's interfaces first.

### 8c. The first frame, then the first scene

What it is. The game's first `IDXGISwapChain::Present` goes through DXMT's `dxgi.dll` to winemetal, which presents a
drawable on the window's `CAMetalLayer`: milestone B. Then the run goes on to the first scene, which the laptop reaches
after 325.4 billion instructions in 62 s (`docs/recentering-2026-10-14.md` 35).

How a frame is judged. The founding direction names the rule: a frame is compared under the numerical envelope the
graphics contract allows, not equality with one GPU's picture (v0.2 §10.2). The laptop's play runs saved frames
(`lap-20261014T041748433Z-73c66e6a-01/frames/`, ten; the `e61fca06` runs, two each), which are the first pictures to
compare against. No envelope is written yet.

What comes before it. The roadmap's step 7, the play path's calls from call 1538 to the first Direct3D call, served and
judged against Windows. And the recordings of section 4, item 1: play mode, every call, the COM calls, recorded input.
Without them 8a to 8c can be built but not judged.

### The order inside the graphics path

1. Record a play session on the laptop with every call, the COM calls and the window messages, and its input.
2. Serve and judge the play path from call 1538 to the first Direct3D call (step 7).
3. The window on AppKit's main thread, with its messages judged against the recording (8a).
4. List DXMT's imports against today's services, build its native half for arm64, and make the seam (8b), measuring
   winemetal's calls a frame and their cost on a Direct3D 11 test guest.
5. The game's first `Present` on a `CAMetalLayer`, compared with the laptop's saved frames (8c), then the first scene.

## Sources

- [DXMT, GitHub](https://github.com/3Shain/dxmt)
- [TTD.exe command-line utility, Microsoft Learn](https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-ttd-exe-command-line-util)
- Angluin, D. (1988). Queries and concept learning. *Machine Learning* 2(4):319-342 (as cited in the research paper §4.1).
