# Response to the review of the method and theory — what works, and what must be done

Date: 2026-12-04. Status: response. It answers `docs/review-2026-12-03-method-and-theory-r2.md` against the whole
project: the code, the stored Windows runs, the roadmap (`docs/rust-port-plan-2026-10-24.md`), the founding direction
(`windows_to_macos_research_direction_v0_2.md`) and the research paper
(`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md`). Every figure was read from the tree on
2026-12-04; the path follows it. Where a figure could not be settled, the text says so.

The review lists four things between here and a played game and calls them the remaining work. This response treats
them, and the review's other gaps, as necessities: until they are met, w2m is proven on one slice of one game, and
building further on that slice builds a small part of the goal.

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

**So "conforms" means:** the first 32 calls of each imported function, made in the Intro scene in batch mode, agree
with Windows. That is a strong check of what it covers and covers almost nothing of the game. The play path, which
leaves the batch path at call 1538 of play run 38113343972, has never run under w2m.

## 2. What really works

- **x86 instruction semantics.** 458 instruction classes over 250,840 cases, every encoding the encoding generator
  makes, with starting states drawn at random from width, sign and floating-point boundaries and a page-edge fault case
  for each memory form; 456 classes conform, FSIN and FCOS open in the last bit (`store/case_runner/class-runs-2026-10-29.json`,
  `crates/w2m_vm/src/bin/class_judge.rs`). These cases are generated, not taken from the game, so this judge already
  meets the review's generalisation rule for the CPU. The reference results come from GitHub runners' Intel CPUs, not
  the laptop.
- **Windows functions, as far as their probes go.** 68 families over 275 stored runs, 273 conforming. Each probe is
  hand-written C with one fixed scenario per row, built around the game's own calls (for example
  `probes/create_file/create_file.c`), so this judge certifies the functions on the game's own inputs only.
- **The game's batch stretch.** It runs to its reference stop on one vCPU and two, conforming over what the trace
  holds (section 1).
- **Ahead-of-time translation.** UnityPlayer.dll is translated before the run and installed from a cache: the batch
  run's in-VM compile time fell from 1,285-1,296 ms to 678-694 ms (Sprint 263), and a worst frame's compiles from 54,996
  to 19,201 (Sprint 266).
- **One vCPU's speed.** 80,321,378,591 instructions in 24.6 s inside the VM, about 3.26 billion a second, on the
  instruction clock (`build/batch_run/record-1795887618000000000`); an exit and its resume cost 832 to 873 ns (Sprint 132).
- **The checking discipline.** Each check is trusted only after a planted fault has made it fail; the gates rerun the
  class runs, the family runs and the batch run on every change; each run leaves a record the gates check and replay.

## 3. The review's points, against the project

### 3.1 The method

The review describes the frontier (the game run until it stops, the missing piece built and judged against Windows)
and the plan's ordered steps. Both are as the records show: the first stop was `GetSystemTimeAsFileTime` 13
instructions in (Sprint 038), and 80.9 billion instructions were reached within the paper's record of 7 to 14 October.
What the review does not say is how little of the game the judge sees (section 1). The method's strength, Windows as
the judge, is only as wide as the recordings.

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

The work since Sprint 269 has gone into step 6, several vCPUs, measured against the batch stretch. The batch stretch
is where the judge works today, so it is where step 6 could be measured. Items 1 and 2 widen the judge; until they are
done, every further step is measured on the same slice and cannot show progress toward play. The order of work after
this response puts the evidence first: complete, longer Windows recordings, then the play path judged against them,
then the rest in the order above.

## Sources

- [DXMT, GitHub](https://github.com/3Shain/dxmt)
- [TTD.exe command-line utility, Microsoft Learn](https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-ttd-exe-command-line-util)
- Angluin, D. (1988). Queries and concept learning. *Machine Learning* 2(4):319-342 (as cited in the research paper §4.1).
