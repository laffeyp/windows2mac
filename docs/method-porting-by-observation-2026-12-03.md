# The method: porting a Windows program to the Mac by observation

Date: 2026-12-03. Status: live. This is the method w2m works by, rebuilt from the findings of
`docs/method-and-theory-interrogated-2026-12-03.md` and the facts of `docs/response-to-review-method-and-theory-2026-12-03.md`.
It names no game except in section 9, which applies it to Hail to the Rainbow. Where the founding direction
(`windows_to_macos_research_direction_v0_2.md`) or the research paper
(`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md`) already states a rule, the section is cited and
the rule is not restated in other words.

## 1. What the method is for

The method takes two inputs, an unmodified Windows x86-64 program and a Windows machine that runs it, and produces a
runtime that runs the program on an Apple-silicon Mac. The runtime has three parts: the x86 instructions translated to
arm64, the Windows functions the program calls served by the host, and the graphics calls carried to Metal. The method's
claim about that runtime is narrow and checkable: over every stretch of the program that Windows was recorded running,
the program on the Mac does nothing it could tell apart from Windows, under the relation each kind of observation allows
(v0.2 §3). Where no recording reaches, the method claims nothing. In kind it is differential testing (McKeeman 1998),
with Windows as the second implementation and the program as the source of test cases; Martignoni et al. (2009) found
defects in each of QEMU, Valgrind, Pin and BOCHS that years of running real software had not shown, which is why the
program's own inputs are never the only ones (rule 5).

The method failed once in a way this version is built to prevent. From Sprint 068 to Sprint 388 w2m ran 320 sprints
without the game reaching a point past the one it reached at Sprint 068, because the recordings ended in the Intro and
the judge ended with them, while the judge's reports ("conforms, 0 defects") did not say how little they covered.

## 2. Terms

| Term | Meaning |
|---|---|
| reference machine | the Windows machine whose runs are the truth; bare hardware, its profile recorded with every run (v0.2 §11.1) |
| program | the unmodified Windows program being ported: its executable, its DLLs, its data |
| session | one way of running the program: its command line, and the input played into it, from a stored input script |
| recording | one run of one session on the reference machine, with everything section 4 lists |
| recording set | several recordings of one session; a value conforms when some recording shows it, and a value some show and some do not is one Windows varies |
| observation | one value the program can see: a return value, a buffer a call wrote, a message, an instruction's result, a pixel |
| relation | the rule under which an observation on the Mac is held equal to Windows' (section 5) |
| judge | the code that compares w2m's observations with the reference's under the relations, and states its coverage |
| grain | what a judge compares: instructions, a function family, the program's calls, frames, speed |
| row | one probe result on the reference machine: a function called with one input, everything it returned and wrote |
| stop | the point where w2m's run of the program cannot go on: a missing instruction, an unserved function, an argument shape no row covers, a divergence, or the recording's end |
| coverage statement | a judge's account of what it saw and did not see, as counts (section 7) |
| plant | a fault put into w2m or into a judge's input on purpose, to show the judge fails on it |
| hypothesis | an answer w2m gives that no observation backs; marked as such until a row confirms it (v0.2 §11.1) |
| snapshot | the whole state of a w2m run at one point, from which later runs start |

## 3. The rules

Each rule comes from a finding of the interrogation; the finding is named after it.

1. **The judge comes before the build.** No piece is built for a stretch of the program no recording covers, except as
   a hypothesis (rule 7). Finding: the frontier stopped where the recordings stopped (M1).
2. **Every judge states its coverage.** A result reads "conforms over X of Y", with X and Y counted (section 7); a judge
   that cannot count Y is not yet a judge. Finding: "conforms" meant the first 32 calls a function in one scene, and no
   report said so (M2).
3. **Every kind of observation has its relation.** The six relations of v0.2 §3 are each enacted or the kind is listed
   as unjudged; an unjudged kind is never reported as conforming. Finding: two of six enacted (T1).
4. **Every blind spot is planted against.** Each item a coverage statement lists as unseen gets a plant once the
   judge claims to see it, and each relation gets a plant that breaks it. Finding: no plant ever tested the trace's
   limits (M3).
5. **Three sources of input at every grain.** Rows from the recordings, rows from inputs generated over the space the
   documentation defines, and held-out rows the implementer did not see. A piece checked on recorded inputs alone is
   reported as such. Finding: only the instruction judge generates its inputs (M2, T4).
