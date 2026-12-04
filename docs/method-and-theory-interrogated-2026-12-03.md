# The method and the theory, interrogated

Date: 2026-12-03. Status: analysis. It takes the method and the theory w2m is built on, as
`docs/review-2026-12-03-method-and-theory-r2.md` states them and as the founding direction
(`windows_to_macos_research_direction_v0_2.md`) and the research paper
(`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md`) define them, and tests each claim against what
the project has built and measured. Its companion, `docs/response-to-review-method-and-theory-2026-12-03.md`, gives the
facts of the recordings, the graphics path and the speed figures; this document asks whether the ideas hold.

Each claim is stated, then tested, then given one of four verdicts: **holds**, **holds narrowly** (true of what it
covers, and what it covers is small), **does not hold**, or **untested**.

## The method

### M1. The running game drives the build

**The claim.** The unmodified game runs until it stops at a missing instruction, an unserved function, an uncovered
argument shape or a divergence from Windows; the missing piece is built, and the game runs again, stopping later
(review, "The method").

**The test.** In its first week the frontier took the game from its first stop, `GetSystemTimeAsFileTime` 13
instructions in (Sprint 038), to 80.9 billion instructions (paper Table 1, 7 to 14 October). The Python host reached the
168-line batch log, milestone A, at Sprint 068. The Rust host today stops at the same place, by rule: once its log holds
the reference's 168 lines and its main thread the reference's 217 calls (`crates/w2m_vm/src/batch_stop.rs`). From
Sprint 068 to Sprint 388 the point the game reaches has not moved. The work of those 320 sprints went into the Rust
port, the translation cache, several vCPUs and the re-take of the reference values on the laptop.

**Verdict: holds narrowly.** The frontier drove the build fast while the game had somewhere new to go, and stopped when
the recordings stopped. A frontier that ends where the reference ends cannot drive the build past it: the game is the
specification only as far as Windows has been recorded running it.

### M2. Windows is the judge, at three grains

**The claim.** Windows judges every instruction class, every function family and the game's own calls; a piece that
passes is correct "in a strong, checkable sense" (review, "Does the method reach the goal?").

**The test, by grain.**

- *Instructions.* 458 classes over 250,840 cases, every encoding the generator makes, starting states drawn from width,
  sign and floating-point boundaries, a page-edge fault for each memory form; 456 conform
  (`store/case_runner/class-runs-2026-10-29.json`). The cases are generated, not taken from the game. The reference is
  GitHub runners' Intel CPUs under Azure's hypervisor, not bare hardware; the founding direction names "native x86-64
  Windows" as the physical reference for instruction observations (v0.2 §11.1).
- *Functions.* 68 families over 275 runs, 273 conforming. Each probe is hand-written C with one fixed scenario per row
  (for example `probes/create_file/create_file.c`); its rows are whatever its writer chose to print.
- *The game's calls.* Here the judge is weakest, in four ways, each read from the code:
  1. The trace keeps the first 32 calls of each function (`tools/jit_capture/call_trace.h` 33). Laptop run
     `c8814547-01` counted 69,601,860 import calls and traced 3,499. A defect that first shows on a function's 33rd call
     is not seen; `ReadFile` alone was called 46,613 times in that run, and 32 were compared.
  2. A trace row holds eight integer arguments, the return value and the last error (`call_trace.h` 17-28). It holds no
     memory effect: the bytes `ReadFile` writes into its buffer, a structure a query fills, are not recorded. No
     floating-point argument or return is recorded, and images loaded after start (plugins, `steam_api64`) are not
     hooked. Calls through COM interfaces, Direct3D 11 and DXGI among them, are not traced.
  3. The comparison's relations are loose by design (`crates/call_compare/src/lib.rs` 8-16): a pointer is compared only
     as null or not, a float is not compared, a last error only when the return says the call failed, and a value
     conforms when *any* of the 14 Windows runs shows it.
  4. The 14 runs are batch runs of the Intro. No play run is in the set.

**Verdict: holds for instructions; holds narrowly for functions; holds narrowly for the game's calls, and there the
narrowness is severe.** "Conforms, 0 defects" on the game's calls means: of the integer values the first 32 calls of
each imported function returned in the Intro in batch mode, none fell outside what some Windows run showed. That is a
real check. It does not support the review's "correct in a strong, checkable sense" for the game as a whole.

**Prior art.** Differential testing of CPU emulators against hardware found defects in each of QEMU, Valgrind, Pin and
BOCHS, all widely used and long run on real software (Martignoni et al., "Testing CPU emulators", ISSTA 2009). Software
running is weak evidence of an emulator's correctness; the instruction judge's generated cases are the right answer to
that, and the game-call judge has no such cases.

### M3. A check counts only once a planted fault has made it fail

