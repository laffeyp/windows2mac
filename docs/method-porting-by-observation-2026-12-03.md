# The method: porting a Windows program to the Mac by observation

Date: 2026-12-03. Status: live.

This is the method w2m works by. It comes from the founding direction (`windows_to_macos_research_direction_v0_2.md`,
cited as v0.2), the research paper (`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md`, cited as
the paper), the rule that what is knowable is entered first (`docs/recentering-2026-10-16-knowable-first.md`), two
analyses of 2026-12-03 (`docs/method-and-theory-interrogated-2026-12-03.md`,
`docs/response-to-review-method-and-theory-2026-12-03.md`), and the review
`docs/review-2026-12-03-method-porting-by-observation.md`, whose points were checked and are applied here. Section 1
states the method without naming Windows, the Mac or any program. Sections 2 to 10 state it for Windows programs on the
Mac. Section 11 traces each founding idea to its place here. Section 12 applies the method to Hail to the Rainbow.

## 1. The method in general form

A reference system $M$ exists and can be run, and a program $G$, the subject, runs on it. The task is to build a new
system $M'$ on which $G$ behaves as it may on $M$. $M$ is too large to copy and too thinly documented to rebuild from
its documents. It is also nondeterministic: on the same input it allows many executions, not one.

For every environment $e$ in a declared space $E$, where an environment is a run's initial state, inputs and clock
readings, the subject's observable behaviour on $M'$ must be among the behaviours $M$ allows in the same environment:

$$\forall e \in E:\quad \pi\big(T(G, M', e)\big) \subseteq_{\mathcal R} \pi\big(T(G, M, e)\big)$$

Here $\pi$ keeps only what $G$ can observe, and $\mathcal R$ is the set of relations of section 7, which say when two
observations count as the same. Only the part of $M$ that $G$ reaches matters (paper §4.1).

Inclusion is not enough. A runtime that runs ten instructions correctly and then stops satisfies it. So the method
asks for three things, after Tretmans's work on quiescence in input-output conformance (1996). Correctness: everything
$M'$ does, $M$ allows. Progress: where $M$ goes on, $M'$ goes on, without a stop, a hang or a missed deadline.
Capability: the subject finishes the operations and sessions the port claims.

No answer enters $M'$ without evidence, and the evidence is of three kinds, kept apart (v0.2 §11.1). A documented
requirement comes from the system's own documents. An observed behaviour comes from a named probe on the reference. A
hypothesis is neither, and is marked until a probe confirms it.

The reference answers in two ways. A probe runs one chosen input on $M$ and returns one allowed outcome. On a
nondeterministic system that shows the outcome is possible. It never shows that another outcome is impossible, so a
probe is weaker than a membership query in Angluin's sense (Angluin 1988). Nothing can tell whether $M'$ is right as a
whole, so the method compares $M'$ with recordings of $G$ on $M$ instead.

Active learning is the frame for this, and it gives no guarantee on its own terms. A statistical bound needs
independent samples, and the calls of one run are not independent. If $n$ independent tests all pass, the chance that
a failure rate of $\epsilon$ or more went unseen is at most $(1-\epsilon)^n$: 299 passing tests rule out a 1% failure
rate at about 95% confidence. The method states such a bound only where its inputs are independent, as generated
inputs can be (rule 5).

The method is differential testing (McKeeman 1998), with the reference as the second implementation. Martignoni and
his colleagues (2009) ran generated instruction tests against real processors and found defects in each of QEMU,
Valgrind, Pin and BOCHS, though all four had run real software for years. A program's own inputs are therefore never
the only ones tested.

$M'$ grows from what can be known without running anything: the documents, the subject's files, the specifications.
Then $G$ runs on $M'$ until $M'$ cannot answer. That point is the edge. The subject decides where $M'$ must learn next,
and the reference decides what is true there (paper §4.1).

The paper (§2-3) took three behaviours of the slime mould *Physarum polycephalum* and replaced each with an algorithm
whose properties are known. The first explores and prunes: at an edge several candidate answers run at once from a
saved state, and the reference cuts the ones it contradicts (tree search with upper-confidence allocation, paper
§4.2). The second puts effort where the subject spends its time (bandit allocation and tiered compilation, paper
§4.2, §4.6). The third keeps memory outside the run: each checked result is stored with the identities of what it
depended on, and redone only when one of them changes (verifying traces and early cutoff, paper §4.3). Two more
mechanisms serve the same end. Halving between saved states finds where a divergence began (paper §4.4), and checks
run in parallel over epochs of one fast run (paper §4.5). All five are guesses about speed, each to be measured. The
method works without any of them.

Where the reference has been recorded and probed, the method claims that $G$ cannot tell $M'$ from $M$. Where it has
not, $M'$ may run, and its answers there are hypotheses.

The method failed once, and the rules below exist because of how. w2m's subject reached the end of its recordings at
Sprint 068 and got no further in the 320 sprints that followed. Translation did not fail. Control did: the work kept
passing checks against evidence that never grew, nothing required it to take the subject further, and the reports did
not say how little the checks covered.

## 2. Three objects, grown together

Three things are unfinished, and each must grow with the others. The contract states what the subject may observe,
with its evidence, the reference profiles it applies to, and its open questions (v0.2 §2, §11.1-11.2). The runtime is
built against the contract. The judge tells a right runtime from a wrong one, and is made of the recordings, the
probes, the relations, the counts of what was covered and the planted faults.

These three came apart in the failure of section 1. The runtime changed, the evidence stayed the same, and the judge
did not say what it could not see. So the judge is built and checked like the runtime: a planted fault backs each claim
it makes, and every stretch of the subject the runtime enters is one the judge can see.

When a check fails, it produces a structured report: the smallest program that shows the failure, its initial state,
the trace up to the first divergence that matters, the contract ids, both machine profiles, and the kind of mismatch
(v0.2 §11.3). The report then takes one of two paths. If the contract is right, the runtime is repaired until it meets
the unchanged contract. If new evidence shows the contract wrong or incomplete, a new version is accepted with its
grounds, and everything that depended on the old version is checked again. No implementation may change an expected
answer in order to pass (v0.2 §11.3).

v0.2 also asks for a compiler that turns each contract into tests, input generators, trace checkers and normalisation
rules (§2, §11.2). It is not built. w2m's 75 contract ids under `contracts/` are versioned row files that judges read.
The judge of section 7, which interprets the contract over the state of two runs, is the first piece of that compiler.

## 3. Terms

| Term | Meaning |
|---|---|
| reference machine | the Windows machine whose runs are the truth: bare hardware, its profile recorded with every run (v0.2 §11.1) |
| subject | the unmodified Windows program being ported: its executable, its DLLs, its data |
| environment | a run's initial state, inputs and clock readings |
| contract | a versioned statement of a behaviour the subject can observe, with its evidence and the profiles it applies to |
| evidence | a documented requirement, an observed behaviour, or a hypothesis (v0.2 §11.1) |
| session | one way of running the subject: a command line and the input played into it from a stored script |
| recording | one run of one session on the reference machine, semantic or performance (section 6) |
| recording set | a declared number of recordings of one session |
| observation | a value the subject can see: a return value, bytes a call wrote, a message, an instruction's result, a pixel |
| relation | the rule under which an observation on the Mac counts as equal to Windows' (section 7) |
| judge | the code that compares two runs under the contract and the relations, keeps their state, and counts what it covered |
| verdict | conforming, contradicted, unresolved or unjudged (section 8) |
| level | what a judge checks: machine, system, composition, application or product (v0.2 §12) |
| row | one probe result: a function called with one input, and everything it returned and wrote |
| stop | the edge: a missing instruction, an unserved function, an argument shape no row covers, a contradiction, or the end of a recording |
| candidate | a proposed answer at a stop, taken from the contract, the documented failure, another implementation or a model's draft (paper §5.1) |
| coverage count | what a judge saw against what there was to see, the second number counted independently (section 6) |
| plant | a fault put into w2m or into a judge's input on purpose, to show the judge catches it |
| snapshot | the state of a w2m run at one point, with everything its later behaviour depends on (rule 10) |

## 4. The rules

1. What a document, a header, a specification or the subject's own files state is entered before any run looks for
   it, each item with its status (section 5). Entering a surface does not mean implementing it. The subject decides
   which parts get built.
2. A piece built from documentation alone is a documented requirement, one checked on the reference is observed, and
   one built from neither is a hypothesis. A judge reports conformance only over documented and observed evidence
   (v0.2 §11.1).
3. A judge reports "conforms over X of Y", and Y is counted by a witness that does not share a counter with X (section
   6). Until 2026-12-03, "conforms" meant the first 32 calls of each function in one scene, and no report said so.
4. Each of the six relations of v0.2 §3 is enacted, or the kind of observation it governs is listed as unjudged. A run
   passes only if one allowed execution of the reference explains all of it. Taking each value from whichever
   recording happens to show it does not count (section 7). Today two of the six are enacted, and the call comparison
   accepts values one at a time from any run (`crates/call_compare/src/lib.rs` 951-1010).
5. Every level draws its inputs from three sources: rows from the recordings, rows generated over the argument space
   the documents define, and held-out rows that the implementer never sees and that never feed back into the
   implementation (paper §5.5). A piece checked only on recorded inputs is reported as such.
6. Each blind spot in a coverage count gets a planted fault once the judge claims to see it. Each relation gets a
   fault that breaks it. The recorder gets a fault that goes around it (section 6).
7. A failed check either repairs the runtime or revises the contract, never both (section 2).
8. The contract decides which implementations are allowed, and measured time picks among them (v0.2 §13). Each piece
   of work runs at the earliest stage at which its inputs are fixed (v0.2 §6). A speed figure is measured on the load it
   is for, before the work meant to move it and again after. Step 6 of the roadmap ran 120 sprints on several vCPUs
   without once measuring their speed.
9. Past the end of a recording, w2m may run on, but every answer there is a hypothesis and the run is judged only on
   progress. The stretch is judged in full once a recording covers it (paper §5.3, rule 4).
10. A snapshot holds guest memory, registers, every thread, pending operations, the virtual clocks, synchronisation
    objects and host-side resources, and a run started from it must reach what a run from the start reaches. A stored
    result depends on the contract versions, the runtime and judge versions, the configuration, the initial state, the
    input data and the scheduling assumptions. Keeping a result that should have been dropped is a defect in the judge.
    Dropping one that could have been kept only loses time (paper §4.3). A snapshot covers only a stretch whose whole
    state it holds, and it covers more as more services learn to save their state.
11. Every run's record holds the hashes of its real inputs, its contract versions and its profiles, and is kept (v0.2
    §14). No new evidence goes into an incomplete record. Today game records carry the hash of empty bytes, and the
    gates delete them.
12. A runtime grown on one game and run unchanged on a second game of the same engine should need only that game's
    difference (paper §5.5, §7). A second subject proves transfer to that subject alone. Each further subject widens
    the claim.
13. Every unit of work names the dimension of progress it will move (section 9) and states that dimension's figure
    before it starts. It closes when the figure has moved, or closes as not done with the figure stated. If a dimension
    does not move within a declared number of units, the work stops and its direction is reviewed. Passing the same
    checks again is regression testing, not progress.

## 5. What can be known before a run

Static reading of the subject's files misses things. An x64 leaf function needs no entry in the function table
(Microsoft, x64 exception handling), so decoding outward from the table can miss it. `GetProcAddress` takes ordinals
as well as names, so the strings in an image do not list every function looked up at run time. Each surface therefore
carries its status.

| Surface | Source | Status |
|---|---|---|
| imports and delay imports, by DLL and name or ordinal | each image's import tables | enumerated |
| names looked up at run time | `GetProcAddress` strings in each image's data | discovered, incomplete |
| run-time lookups made | the recordings | observed |
| prototypes and documented behaviour | Windows SDK and mingw-w64 headers; Microsoft's documentation | documented |
| instructions reachable without running | functions from the exception directory, exports and entry points, decoded by recursive descent | discovered, incomplete |
| instructions executed | the recordings' block coverage | observed |
| unresolved indirect targets, generated code | nothing static | unknown, listed |
| image formats | each image's machine, subsystem and format | enumerated |

The edge is left with what no file states: undocumented behaviour, the order in which the subject makes its calls, the
arguments it passes, its timing and its scheduling.

## 6. What a recording holds

Full instrumentation slows a run and changes its schedule, so there are two kinds of recording. A semantic recording
holds everything listed below; it is the evidence for the contract and the application judge, and its timing is not
evidence. A performance recording carries only light instruments: per-thread instruction counts, each `Present` and
its time, system calls per frame. It is the evidence for speed. For each session the difference between the two kinds,
in frames a second and in the main thread's progress, is measured and reported.

A call's arguments and return value do not show what happens between calls, so the semantic recording is specified
boundary by boundary. It holds every call through every import of every image the subject loads, images loaded after
start included, streamed to disk with no cap on the count. Each call's integer and floating-point arguments, return
value and last error are recorded, with the memory it wrote, read through its signature in `specs/signatures.json`.

Memory written between calls is recorded where the other side reads it. A Direct3D 11 dynamic buffer is filled through
the pointer `Map` returns and handed back at `Unmap` (Microsoft, "How to: Use dynamic resources"), so its bytes are
taken at `Unmap`. Mapped files and shared sections are read at their points of synchronisation.

The recording also holds calls through COM interfaces such as Direct3D 11, DXGI, audio and input, hooked on each
interface's methods when the subject obtains it. It holds the callbacks the subject receives (window procedures,
thread entry points, APCs, completion routines), the exceptions it receives, and the state it sees at each. It holds
direct system calls and indirect calls that bypass the import tables, found by the instruction-level witness below. It
holds every window message sent and received, the input events played in, and every clock reading by kind, so that a
replay can feed w2m the same readings (v0.2 §3.1).