6. **A figure is measured before the work that moves it.** A step that exists to move a figure measures it first, on
   the load it is for, and again at its close. Finding: step 6 ran 120 sprints without measuring several vCPUs' speed
   (M4).
7. **Past the recording's end, only progress is judged.** w2m may run past the end, with every answer there marked a
   hypothesis; the run is judged only on not stopping, and the stretch becomes judged when a recording covers it (paper
   §5.3, rule 4).
8. **Runs start from snapshots.** A fix is tested from the latest snapshot whose state the fix cannot change, not from
   the program's first instruction (paper §4.3). Finding: every fix reruns the game from its start.
9. **Records are whole.** Every run's record holds its real inputs' hashes and is kept; a record that hashes empty bytes
   or is deleted is a defect. Finding: game records stamp the empty hash and gates delete them (M5).
10. **The method is proven reusable only by a second program.** Until a second program has run, the method is a
    method for one program (T4; paper §7).

## 4. The reference: what a recording holds

A recording is the evidence everything else is judged against, so it is specified first and completely.

- **Every call.** Every call through every import of every image the program loads, the images loaded after start
  (plugins, middleware) included, streamed to disk; no first-N limit. The recorder's own effect is measured: the same
  session run with the recorder and without it, on frames a second and the main thread's progress, and the difference
  reported with the recording.
- **What each call saw and did.** Its integer and floating-point arguments, its return value, its last error, and the
  memory it wrote, read through the function's signature (`specs/signatures.json`): a `ReadFile` row holds the bytes it
  put in the buffer, a query holds the structure it filled.
- **The interface calls.** Calls through COM interfaces (Direct3D 11, DXGI, XAudio, the input APIs reached that way),
  hooked on each interface's methods when the program obtains it.
- **The window and its input.** Every window message the program receives and sends, and the input events played in.
- **The machine's side.** Per-thread instruction counts from performance counters, each `Present` with its time,
  frames saved at fixed points, system calls a frame.
- **Code reached.** The program's executed basic blocks, from Time Travel Debugging or a block-coverage tool, for the
  growth measure of paper §5.4 (section 7).
- **The manifest.** Session, input script hash, reference profile, recorder version, file hashes, and the recording's
  own coverage statement: calls counted against calls recorded, which must be equal.

A session is a stored input script played by the reference machine's input player, so it repeats. Each session is
recorded at least as many times as the set of values Windows varies needs to settle; how many is itself measured, by
recording until a new recording adds no new value.

## 5. The relations

From v0.2 §3, each with the kinds it applies to and what the judge needs to enact it.

| Relation | Applies to | What the judge does |
|---|---|---|
| exact bits | integers, flags, bytes a call wrote, an instruction's results | equal, byte for byte |
| state relation | pointers, handles, ids the system assigns | held through one-to-one maps between the two runs' values, not by nullness alone |
| allowed outcome set | values Windows varies across recordings | conforms when some recording in the set shows it |
| partial order | calls across threads, messages, waits | each thread's order kept; across threads, only the orders the program's synchronisation forces |
| numerical envelope | floating-point results with documented latitude, frames | within the bound the relevant contract states (v0.2 §10.2) |
| progress obligation | waits, timeouts, the run past the recording | the run makes progress: no stop, no hang, the program's own deadlines met |

A kind with no relation enacted is listed in the judge's coverage statement as unjudged.

## 6. The judges

| Grain | Observes | Inputs | Reference |
|---|---|---|---|
| instructions | every architectural result of each instruction class, faults included | generated over every encoding and boundary states; held-out seeds | the reference machine's own CPU, bare hardware |
| function family | everything a call returns and writes, its effect on later calls | rows from the recordings' calls; generated over the documented argument space; held-out | probes on the reference machine |
| program | the whole call stream, messages, interface calls | the recording set of each session | the recording set |
| frame | pixels of saved frames | the recorded sessions | the reference machine's saved frames, under the envelope |
| speed | frames a second, instructions a second per thread, host crossings a second, idle and busy time per vCPU | the recorded sessions, play mode | the reference machine's figures for the same session |

Each judge emits its verdict and its coverage statement into the run's record, and each has its plants (rule 4).

## 7. The measure of progress

Progress is how much of what Windows did w2m has reproduced and judged. Every judged run reports these counts:

- calls judged, of calls the recordings hold, per session;
- distinct functions served and judged, of those the recordings call; of those the program declares;
- basic blocks w2m executed, of those the reference executed (the growth measure);
- sessions passed, and seconds of each session reached;
- frames judged, of frames saved.

A number that does not rise over a stretch of work is the sign rule 1 exists for: the work is not reaching new parts of
the program.

## 8. The loop

1. **Record.** A session not yet recorded, or longer than the last, is recorded to section 4 on the reference machine.
   Exit: the recording set, with a coverage statement whose calls counted equal calls recorded.
2. **Run.** w2m runs the session from the latest valid snapshot until it stops.
3. **Classify the stop.** A missing instruction goes to the instruction judge; an unserved function or an uncovered
   argument shape to a function family; a divergence to the family whose call diverged; the recording's end to step 1.
4. **Probe.** The family's rows are taken on the reference machine from all three sources (rule 5).
5. **Build** the piece against the rows.
6. **Judge** the piece at its own grain, then the program over everything recorded, with coverage stated.
7. **Plant** against the new judge's claims and blind spots.
8. **Snapshot** past the piece, and go to step 2.

Speed work runs in the same loop: its figure measured (rule 6), the piece built, the figure measured again on the same
session. When several stops are open at once, candidate answers are tried from one snapshot in parallel and judged
together (paper §4.2).

## 9. Applying the method to Hail to the Rainbow

The ten rules applied to the project as it stands. Each piece names the rule it serves and what closes it. The order is
the dependencies'; section 4 of the response to the review lists the same work by need, and the mapping follows.

| Piece | Rules | Closes when | Response §4 item |
|---|---|---|---|
| A. The recorder made complete: no 32-call limit, buffers written, floats, interface calls, late images, messages | 2, 4 | a test program's every call, buffer and interface call is in its recording, each shown by a plant; the recorder's effect on the game measured on the laptop | 1 |
| B. Sessions recorded: batch re-recorded complete; play with recorded input through the menu and the first level; then longer, toward 15 minutes | 1, 2 | each session's recording set stored with its coverage statement; the number of recordings each set needs measured | 1 |
| C. The program judge rebuilt on section 5's relations and section 7's counts, and the batch stretch judged again against the complete recordings | 2, 3, 4 | the batch stretch's verdict over all its calls, with its coverage statement; each relation planted | 1, 5 |
| D. The function families given generated and held-out rows, the play path's families first | 5 | every family on the play path has rows from all three sources | 3 |
| E. Snapshots of a run | 8 | a run started from a snapshot reaches the same stop, with the same calls, as a run from the start | 8 |
| F. The play frontier: from call 1538 to the first Direct3D call, then the window, the Direct3D 11 boundary through DXMT and the first `Present` | 1, 7 | each stretch judged against B's play recordings; the first frame within its envelope against the saved frames | 2, 6 |
| G. Speed under play: the figures of section 6 measured on a play session at 1, 2 and 4 vCPUs before more lock work | 6 | the play session's frames a second and its per-vCPU idle and busy time recorded on the Mac and on the laptop | 7 |
| H. A second program, run unchanged through the same loop | 10 | its stops counted and classified; the pieces it needed that the first did not | 4 |
| I. Whole records: real input hashes, records kept | 9 | every run's record carries its inputs' hashes and survives the gates | (not in §4) |

A comes first, because every later piece is judged on what A records. B follows A; C follows B. D and E can run beside
C. F needs B, C and E. G needs a play session under w2m, so it follows F's first stretch. H follows F's first frame, so
the second program meets a method that has been through every step once.

The existing pieces stay: the instruction judge already meets rule 5 and moves to the laptop's CPU as its reference
(today GitHub runners' virtual machines); the family judge and the call comparison are the base C and D extend; the
runtime, the translation cache and the gates are unchanged. The several-vCPU lock work stops until G has measured the
figure it is meant to move.

## Sources

- McKeeman, W. M. (1998). Differential testing for software. *Digital Technical Journal* 10(1).
- Martignoni, L., Paleari, R., Fresi Roglia, G., Bruschi, D. (2009). Testing CPU emulators. *ISSTA 2009*.
  [academia.edu](https://www.academia.edu/181677895/Testing_CPU_emulators)
- [TTD.exe command-line utility, Microsoft Learn](https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-ttd-exe-command-line-util)