**The claim.** Every card carries its plants, and each close quotes the judge that caught each one (review).

**The test.** The rule is kept, and it works: it found two judges weaker than their builders claimed. At Sprint 386 a
changed row in the stored lock-timing split passed a judge that checked totals only. At Sprint 385 a 10,000-APC test
caught the APC queue taken outside its lock in 0 of 126 runs. But a plant tests only the fault someone thought to plant.
No plant has ever tested the trace's 32-call limit, its missing buffers or its missing COM calls, because no one planted
a fault there; the judge's blind spots in M2 were never planted against.

**Verdict: holds.** A planted fault shows a judge can fail; it does not show the judge covers what matters. That needs a
statement of what each judge observes, which M2 shows is missing for the game's calls.

### M4. The plan orders the performance work, each step naming its figure

**The claim.** Each step of `docs/rust-port-plan-2026-10-24.md` names the one figure it moves and the judge that measures
it, and closes only on its gate.

**The test.** Steps 1 to 5 closed on their gates. Step 6, several vCPUs, has run since Sprint 269, about 120 sprints;
its gates G1 and G3 are met and G4 to G6 are absent (`docs/step-6-census-2026-10-30.md`). The figure step 6 exists to
move, the game's speed on several threads, has not been measured once: no run has used four vCPUs or six busy threads.
The lock work measured at Sprint 386 came to about 0.3 s of a 151 s two-vCPU run.

**Verdict: does not hold for step 6.** The step ran 120 sprints on design and lock work before measuring the figure it
names. The rule is right; it was not followed where it mattered most.

### M5. The discipline: one concept a sprint, records over accounts, decisions written down

**The claim.** Signal-Driven Development (`sdd-kit-3/`): every run leaves a structured record the build reads; decisions
the artifacts settle are made and written with their grounds (review, "The method").

**The test.** Decisions are written with grounds, cards come before their work, and the gates hold the trees they ran on.
But the records were partly empty: 27 of the 29 cards from 360 to 388 declare no signals; each gates run writes a
record of the game run and deletes it before the next (`scripts/gates.sh` 178); and every game record stamps its initial
state and injected inputs with the hash of empty bytes (`crates/w2m_vm/src/record.rs`). The project has run 388 sprints
in 61 days; `BLACKBOARD.md` is 582 KB; the user stopped the project on 2026-11-27, when probes had run on GitHub's runner
for about forty sprints against a standing decision that they run on the laptop, and again on 2026-12-03.

**Verdict: holds narrowly.** The discipline keeps an audit trail and catches defects in what it checks. It did not keep
its own records full, and it did not keep the work aimed at the goal: its reviews checked cards against cards, and none
until this one asked how much of the game the judge sees.

## The theory

### T1. Correctness is a relation over what the program can observe

**The claim.** What must match is what the game can observe, each kind under its own relation: exact bits, a state
relation, an allowed outcome set, a partial order, a numerical envelope, a progress obligation (v0.2 §3).

**The test.** The relations are sound and well chosen. Of the six, the game-call judge applies exact values (integers),
a state relation of a weak kind (system-assigned values held through one-to-one maps, pointers by nullness), and an
allowed outcome set (a value conforms when some run shows it). It applies no partial order beyond pairing threads, no
numerical envelope (floats are not compared at all), and no progress obligation (a run past the reference is not judged).
The class judge compares exact bits and holds FSIN and FCOS open rather than under an envelope.

**Verdict: holds as theory; enacted for two of its six relations.** The theory names what must be checked; the
judges check a part of it.

### T2. Do each piece of work at the earliest valid stage

**The claim.** Fix the game, the Mac and the installation, and compile away what no longer depends on live input:
partial evaluation, "a compiler for one game on one machine" (v0.2 §2, §6; review).

**The test.** One form is built: UnityPlayer.dll translated ahead of time and installed from a cache, which halved the
in-VM compile time (1,285-1,296 ms to 678-694 ms, Sprint 263). Stable lookups collapsed to constants, specialised object
operations, precomputed graphics pipelines: none is built.

**Verdict: holds where tried; mostly untried.** Ahead-of-time translation is also what Rosetta 2 does (v0.2 §6 says so);
the specialising compiler the theory describes does not exist yet.

### T3. Complete behavioural specifications can be turned into correct implementations by generation and verification

**The claim.** The founding premise: the project's own generation and automated verification system turns complete
specifications into correct implementations; a contract compiler derives tests, generators, checkers and trace
normalisation from machine-readable contracts (v0.2 §1, §11.2).

**The test.** The contracts exist as row files: 75 contract ids, 121 versions under `contracts/`, each the expected
answers of a probe, read by the family judge. None is compiled into anything. The implementations, the C guest runtime
and the Rust host, are written by hand, card by card, and checked against the rows. No contract generates a test case;
the only generated cases are the instruction judge's, which come from the encoding generator, not from a contract.