It holds the basic blocks the subject executed, which section 9 needs. Time Travel Debugging can supply them, but it
records user mode only, replays read-only, runs about 10 to 20 times slower in typical use and writes several gigabytes
in a few minutes (Microsoft, TTD overview); a lighter block-coverage tool is the alternative. Each recording ends with
a manifest: the session, the input script's hash, the reference profile, the recorder's version, the file hashes, the
recording's kind and its coverage count.

The recorder is checked by witnesses that do not share its counters, since two counts kept in one hook agree even when
a class of calls goes around the hook. Test programs with a known number of each kind of event run through it. An
instruction-level record of one stretch gives an independent count of the system calls and import calls the recording
should hold. Planted calls that go around the hook must show up as missed.

A recording set has a declared size. Clocks and system-assigned ids differ on every run, and a rare schedule may not
appear in a hundred runs, so a rule like "record until no new value appears" either never ends or ends too soon. Each
set states how many recordings it holds, which values are normalised before comparison (clocks by their contract, ids
by their lifetimes), and which behaviours it aims to cover. What it does not cover is listed.

## 7. The relations

v0.2 §3 names six relations. The judge needs each one made exact.

| Relation | Applies to | What the judge does |
|---|---|---|
| exact bits | integers, defined flags, bytes a call wrote, error codes, an instruction's defined results | requires byte-for-byte equality, leaving out the undefined flags, padding and unspecified bytes the contract names |
| state relation | handles, pointers, system-assigned ids, objects the host represents differently | pairs each object in one run with one in the other for that object's lifetime: created, passed, waited on, closed, and its value perhaps reused for a new object; aliasing, offsets and ownership are kept |
| allowed outcome set | documented nondeterministic results; values Windows varies | allows an outcome given the state and events before it, not on its own |
| partial order | calls across threads, messages, waits, callbacks, memory accesses | keeps each thread's order, and across threads the orders that synchronisation, causality and the memory model force (v0.2 §9) |
| numerical envelope | floating-point results with documented latitude; frames | allows the tolerance the contract states, with NaN, infinities, denormals and accumulated error covered (v0.2 §10.2) |
| progress obligation | waits, timeouts, wakeups, the run past the evidence | requires the named event to happen under the stated conditions within the stated time or work |

