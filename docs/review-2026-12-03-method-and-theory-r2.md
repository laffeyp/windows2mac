# Review — the method w2m is built by, and whether it reaches the goal, round 2

Date: 2026-12-03. Status: review. This round supersedes `docs/review-2026-12-03-method-and-theory.md` (round 1, the
same day, untracked), which stated the method, the theory, where each is written, and a verdict. Round 1's spine stands;
this round adds what it left out: the measured speed arithmetic that decides whether the game plays rather than merely
runs, the method's own analysis of its cost, the formal limit already on file behind the coverage risk, and the file
path behind every claim. Standalone; assumes no prior reading; proposes no code; gates nothing.

## The goal

One Windows game — Hail to the Rainbow (Steam app 1699230) — running on this Apple-silicon Mac, unmodified, at playable
speed, obtained and launched from the Mac command line with no Windows installation. The milestone that proves the
premise is a single drawn frame: the game putting a picture on the screen through Metal. Play follows, then the
command-line product (milestones D and E, the plan's steps 11 and 12).

## The method

Two movements, one discipline.

**The frontier built the correctness base.** The unmodified game ran inside the layer until it stopped — at an x86
instruction the translator lacked, a Windows function the runtime did not serve, an argument shape no reference
covered, or a result that disagreed with a recorded Windows run. The missing piece was built, checked, and the game
ran again, stopping later. From the first stop (`GetSystemTimeAsFileTime`, 13 instructions in, Sprint 038) to 80.9
billion instructions took one week. The game was the specification, read one stop at a time, and Windows was the judge
at three grains:

- every x86 instruction class, case by case, against results recorded on a real Intel CPU: 456 of 458 classes conform,
  FSIN and FCOS open in the last bit of 18 cases;
- every family of Windows functions, row by row, against probe programs run on the reference Windows laptop: 68
  families over 275 stored runs, 273 conforming on one vCPU (Sprint 385);
- the game's own call stream, against recordings of the same game on Windows: 10,513 calls, conforms, 0 defects, on
  one vCPU; 10,489 on two (Sprint 387).

A check counts only once a planted fault has been shown to make it fail. Every sprint card carries its plants, and the
close quotes the judge that caught each one.

**The plan orders the performance work.** `docs/rust-port-plan-2026-10-24.md` fixes the sequence to the frame: the
host redesigned, one vCPU to the batch run, the main library translated ahead of time, several vCPUs, the play path's
calls, the window, the Direct3D-to-Metal boundary, the first frame, play measured. Each step names the one figure it
moves and the judge that measures it, and a step closes only on its gate. Step 5 closed at Sprint 268; step 6 is
current, at Sprint 388, card 3 of the host-requests design.

**The discipline runs both.** Signal-Driven Development (`sdd-kit-3/`): one concept a sprint, one observation
contract, one verdict. Every run leaves a structured, machine-readable record, and the build reads the record, not a
person's account of what seemed to happen. Decisions the project's own artifacts settle are made and written down with
their grounds; only genuinely open choices go to the owner. The card now open is Sprint 388, sixty-one days from the founding direction (2026-10-03).

The frontier as run is sequential: one candidate answer a stop, a wrong choice surfacing at the next divergence after
a full rerun. The parallel form is analyzed and unbuilt:
`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md` frames the frontier as active learning of a
reactive system and proposes forking over candidate answers with pruning by conformance, bandit allocation over
branches, and snapshots that turn the rerun cost from quadratic in the number of stops to linear (its §4.2-4.3). The
analysis is on file; the machinery is not built.

## The theory

Two ideas hold the method up, and one limit bounds it.

**Correctness is a relation over what the program can observe, not sameness of internals.** The Mac's registers, kernel
objects, scheduler and GPU differ from Windows' and stay different. What must match is what the game can see: returns,
error codes, memory effects, faults, synchronization, callbacks, file effects, clock readings. Each kind of effect is
checked under the relation that governs it — exact bits, a state relation, an allowed outcome set, a partial order, a
numerical envelope, a progress obligation (`windows_to_macos_research_direction_v0_2.md` §3). One recorded Windows run
is a witness, one legal behavior, never the only acceptable result. The contract is exactly as strict as Windows and
no stricter, and it is what lets the Mac implement a function any way it likes so long as the game cannot tell.

**Do each piece of work at the earliest valid stage, and compile away the rest.** Fix the game, fix this Mac, fix the
stable facts of the installation, and what a general emulator would decide at run time becomes constant: known code is
translated before the game runs (UnityPlayer.dll: 998,222 blocks walked ahead of time, 128,456 installed in a batch
run), stable lookups collapse to constants, and only what genuinely depends on live input stays dynamic (v0.2 §2, §6).
The organizing principle is partial evaluation: a compiler for one game on one machine.

**The limit: the guarantee is distribution-shaped.** The probes are membership queries and the conformance tests stand
in for equivalence queries, so at best the learned runtime is approximately correct on the distribution the recordings
sample (the research paper §4.1, after Angluin). Rows drawn from one game's inputs certify the runtime on that game's
inputs. The named guard — rows from generated inputs and held-out rows beside the game's own, then a second game — is
in the paper §5.5 and is unbuilt.

## Where it is written

| The claim | Where |
|---|---|
| Correctness as observable relation, the six relations | `windows_to_macos_research_direction_v0_2.md` §3 |
| Earliest-valid-stage, partial evaluation | the same, §2 and §6 |
| The frontier loop, its record, its cost analysis | `docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md` |
| The order of work, each step's figure and judge | `docs/rust-port-plan-2026-10-24.md` |
| The discipline: one concept a sprint, records over accounts, resolve-and-record | `sdd-kit-3/AGENTS.md`, `WORKING_AGREEMENT.md` |
| The decisions that set the system's shape | `BLACKBOARD.md` `## Decisions`, the entries marked `Architecture:` |
| The evidence: probe runs, family runs, game runs, batch streams, gates rows | `store/`, the substrate records under `store/runs/` |
| The loop stated plainly as the method | this review, rounds 1 and 2 |

Round 1's finding stands. The theory is documented, the order is documented, the discipline is documented, and the
evidence is stored and re-run by the gates. What no document carried before round 1 is the plain statement of the loop
as the method itself — that the running game drives the order of the build, and that Windows at three grains is the
sole arbiter of correct. The loop lived in the enactment (388 cards, the gates) and in the research framing; rounds 1
and 2 state it.

## Where the project stands

Step 6 of the plan's 12, mid-Sprint 388 (the request server's record per vCPU thread; the working tree holds that
sprint's uncommitted change). The held figures:

- The batch run conforms: 10,513 calls, 0 defects, on one vCPU; 10,489 on two (Sprint 387). The run stops where its
  Windows reference stopped.
- 456 of 458 x86 instruction classes conform; 68 function families over 275 stored runs, 273 conforming (Sprint 385).
- UnityPlayer.dll is translated ahead of time and installed from a cache: the batch run's in-VM compile time fell from
  1,351-1,362 ms (Sprint 248) to 678-694 ms (Sprint 263), and the worst frame's compile burst from 54,996 to 19,201
  compiles (Sprint 266).
- One vCPU retires about 3.2 billion instructions a second with the cache (Sprints 262-263); an exit and its resume
  cost 832-873 ns (Sprint 132).
- The runtime's services are moving off one shared lock onto locks of their own, each lock measured before it is
  split: the word is taken 66.6-66.8 million times a run, and the largest overlapped waits are FILE_READ at
  221.6-223.1 ms a run (Sprint 386).

There is no window, no graphics, and no sound. The first frame has not been reached. The steps between here and it are
the play path's calls (step 7), the window on AppKit (8a), the Direct3D-to-Metal boundary (8b), and the frame itself
(8c).

## The speed arithmetic

The game's demand, measured on the Windows laptop: 41 million instructions a frame at 112 frames a second, about 4.6
billion a second over six busy threads; the busiest thread 28.9 percent of the work, about 1.33 billion a second; 332
NT and win32k calls a frame, about 37,600 a second, of which 278 a frame are scheduler work the design answers inside
the VM.

Against that demand, the Python-era verdict is stale. The research paper §6, written against the Python host's 255.7
million instructions a second, called the project 18 times too slow for real-time play and put a 50-frame ceiling on
the busiest thread's count. The Rust host retires about 3.2 billion a second on one vCPU. Derived from the two
measured figures: one vCPU clears the busiest thread's demand 2.4 times over, and the 4.6-billion aggregate needs the
equivalent of about 1.4 such vCPUs. The 18-fold gap is about 1.4-fold on paper.

The unmeasured half is the same arithmetic's other side: several vCPUs under play-shaped load. The step-6 census names
both gates absent — instructions a second on four vCPUs against the game's 4.6 billion (G5), and the hot imports' rate
on six threads at once (G6) — and the plan's crossing budget (6,100 to 37,600 host crossings a second in play) has no
play stretch to measure against. The 1.4-fold derivation assumes the per-vCPU rate holds under real synchronization and
host service; nothing has measured that yet.

## Does the method reach the goal?

The verification half is proven, and it is the real asset. Because the judge is Windows itself — at the instruction,
the function family, and the game's own calls — a piece that passes is correct in a strong, checkable sense, and a
piece that fails is a named defect with a recorded divergence. This is why the game already runs call for call to its
reference stop, and why the built work holds: the gates re-run the batch run, the family runs and the class runs on
every sprint, and a check is trusted only after a planted fault has failed it.

The method guarantees what it accepts. Each remaining step builds a named thing the game needs and accepts it only
against Windows; if the steps close, the game draws its frame and plays, and each accepted piece is correct. The
method does not guarantee the remaining pieces are small. The evidence that they are tractable is precedented, named
system by system in the plan's "Against the systems that solved it": QEMU, crosvm and Firecracker for several vCPUs,
Wine's esync-to-ntsync line for waits out of a server, Rosetta 2 and FEX for ahead-of-time translation, DXMT and
Metal Shader Converter for the graphics boundary, Proton's lsteamclient for the Steam bridge.

Four things stand between here and a played game, each named by the project's own artifacts:

1. **The graphics path is unbuilt and is the thinnest-covered ground.** Steps 7 to 8c have not begun. The Direct3D
   boundary carries 131 imports w2m does not yet serve (plan step 8b), and 108 functions the game declares but the
   reference run never called are unserved, one of which a two-vCPU schedule already reached — Sprint 368's stop at
   `KERNELBASE.dll!SleepConditionVariableCS` (`docs/unserved-declared-imports-2026-11-27.md`). The frame is the test of
   the founding premise (v0.2 §1) and it has not run.
2. **Several-vCPU speed is unmeasured.** G5 and G6 are absent; the 1.4-fold aggregate derivation above is arithmetic,
   not a measurement.
3. **Certified on recorded runs, played on new paths.** The distribution-shaped limit of the theory: a menu no
   recording opened, a level no recording reached, meet the runtime where no row certifies it. The guard is named and
   unbuilt.
4. **The judge ends where the recording ends.** Past a recorded run's last row there is no value to compare against,
   and the method falls back on progress alone — the point the research paper names as its design's weakest (§5.3,
   rule 4). Longer recordings push the boundary out; the structure of the limit stays.

The verdict: the method and the theory are coherent, documented, and enacted with a discipline strong enough that any
piece which passes can be trusted. The game runs correctly to its reference stop and holds under re-checking. Whether
it plays turns on the four items above — all visible, all listed by the project's own records, none a flaw in the
method; they are the remaining work the method itself has named. The frame is the test of the whole premise, and it is
steps 7 to 8c away.