**Verdict: untested.** The project has built the verification half of the premise and not the generation half. What it
practises is test-driven porting against recorded Windows behaviour, which is useful and is not the premise.

### T4. The frontier is active learning, approximately correct on the distribution sampled

**The claim.** Probes are membership queries; conformance testing stands in for equivalence queries; so at best the
runtime is approximately correct on the distribution the recordings sample (paper §4.1, after Angluin 1988).

**The test.** The framing is honest about its limit, and the limit is worse than it says. Angluin's replacement of an
equivalence oracle by testing gives its guarantee for examples drawn independently from a distribution. The game's
trace is one dependent trajectory per run, cut to 32 calls a function, from one scene, in batch mode; 14 runs of the same
stretch are close to one sample, not 14. The family probes are queries chosen by hand around the game's own calls. So
the guarantee does not reach even "the game's distribution"; it reaches the Intro's first calls. The paper's guard,
rows from generated inputs and held-out rows, then a second game (§5.5), is not built.

**Verdict: holds as a limit; the project sits well inside it.** The theory correctly predicts that the runtime is
certified only where it was sampled. The sampling is one scene.

### T5. Batch mode stands in for play

**The claim.** Implicit in the plan: milestone A is batch-mode parity, and steps 1 to 6 are measured on the batch run.

**The test.** The batch run passes `-batchmode -nographics`, so Unity forces a null graphics device ("Forcing GfxDevice:
Null" in the batch logs). The play run leaves the batch path at its call 1538 of 4,067 (run 38113343972) and goes on to
IMM32, raw input, DXGI and Direct3D 11. The game's demand figures (4.6 billion instructions a second over six threads,
37,600 system calls a second) are play figures; the batch run's thread mix and call rates have not been compared with
them.

**Verdict: untested.** No measurement shows the batch run behaves like play in the ways steps 4 to 6 rely on.

### T6. One vCPU's rate, multiplied, reaches play

**The claim.** One vCPU at about 3.2 billion instructions a second clears the busiest thread's 1.33 billion 2.4 times;
the game's 4.6 billion needs about 1.4 vCPUs (review, "The speed arithmetic").

**The test.** The 3.2 billion is measured on the instruction clock, which skips time when no thread can run
(`tools/guest_runtime/runtime.h` 296-298): 80.3 billion instructions in 24.6 s of VM time, in a run of about 102 s of wall
time. On two vCPUs on the wall clock the same work takes 150-152 s. No run has used four vCPUs or six busy threads, and
the 211 s of thread hand-overs on two vCPUs mixes idle and running time (`crates/w2m_vm/src/run.rs` 2112, 2279-2283).

**Verdict: untested.** The arithmetic is right and its premise, that the per-vCPU rate holds under several threads,
real waits and host service, has no measurement behind it.

## What holds, and what the method must become

**What holds.** The instruction judge, with generated cases over every encoding. The observable-relation theory as a
statement of what correctness is. Ahead-of-time translation. The planted-fault rule. The batch stretch running to its
reference stop on one vCPU and two.

**What does not hold, or is untested.** The game-call judge as evidence of the game's correctness beyond the Intro's
first calls. The generation half of the founding premise. Batch mode as a stand-in for play. The speed arithmetic under
real load. The plan's rule of measuring the figure first, in step 6.

**What the method must become.** The judge first, then the build it judges:

1. **The judge sees the game.** Recordings of every call, not the first 32; the memory each call writes and the floats it
   passes; the COM calls; play mode with recorded input, through the first level and well past the first scene. The
   comparison holds each kind of value under the relation the theory names for it, the numerical envelope and the
   progress obligation included.
2. **The judge is told what it does not see.** Each judge states what it observes, and a plant is made against each
   blind spot it names, so a passing run says how much of the game it covers.
3. **The frontier moves again.** With longer recordings the stop rule moves past the Intro, and the game, run until it
   stops, drives the build into the play path, the window and the graphics boundary, as it drove the first week.
4. **The distribution widens.** Generated inputs and held-out rows for every function family, as the instruction
   judge already has; then a second game.
5. **Measure before building.** Every step's figure measured before its build work starts; for several vCPUs, the game's
   rate on four vCPUs and six threads before more lock work.

## Sources

- Martignoni, L., Paleari, R., Fresi Roglia, G., Bruschi, D. (2009). Testing CPU emulators. *ISSTA 2009*; extended as
  "A methodology for testing CPU emulators", *ACM TOSEM* 2013. [academia.edu](https://www.academia.edu/181677895/Testing_CPU_emulators)
- Angluin, D. (1988). Queries and concept learning. *Machine Learning* 2(4):319-342 (as cited in the research paper §4.1).
- The project's own sources, by path, in each section above.