The relations act together. An object returned by one call is passed to another, waited on, closed, and its handle
value given to a new object. A judge that compares values one at a time cannot follow that. So the judge keeps an
abstract state of both runs (each object and its lifetime, each thread's position, each clock) and accepts a run only
if one allowed execution of the reference explains all of it. If it took each value from whichever recording showed
it, w2m could combine outcomes no single Windows run could produce. A recorded schedule is one witness among the
allowed ones (v0.2 §3). Normalising traces may not erase a timeout, reorder a callback or drop a clock comparison to
make two traces agree (v0.2 §3.1).

## 8. Verdicts and levels

A judge gives one of four verdicts for each thing it checks.

| Verdict | Meaning |
|---|---|
| conforming | applicable evidence supports it under the declared relation |
| contradicted | it breaks a documented requirement or a controlled observation |
| unresolved | no evidence shows it allowed, and none shows it forbidden |
| unjudged | no check of its kind was made |

An outcome Windows was never seen to produce is unresolved, not contradicted, unless a contract or a controlled probe
forbids it. Unresolved outcomes go to the queue of probes to run.

There is a judge for each of v0.2 §12's five levels.

| Level | What it checks | Inputs | Reference |
|---|---|---|---|
| machine | instructions, flags, memory accesses, atomics, faults, memory order | generated over every encoding and boundary state; litmus tests for order (v0.2 §9); held-out seeds | the reference machine's CPU, bare hardware |
| system | one function family at a time: handles, objects, loading, threads, files, registry, timing | rows from the recordings; generated over the documented argument space; held-out | probes on the reference machine |
| composition | effects that cross components: a memory write that becomes GPU input, a fault that becomes an exception, a thread's exit that ends another's wait | generated sequences of operations across families (v0.2 §11.2) | probes on the reference machine |
| application | the subject's whole run: calls, writes between calls, messages, interface calls, frames | the recording sets of its sessions | the recording sets, read through the contract |
| product | acquiring, installing, launching, closing and relaunching the subject from one command (v0.2 §1, §12.1) | the product's own operations | the documented product contract |

Each judge writes its verdicts and coverage counts into the run's record, and each has its planted faults (rule 6).

## 9. The measure of progress

A runtime can execute nearly all of a subject's start-up code and none of its play, so no single number measures
progress. Every judged run reports seven figures, per session.

| Dimension | Figure |
|---|---|
| evidence | sessions recorded, their length, and the behaviours characterised, counted by verdict |
| implementation | instructions and services served, of those section 5 lists |
| verification | behaviour judged, counted by verdict |
| execution | the furthest point of each session w2m reaches with nothing contradicted; and $\lvert B_{M'} \cap B_M\rvert / \lvert B_M\rvert$, the share of the blocks the reference executed that w2m executes, per image and stretch (paper §5.4) |
| capability | the subject's operations and sessions completed: the menu, a level, a save, a session's full length |
| reuse | the share of a second subject's needs met unchanged |
| speed | frames a second, instructions a second per thread, host crossings a second, and how long a judge and a fix take |

A unit of work moves one of these (rule 13). Work that moves none is not progress.

## 10. The loop

This is the paper's loop (§5.2) with the rules applied.

1. Enter the surfaces of section 5, with their status, before the first run of a new subject or session.
2. Record a session not yet recorded, or a longer one, in both kinds (section 6), into a complete record (rule 11). The
   step ends with the set, its declared size, and a coverage count its witnesses have checked.
3. Run the session on w2m, from the latest snapshot that holds this stretch's whole state (rule 10) or else from the
   start, with the run streamed to the application judge, until it stops.
4. Sort the stop. A missing instruction goes to the machine level, and an unserved function or uncovered argument
   shape to its family. A contradiction is first traced to its source, then sent to the family whose call caused it.
   An unresolved verdict goes to the probe queue, and the end of a recording goes back to step 2. The search for a
   contradiction's source asks of each prefix whether a contradiction has happened yet. Once true, that stays true,
   so halving between snapshots finds the first point (paper §4.4). Whether the two runs' states differ right now can
   flip back and forth, so it is never halved.
5. List candidate answers from the contract, the documented failure, other implementations and model drafts. With
   snapshots, fork one branch per candidate, up to the free cores, and prune by the ranked rules of paper §5.3; without
   them, try the candidates in turn. Answers that survive are hypotheses.
6. Probe the reference machine to tell the survivors apart, with rows from all three sources (rule 5).
7. Repair the runtime or revise the contract (rule 7). Judge at the stop's own level, then at the application level
   over everything recorded, and count the coverage.
8. Plant faults against the judge's new claims and blind spots.
9. Drop every snapshot and stored result whose dependencies changed. Keep the rest where replaying the affected calls
   alone gives the same answers (paper §4.3). Return to step 3.

Speed work goes round the same loop. The figure is measured on a performance recording's session, the hottest code and
the busiest services are promoted (paper §4.6), and the figure is measured again (rule 8). Checking epochs in parallel
(paper §4.5) needs more than snapshots: each epoch's inputs must be reproducible and its boundary state and outside
effects known, and the method adds it only once those are shown. When several stops are open, the next one is chosen
by the dimension the unit of work names (rule 13).

## 11. The founding ideas, and where each lives

| Idea | Source | Where it lives here | What w2m has built |
|---|---|---|---|
| a porting compiler specialised to one program and one Mac | v0.2 §2 | section 2 | ahead-of-time translation of UnityPlayer.dll |
| correctness as a relation over observable behaviour, with six relations | v0.2 §3 | section 1, section 7, rule 4 | exact values, one map per run for some assigned ids, outcome sets taken value by value |
| clocks as inputs; controlled replay | v0.2 §3.1 | section 6 | none; any clock reading is accepted |
| work at the earliest valid stage; partial evaluation | v0.2 §2, §6 | rule 8 | the translation cache |
| concurrency as legal execution; litmus tests | v0.2 §9 | sections 7 and 8 | litmus tests for several vCPUs (`crates/w2m_vm/tests/litmus.rs`) |
| page geometry as a memory-semantics problem | v0.2 §8 | machine and system levels | each guest page's state and protection held in the host's own table (`crates/virtual_memory`) |
| contracts built from three kinds of evidence | v0.2 §11.1 | section 2, rule 2 | contracts with status and applicability; no evidence kind per answer |
| contracts compiled into tests, generators and checkers | v0.2 §11.2 | sections 2 and 7 | none |
| structured failure reports; repair kept apart from revision | v0.2 §11.3 | section 2, rule 7 | contract versions; no structured report |
| an orchestration harness with typed events and an append-only record | v0.2 §11.4 | rule 11 | typed run records (`crates/events`, vocabulary 0.14) |
| five test levels, composition checked rather than assumed | v0.2 §12 | section 8 | machine, system and application judges; no composition or product judge |
| other implementations measured, not adopted | v0.2 §12.2 | step 5 | DXMT studied |
| correctness admits, speed selects | v0.2 §13 | rule 8 | no declared speed objective |
| artifact identity and reproducibility | v0.2 §14 | rules 10 and 11 | records with empty input hashes |
| the frontier as active learning | paper §4.1 | section 1, as a frame without a statistical guarantee | probes and conformance testing |
| explore, then prune: forks and tree search | paper §2-3, §4.2 | step 5 | none |
| effort follows use: bandits, tiered compilation | paper §4.2, §4.6 | section 10 | ahead-of-time translation; no promotion of hot code |
| memory outside the run: verifying traces, early cutoff | paper §4.3 | rule 10, step 9 | content identities for families and classes; no snapshots |
| finding a divergence by bisection and delta debugging | paper §4.4 | step 4, on a predicate that stays true | none |
| epoch-parallel checking | paper §4.5 | section 10, with its prerequisites | none |
| snapshot restore by private mapping | paper §4.6 | rule 10 | none |
| ranked pruning; past the evidence, progress only | paper §5.3 | rule 9 | no rule past the evidence |
| the growth measure | paper §5.4 | section 9, one figure of seven | none |
| three sources of input; a second subject | paper §5.5, §7 | rules 5 and 12 | generated inputs at the machine level only; one subject |
| the 15-minute scenario: play on Windows, learn on the Mac | paper §1.3, §6 | the long play sessions of section 12 | none |
| knowable first; the edge finds what is left | recentering 2026-10-16 | rule 1, section 5 | the declared-import census; surfaces not entered with status |
| progress and capability apart from correctness | Tretmans 1996; review §2 | section 1 | progress judged only as reaching the batch stop |
| unresolved kept apart from contradicted | review §3 | section 8 | conforms or diverges only |
| the judge built as one of three objects | review §12 | section 2 | none |
| every unit of work names its dimension and closes on it | the roadmap's figure per step; review §10 | rule 13 | a figure named for each roadmap step, never enforced |

## 12. Applying the method to Hail to the Rainbow

The pieces are listed in the order their dependencies set. The recorder and the judge grow with the play edge, one
stretch at a time, so neither becomes a program of work of its own. Snapshots speed the loop and do not hold it up.
Each piece names the dimension it moves (rule 13), and the last column gives the item of section 4 of the response to
the review that it covers.

| Piece | Dimension | Closes when | Response §4 item |
|---|---|---|---|
| I. Complete records: real input hashes, contract versions and profiles in every run's record, records kept | verification | every run's record carries its inputs' hashes and survives the gates; a planted empty hash is refused | (none) |
| A. The recorder, to section 6's boundaries for the batch stretch and the play path up to the first Direct3D call, with its witnesses | evidence | a test program's known events are all recorded; the instruction-level witness agrees over one stretch; a planted bypass is reported as missed; the two kinds' difference is measured on the laptop | 1 |
| C. Section 5's surfaces entered with status, alongside A | implementation | each surface counted by status, against what is served | (none) |
| B. Sessions: batch again in full; play with recorded input through the menu and the first level; then longer, toward 15 minutes, each widening A's boundaries as it reaches new ones | evidence | each session's set stored with its declared size, normalisation and coverage count | 1 |
| D. The application judge rebuilt to keep both runs' state: lifetimes for assigned values and handles, one allowed execution for the whole run, the six relations, the four verdicts; the batch stretch judged again on B's recordings | verification | the batch stretch's verdicts counted over all its calls; a run planted with values from two recordings is contradicted; a closed handle's reused value is caught | 1, 5 |
| E. Generated and held-out rows for each family, the play path's families first, with the evidence kind recorded for each answer | verification | every family on the play path has rows from all three sources, the held-out rows outside every feedback loop | 3 |
| G. The play edge: from call 1538 to the first Direct3D call, then the window, the Direct3D 11 boundary through DXMT and the first `Present` | execution, capability | each stretch judged against B's play recordings; the first frame within its tolerance of the saved frames | 2, 6 |
| K. The composition judge: generated sequences across the play path's families, such as a write that becomes GPU input or a thread's exit that ends a wait, probed on the laptop | verification | each composition the play path uses has rows and a verdict | (none) |
| F. Snapshots for any stretch whose whole state they hold, with their dependencies and invalidation, covering more as services learn to save their state | speed | a run from a snapshot reaches the same stop with the same calls as a run from the start; a change outside its dependencies keeps it, one inside drops it | 8 |
| H. Speed in play: a performance recording's session at 1, 2 and 4 vCPUs on the Mac, against the laptop, before any more lock work | speed | frames a second and each vCPU's idle and busy time recorded for the same session on both machines | 7 |
| L. The product judge: the game acquired, installed, launched, closed and relaunched from one command | capability | each operation of the product contract has a verdict | (none) |
| J. A second Unity 2019.4 game, run unchanged through the same loop | reuse | its stops counted and sorted; the pieces it needed that the first game did not | 4 |

Complete records come first, because no new evidence may go into an incomplete one. A and C start together. B starts
once A covers the batch stretch, and D once B holds a full batch set. E and F run beside D. G needs B's play recordings
and D, and does not wait for F. K follows G's first stretches, H follows the first stretch of play w2m runs, and L
follows the first frame. J also waits for the first frame, so the second game meets a method that has been round every
step once.

What exists stays. The machine-level judge already draws on generated inputs and will take the laptop's CPU as its
reference in place of GitHub's runner VMs. The family judge and the call comparison are what D and E build on. The
runtime, the translation cache and the gates do not change. The several-vCPU lock work stops until H has measured the
figure that work is meant to move.

## Sources

- Angluin, D. (1988). Queries and concept learning. *Machine Learning* 2(4):319-342.
- McKeeman, W. M. (1998). Differential testing for software. *Digital Technical Journal* 10(1).
- Martignoni, L., Paleari, R., Fresi Roglia, G., Bruschi, D. (2009). Testing CPU emulators. *ISSTA 2009*.
  [academia.edu](https://www.academia.edu/181677895/Testing_CPU_emulators)
- Tretmans, J. (1996). Test generation with inputs, outputs and repetitive quiescence. *Software: Concepts & Tools*
  17(3):103-120. [University of Twente](https://research.utwente.nl/en/publications/test-generation-with-inputs-outputs-and-repetitive-quiescence/)
- [Time Travel Debugging overview, Microsoft Learn](https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-overview)
- [x64 exception handling, Microsoft Learn](https://learn.microsoft.com/cpp/build/exception-handling-x64)
- [How to: Use dynamic resources (Direct3D 11), Microsoft Learn](https://learn.microsoft.com/windows/win32/direct3d11/how-to--use-dynamic-resources)
- The paper's references for each algorithm (Kocsis 2006, Auer 2002, Mokhov 2018, Zeller 2002, Veeraraghavan 2011,
  Bala 2000, Agache 2020, Tero 2007, 2010, Reid 2012, Bonifaci 2012), listed in its section 10.
