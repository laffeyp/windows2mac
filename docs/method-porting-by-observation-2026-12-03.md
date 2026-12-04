# The method: porting a Windows program to the Mac by observation

Date: 2026-12-03. Status: live. This is the method w2m works by. It is drawn from the founding direction
(`windows_to_macos_research_direction_v0_2.md`, cited as v0.2), the research paper
(`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md`, cited as the paper), the rule of entering what
is knowable first (`docs/recentering-2026-10-16-knowable-first.md`), the findings of
`docs/method-and-theory-interrogated-2026-12-03.md` and `docs/response-to-review-method-and-theory-2026-12-03.md`, and
the review `docs/review-2026-12-03-method-porting-by-observation.md`, verified and applied here.
Section 1 states the method without naming Windows, the Mac or any program. Sections 2 to 10 state it for Windows
programs on the Mac. Section 11 lists every original idea and where it lives. Section 12 applies the method to Hail to
the Rainbow.

## 1. The method in general form

**The problem.** A reference system $M$ exists and can be run. A subject $G$ runs on it. The task is to build a new
system $M'$ on which $G$ behaves as it may on $M$. $M$ is too large to copy, too poorly specified to rebuild from its
documents alone, and nondeterministic, so it allows a set of executions, not one.

Stated exactly: for every environment $e$ in a declared space $E$ (the initial state, the inputs, the clocks), the
subject's observable behaviour on $M'$ must be among the behaviours $M$ allows under the same environment, compared
under the relations each kind of observation takes:

$$\forall e \in E:\quad \pi\big(T(G, M', e)\big) \subseteq_{\mathcal R} \pi\big(T(G, M, e)\big)$$

$\pi$ keeps only what $G$ can observe, and $\mathcal R$ is the set of relations of section 7. Only the part of $M$'s
interface that $G$ reaches matters (paper §4.1).

Inclusion alone is not enough: a runtime that runs ten instructions correctly and stops satisfies it. The method holds
three properties apart (after Tretmans's treatment of quiescence in input-output conformance, 1996):

- **Correctness.** Every behaviour $M'$ produces is one $M$ allows.
- **Progress.** Where $M$ goes on producing behaviour, $M'$ goes on too: no stop, no hang, no missed deadline.
- **Capability.** The subject completes the operations and sessions the port claims.

**The way of finding truth.** An answer is accepted into $M'$ only with evidence, of three kinds kept apart (v0.2
§11.1): a documented requirement, a behaviour observed on the reference by a named probe, or a hypothesis, marked as
such until a probe confirms it. The reference answers questions in two ways. A probe runs one chosen input on $M$ and
returns one of its allowed outcomes; on a nondeterministic system that shows an outcome is possible, never that another
is impossible, so it is weaker than a membership query in Angluin's sense (Angluin 1988). No oracle says whether $M'$ is
right as a whole, so conformance testing against recordings of $G$ on $M$ stands in for one. Active learning is the
framework for this, not a guarantee: a statistical bound needs independent samples, and the calls of one run are not
independent. For $n$ independent tests that all pass, the chance of missing a failure rate of $\epsilon$ or more is at
most $(1-\epsilon)^n$; 299 such tests exclude a 1% failure rate at about 95% confidence. The method states a bound only
where its samples are independent, as the generated inputs of rule 5 can be.

In kind this is differential testing (McKeeman 1998), with the reference as the second implementation. Martignoni et
al. (2009) found defects in each of QEMU, Valgrind, Pin and BOCHS that years of running real software had not shown,
which is why the subject's own inputs are never the only ones.

**How $M'$ grows.** It starts from what is knowable without running anything: the documents, the subject's own files,
the specifications (knowable-first rule). Then $G$ runs on $M'$ until $M'$ cannot answer. That point is the edge. The
subject decides where $M'$ must learn next, and the reference decides what is true there (paper §4.1). That sentence is
the method; everything below serves it.

Three mechanisms can speed the growth (paper §2-3, which takes each from a measured behaviour of the slime mould
*Physarum polycephalum* and replaces it with an algorithm with known properties):

1. **Explore, then prune.** At an edge several candidate answers are tried at once from a saved state, and the
   reference prunes the ones it contradicts (tree search with upper-confidence allocation; paper §4.2).
2. **Effort follows use.** Work on speed and coverage goes where the subject spends its time (bandit allocation, tiered
   compilation; paper §4.2, §4.6).
3. **Memory outside the run.** Every checked result is stored with the identities of what it depended on, reused while
   those are unchanged and redone only when they change (verifying traces and early cutoff; paper §4.3).

Two more serve the same end: a divergence is localised by halving between saved states (paper §4.4), and checking runs
in parallel over epochs of one fast run (paper §4.5). All five are hypotheses about speed, each to be measured on its
own. The method works without any of them.

**What the method claims.** Where the reference has been recorded and queried, $M'$ does nothing $G$ could tell apart
from $M$, under the relation each kind of observation allows. Where it has not, $M'$ may run, and its answers there are
hypotheses.

**Where it failed, and why the rules below exist.** w2m's subject reached the end of its recordings at Sprint 068 and
reached no further point in the 320 sprints after. That was a failure of control, not of translation: the work went on
succeeding against an unchanged body of evidence, and nothing required it to move the subject further. The edge had
become the end of the evidence, and the judge's reports did not state how little evidence there was.

## 2. Three objects, grown together

Three things are incomplete and under construction at once, and each grows only with the others:

- **The contract,** the versioned, machine-readable statement of what the subject may observe, with its evidence, its
  applicability (which reference profiles) and its open questions (v0.2 §2, §11.1-11.2).
- **The runtime** $M'$, built against the contract.
- **The judge,** the means of telling a correct runtime from a wrong one: the recordings, the probes, the relations,
  the coverage statements and the plants.

The failure of section 1 was these three falling apart: the runtime changed, the evidence did not grow, and the judge
did not say what it could not see. So the judge is built and checked as the runtime is: each claim it makes is shown by
a plant, and each stretch the runtime enters is one the judge can see.

A failed check produces a structured discrepancy: the smallest program that shows it, its initial state, the trace up
to the first relevant divergence, the contract ids, both profiles and the kind of mismatch (v0.2 §11.3). It then takes
one of two paths, never both:

- **Implementation repair.** The contract is right; the runtime is changed until it meets the unchanged contract.
- **Contract revision.** New evidence shows the contract wrong or incomplete; a new version is accepted with its
  grounds, and every implementation and piece of evidence that depended on the old version is checked again.

An implementation is never allowed to change the expected answer to pass (v0.2 §11.3).

v0.2 also asks for a specification compiler deriving tests, generators, checkers and normalisation from the contract
(§2, §11.2). That half is not built; w2m's contracts are versioned row files read by judges (`contracts/`, 75 ids). The
judge of section 8 is a first form of it: it interprets the contract over two runs' state.

## 3. Terms

| Term | Meaning |
|---|---|
| reference machine | the Windows machine whose runs are the truth; bare hardware, its profile recorded with every run (v0.2 §11.1) |
| subject | the unmodified Windows program being ported: its executable, its DLLs, its data |
| environment | a run's initial state, its inputs and its clock readings (§1, $e$) |
| contract | a versioned statement of a behaviour the subject can observe, with its evidence and applicability (section 2) |
| evidence | one of three kinds: documented requirement, observed behaviour, hypothesis (v0.2 §11.1) |
| session | one way of running the subject: its command line and the input played into it, from a stored input script |
| recording | one run of one session on the reference machine, of one of the two kinds of section 6 |
| recording set | several recordings of one session, their number declared |
| observation | one value the subject can see: a return value, bytes a call wrote, a message, an instruction's result, a pixel |
| relation | the rule under which an observation on the Mac is held equal to Windows' (section 7) |
| judge | the code that compares the two runs under the contract and the relations, with their state, and states its coverage |
| verdict | conforming, contradicted, unresolved or unjudged (section 8) |
| level | what a judge checks: machine, system, composition, application, product (v0.2 §12) |
| row | one probe result on the reference machine: a function called with one input, everything it returned and wrote |
| stop | the edge: a missing instruction, an unserved function, an argument shape no row covers, a contradiction, or the end of a recording |
| candidate | a proposed answer at a stop, with its source: the contract, the documented failure, another implementation, a model's draft (paper §5.1) |
| discrepancy | a failed check in the structured form of section 2 |
| coverage statement | a judge's account of what it saw and did not see, as counts established independently (section 6) |
| plant | a fault put into w2m or into a judge's input on purpose, to show the judge fails on it |
| snapshot | the state of a w2m run at one point, with everything its later behaviour depends on (rule 10) |

## 4. The rules

Each rule names its source.

1. **Knowable first, implemented by need.** Everything a document, a header, a specification or the subject's own files
   state is entered before a run looks for it, each with its status (section 5). Entering a surface is not
   implementing it: the subject decides which parts are built (knowable-first rule; review §5).
2. **No claim without evidence, and evidence by kind.** A piece built from documentation alone is a documented
   requirement; one checked on the reference is observed; one built from neither is a hypothesis. A judge reports
   conformance only over observed and documented evidence (v0.2 §11.1).
3. **Every judge states its coverage.** A result reads "conforms over X of Y", with Y counted by a witness independent
   of the counter of X (section 6). Finding: "conforms" meant the first 32 calls of each function in one scene, and no
   report said so (M2).
4. **Every kind of observation has its relation, and relations hold over the whole run.** The six relations of v0.2 §3
   are each enacted or the kind is listed as unjudged. A run is accepted only if one allowed execution of the reference
   explains all of it, not each value taken from a different recording (section 7; review §3). Finding: two of six
   enacted (T1); values are accepted one at a time from any run (`crates/call_compare/src/lib.rs` 951-1010).
5. **Three sources of input at every level.** Rows from the recordings, rows from inputs generated over the space the
   documentation defines, and held-out rows kept apart from the implementer and from every feedback loop the
   implementation sees (paper §5.5; review §11). A piece checked on recorded inputs alone is reported as such.
6. **Every blind spot is planted against.** Each item a coverage statement lists as unseen gets a plant once the judge
   claims to see it; each relation gets a plant that breaks it; the recorder gets a plant that bypasses it (section 6).
7. **Repair and revision are separate** (v0.2 §11.3; section 2).
8. **Correctness admits, measured time selects.** Among implementations the contract admits, the one that is fastest on
   the measured path is chosen (v0.2 §13); each piece of work runs at the earliest stage at which its inputs are fixed
   (v0.2 §6). A speed figure is measured before the work meant to move it and again after, on the load it is for.
   Finding: step 6 ran 120 sprints without measuring several vCPUs' speed (M4).
9. **Past the evidence, only progress is judged.** w2m may run past the end of a recording; every answer there is a
   hypothesis, the run is judged only on progress, and the stretch becomes judged when a recording covers it (paper
   §5.3, rule 4).
10. **Snapshots and stored results carry everything they depend on.** A snapshot holds guest memory, registers, every
    thread, pending operations, the virtual clocks, synchronisation objects and host-side resource state; a run started
    from it must reach what a run from the start reaches. A stored result's dependencies include the contract versions,
    the runtime and judge versions, the configuration, the initial state, the input data and the scheduling
    assumptions. Under-invalidation is a defect of the judge; over-invalidation only wastes time (paper §4.3; review
    §8). A snapshot applies only to the stretch whose state it captures in full, and its reach grows as services gain
    a saved form.
11. **Records are whole, and come first.** Every run's record holds its real inputs' hashes, its contract versions and
    its profiles, and is kept (v0.2 §14). No new evidence is gathered into an incomplete record. Finding: game records
    stamp the hash of empty bytes and the gates delete them (M5).
12. **Reuse is shown by transfer.** A runtime grown on one game, run unchanged on a second of the same engine, should
    need only that game's delta (paper §5.5, §7). A second subject shows transfer to that subject; each further subject
    widens the claim.
13. **Every unit of work names the measured dimension it advances, and closes on it.** The dimension is one of section
    9's seven, with its figure before the work. The unit closes when that figure has moved, or as not done with the
    figure stated. When a dimension does not move within a declared number of units, the work stops for a review of
    the direction before more units are spent on it. Passing an unchanged set of checks again is regression, not
    progress (review §10).

## 5. The knowable surface

Before the edge, the method enters what the subject and the documentation already state (rule 1). Each surface has a
status, since static discovery is incomplete: an x64 leaf function needs no function-table entry, so recursive descent
from the table can miss it, and `GetProcAddress` takes ordinals as well as names, so strings in the image do not give
the whole run-time surface (Microsoft, x64 exception handling; `GetProcAddress`).

| Surface | How it enters | Status |
|---|---|---|
| imports and delay imports, by DLL and name or ordinal | each image's import tables | enumerated |
| names looked up at run time | `GetProcAddress` strings in each image's data | discovered, incomplete |
| run-time lookups actually made | the recordings' dynamic lookups | observed |
| prototypes and documented behaviour | Windows SDK and mingw-w64 headers, Microsoft's documentation | documented |
| instructions statically reachable | functions from the exception directory, exports and entry points, decoded by recursive descent | discovered, incomplete |
| instructions executed | the recordings' block coverage | observed |
| indirect targets not resolved, generated code | none statically | unknown, listed |
| image formats | every image's machine, subsystem and format | enumerated |

What stays for the edge is what no file states: undocumented behaviour, the subject's own order of calls, the
arguments it actually passes, timing and scheduling.

## 6. The reference: what a recording holds

Two kinds of recording are kept apart, because full instrumentation changes timing and scheduling.

- **A semantic recording** holds everything below. It is the evidence for the contract and the application judge.
  Its timing is not evidence.
- **A performance recording** carries light instruments only: per-thread instruction counts from performance counters,
  each `Present` with its time, system calls a frame. It is the evidence for speed. The difference between the two
  kinds on the same session (frames a second, the main thread's progress) is measured and reported.

A semantic recording is specified boundary by boundary, since a call's arguments and return do not show what happens
between calls.

- **Every call.** Every call through every import of every image the subject loads, the images loaded after start
  included, streamed to disk, with no first-N limit: integer and floating-point arguments, return value, last error,
  and the memory the call wrote, read through its signature (`specs/signatures.json`).
- **Writes between calls.** Memory the subject writes that the other side reads later: a Direct3D 11 dynamic buffer is
  written through the pointer `Map` returns before `Unmap` (Microsoft, "How to: Use dynamic resources"), so the bytes
  are recorded at `Unmap`; mapped files and shared sections likewise at their synchronisation points.
- **The interface calls.** Calls through COM interfaces (Direct3D 11, DXGI, audio, input), hooked on each interface's
  methods when the subject obtains it.
- **Callbacks, exceptions, asynchronous completions.** Window procedures, thread entry points, APCs, completion
  routines and the exceptions the subject receives, each with the state the subject sees.
- **Direct system calls and indirect calls** that bypass the import tables, found by the instruction-level witness
  below.
- **The window and its input.** Every window message received and sent, and the input events played in.
- **The clocks.** Every clock the subject reads, by kind, so a controlled replay can inject the same readings into w2m
  (v0.2 §3.1).
- **Code reached.** The executed basic blocks, for the growth dimension of section 9: from Time Travel Debugging, which
  records user mode only, replays read-only, runs about 10 to 20 times slower in typical use and writes several
  gigabytes in minutes (Microsoft, TTD overview), or from a lighter block-coverage tool.
- **The manifest.** Session, input script hash, reference profile, recorder version, file hashes, the recording's kind
  and its coverage statement.

**The recorder's own coverage is witnessed independently.** Two counters in one hook agree while a class of calls goes
around the hook. So the recorder is checked by: test programs with a known count of each kind of event, run through it;
the instruction-level record of a stretch, against which every system call and import call the recording should hold
is counted; and plants that call around the hook, which the recorder must report as missed.

**A recording set has a declared size.** Clocks and system-assigned ids vary on every run, and rare schedules may not
appear in many runs, so "record until no new value appears" never ends or ends falsely. Each set declares how many
recordings it holds, which values are normalised before comparison (clocks by their contract, ids by their lifetime
relation), and which behaviours it aims to cover; what it does not cover is listed.

## 7. The relations

From v0.2 §3, each with the kinds it applies to and the semantics the judge needs.

| Relation | Applies to | What the judge does |
|---|---|---|
| exact bits | integers, defined flags, bytes a call wrote, error codes, an instruction's defined results | equal, byte for byte; undefined flags, padding and unspecified bytes excluded by the contract |
| state relation | handles, pointers, ids the system assigns, objects represented differently on the host | a correspondence between the two runs' objects that follows each object's lifetime: created, passed, waited on, closed, its value reused for a new object; aliasing, offsets and ownership kept |
| allowed outcome set | documented nondeterministic results; values Windows varies | an outcome is allowed given the state and events before it, not by itself |
| partial order | calls across threads, messages, waits, callbacks, memory accesses | each thread's order kept; across threads, the orders synchronisation, causality and the memory model force (v0.2 §9) |
| numerical envelope | floating-point results with documented latitude; frames | within the tolerance the contract states, exceptional values (NaN, infinities, denormals) and accumulated error included (v0.2 §10.2) |
| progress obligation | waits, timeouts, wakeups, the run past the evidence | the named event happens under the stated conditions within the stated time or work bound |

The relations act together, so the judge is not a comparator of values but a stateful interpreter of the contract: it
keeps an abstract state of both runs (each object, its lifetime, each thread's position, each clock) and accepts a run
only if one allowed execution of the reference explains all of it. Accepting each value because some recording showed
it lets w2m combine outcomes that no single execution of Windows could produce. A recorded schedule is a witness, not
the only allowed result (v0.2 §3), and trace normalisation may not erase a timeout, reorder a callback or drop a clock
comparison to make two traces agree (v0.2 §3.1).

## 8. The levels, the judges and their verdicts

Every judge gives one of four verdicts for each thing it checks:

| Verdict | Meaning |
|---|---|
| conforming | supported by applicable evidence under the declared relation |
| contradicted | violates a documented requirement or a controlled observation |
| unresolved | neither supported nor contradicted: no evidence shows the outcome allowed, and none shows it forbidden |
| unjudged | no check of this kind was made |

An outcome Windows was never seen to produce is unresolved, not contradicted, unless a contract or a controlled probe
forbids it. Unresolved outcomes go to the probe queue.

v0.2 §12's five levels, each with its judge:

| Level | Subject | Inputs | Reference |
|---|---|---|---|
| machine | instructions, flags, memory accesses, atomics, faults, memory order | generated over every encoding and boundary state; litmus tests for order (v0.2 §9); held-out seeds | the reference machine's CPU, bare hardware |
| system | handles, objects, loading, threads, files, registry, timing, one function family at a time | rows from the recordings; generated over the documented argument space; held-out | probes on the reference machine |
| composition | effects across components: a memory write that becomes a GPU input, a fault that becomes an exception, a thread's exit that ends another's wait | generated sequences of operations across families (v0.2 §11.2) | probes on the reference machine |
| application | the subject's whole run: calls, writes between calls, messages, interface calls, frames | the recording sets of its sessions | the recording sets, through the contract |
| product | acquiring, installing, launching, closing, relaunching the subject from one command (v0.2 §1, §12.1) | the product's own operations | the documented product contract |

Each judge writes its verdicts and its coverage statement into the run's record, and has its plants (rule 6).

## 9. The measure of progress

Progress has seven dimensions, kept separate, since a runtime can execute most of a subject's start-up code and none of
its play. Every judged run reports each, per session.

| Dimension | Figure |
|---|---|
| evidence | sessions recorded, their length, and the behaviours characterised, with their verdict counts |
| implementation | instructions and services served, of those the knowable surface lists |
| verification | behaviour judged, by verdict: conforming, contradicted, unresolved, unjudged |
| execution | the furthest point of each session w2m reaches with no contradicted verdict; the growth measure $\lvert B_{M'} \cap B_M\rvert / \lvert B_M\rvert$ per image and stretch (paper §5.4) |
| capability | the subject's operations and sessions completed: the menu, a level, a save, a session's length |
| reuse | the share of a second subject's needs met unchanged |
| speed | frames a second, instructions a second per thread, host crossings a second, and the time a judge and a fix take |

A unit of work may move any one of these (rule 13). Work that moves none of them is not progress.

## 10. The loop

The paper's loop (§5.2) with the rules applied.

1. **Enter the knowable.** Section 5's surfaces, with status, before any run of a new subject or session.
2. **Record.** A session not yet recorded, or longer than the last, in both kinds (section 6), its record whole
   (rule 11). Exit: the set, its declared size, and a coverage statement checked by its witnesses.
3. **Run** the session on w2m, from the latest snapshot whose state covers this stretch (rule 10) or else from the
   start, streaming the run to the application judge, until a stop.
4. **Classify the stop.** A missing instruction goes to the machine level; an unserved function or uncovered argument
   shape to its family; a contradiction is localised, then sent to the family whose call it found; an unresolved
   verdict to the probe queue; the end of a recording to step 2. Localising uses the predicate "a contradiction has
   occurred in the prefix up to here", which is monotone, so halving between snapshots finds its first point (paper
   §4.4); a predicate on the two runs' current states is not monotone and is not halved.
5. **List candidates** from the contract, the documented failure, other implementations and model drafts. With
   snapshots, fork one branch per candidate up to the free cores and prune by the ranked rules of paper §5.3; without
   them, try the candidates in turn. Survivors' answers are hypotheses.
6. **Probe** on the reference machine to separate the survivors, with rows from all three sources (rule 5).
7. **Repair or revise** (rule 7), then judge at the stop's level and at the application level over everything
   recorded, with coverage stated.
8. **Plant** against the new judge's claims and blind spots.
9. **Invalidate** every snapshot and stored result whose dependencies changed; keep the rest by early cutoff, replaying
   the affected calls alone (paper §4.3). Go to step 3.

Speed runs in the same loop: the figure measured on a performance recording's session, the hottest code and busiest
services promoted (paper §4.6), the figure measured again (rule 8). Checking in parallel over epochs (paper §4.5) needs,
beyond snapshots, each epoch's inputs reproducible and its boundary state and external effects known; it is added only
when those are shown. The next stop to work on among several open is chosen by the dimension the unit of work names
(rule 13).

## 11. The original ideas, and where each lives

| Idea | Source | In this method | Built in w2m today |
|---|---|---|---|
| a binary-porting compiler specialised to one program and one Mac | v0.2 §2 | section 2 | ahead-of-time translation of UnityPlayer.dll only |
| correctness as a relation over observable execution, six relations | v0.2 §3 | §1, section 7, rule 4 | exact values, a whole-run map for some assigned ids, outcome sets value by value |
| clocks as inputs; controlled replay | v0.2 §3.1 | section 6 | no; clock readings accepted whatever their value |
| work at the earliest valid stage; partial evaluation | v0.2 §2, §6 | rule 8 | the translation cache |
| concurrency as legal execution; litmus tests | v0.2 §9 | section 7, section 8 | litmus tests for several vCPUs (`crates/w2m_vm/tests/litmus.rs`) |
| page geometry as a memory-semantics problem | v0.2 §8 | machine and system levels | each guest page's state and protection kept in the host's own table (`crates/virtual_memory`) |
| contracts built from evidence, three kinds of evidence | v0.2 §11.1 | section 2, rule 2 | contracts with status and applicability; evidence kinds not recorded per answer |
| the contract compiled into tests, generators, checkers | v0.2 §11.2 | section 2, section 7 | no |
| structured discrepancies; repair apart from revision | v0.2 §11.3 | section 2, rule 7 | contract versions; no structured discrepancy |
| an orchestration harness with typed events and an append-only record | v0.2 §11.4 | rule 11 | typed run records (`crates/events`, vocabulary 0.14) |
| five test levels; composition checked, not assumed | v0.2 §12 | section 8 | machine, system, application; no composition or product judge |
| other implementations measured, not adopted | v0.2 §12.2 | candidates in step 5 | DXMT studied |
| correctness admits, speed selects | v0.2 §13 | rule 8 | no declared speed objective |
| artifact identity and reproducibility | v0.2 §14 | rules 10, 11 | records with empty input hashes |
| the frontier as active learning | paper §4.1 | §1, as a framework without a statistical guarantee | probes and conformance testing |
| explore, then prune: fork and tree search | paper §2-3, §4.2 | step 5 | no |
| effort follows use: bandits, tiered compilation | paper §4.2, §4.6 | section 10, speed | ahead-of-time translation; no promotion of hot code |
| memory outside the run: verifying traces, early cutoff | paper §4.3 | rule 10, step 9 | content identities for families and classes; no snapshots |
| localising a divergence by bisection and delta debugging | paper §4.4 | step 4, with a monotone predicate | no |
| epoch-parallel checking | paper §4.5 | section 10, with its prerequisites | no |
| snapshot restore by private mapping | paper §4.6 | rule 10 | no |
| ranked pruning; past the evidence, progress only | paper §5.3 | rule 9 | no rule past the evidence |
| the growth measure | paper §5.4 | section 9, one of seven dimensions | no |
| three input distributions; a second subject | paper §5.5, §7 | rules 5, 12 | generated inputs at the machine level only; one subject |
| the 15-minute scenario: play on Windows, learn on the Mac | paper §1.3, §6 | the long play sessions of section 12 | no |
| knowable first; the edge finds the residue | recentering 2026-10-16 | rule 1, section 5 | the declared-import census; not every surface entered with status |
| progress and capability apart from correctness | Tretmans 1996; review §2 | §1 | progress judged only as reaching the batch stop |
| verdicts that keep unresolved apart from contradicted | review §3 | section 8 | conforms or diverges only |
| the judge as a construction object; three objects grown together | review §12 | section 2 | no |
| every unit of work names its dimension and closes on it | the roadmap's figure per step; review §10 | rule 13 | named per roadmap step, not enforced |

## 12. Applying the method to Hail to the Rainbow

The pieces in the order their dependencies set. The recorder and the judge grow with the play edge, stretch by
stretch, and do not become separate programs of work. Snapshots speed the loop and do not gate it. Each piece names the
dimension of section 9 it advances (rule 13). The last column is the item of section 4 of the response to the review
that each covers.

| Piece | Dimension | Closes when | Response §4 item |
|---|---|---|---|
| I. Whole records: real input hashes, contract versions and profiles in every run's record, records kept | verification | every run's record carries its inputs' hashes and survives the gates; a plant with an empty hash is refused | (not in §4) |
| A. The recorder, to the boundaries of section 6 for the batch stretch and the play path to the first Direct3D call: every call, writes between calls, interface calls, callbacks and exceptions, late images, messages, clocks; its witnesses | evidence | a test program's known events all in its recording; the instruction-level witness agrees over one stretch; a bypass plant reported as missed; the semantic and performance kinds' difference measured on the laptop | 1 |
| C. The knowable surface entered with status (section 5), beside A | implementation | each surface's counts by status, against what is served | (not in §4) |
| B. Sessions recorded: batch again in full; play with recorded input through the menu and the first level; then longer, toward 15 minutes, each extending A's boundaries as it reaches new ones | evidence | each session's set stored with its declared size, its normalisation and its coverage statement | 1 |
| D. The application judge rebuilt as a stateful interpreter: lifetimes for assigned values and handles, one allowed execution for the whole run, the six relations, the four verdicts; the batch stretch judged again on B's recordings | verification | the batch stretch's verdict counts over all its calls; a plant combining two runs' values contradicted; a plant reusing a closed handle's value caught | 1, 5 |
| E. The families given generated and held-out rows, the play path's families first; evidence kind recorded per answer | verification | every family on the play path has rows from all three sources, the held-out rows outside every feedback loop | 3 |
| G. The play edge: from call 1538 to the first Direct3D call, then the window, the Direct3D 11 boundary through DXMT and the first `Present` | execution, capability | each stretch judged against B's play recordings; the first frame within its envelope against the saved frames | 2, 6 |
| K. The composition judge: generated sequences across families on the play path (a write that becomes a GPU input, a thread's exit that ends a wait), probed on the laptop | verification | each composition the play path uses has rows and a verdict | (not in §4) |
| F. Snapshots for the stretch whose state they capture in full, with their dependencies and invalidation; their reach grown as services gain a saved form | speed | a run from a snapshot reaches the same stop with the same calls as a run from the start; a change outside its dependencies keeps it, one inside drops it | 8 |
| H. Speed under play: a performance recording's session at 1, 2 and 4 vCPUs on the Mac against the laptop, before more lock work | speed | frames a second and per-vCPU idle and busy time recorded for the same session on both | 7 |
| L. The product judge: the game acquired, installed, launched, closed and relaunched from one command | capability | the product contract's operations each with a verdict | (not in §4) |
| J. A second game of Unity 2019.4, run unchanged through the same loop | reuse | its stops counted and classified; the pieces it needed that the first did not | 4 |

I comes first, since no evidence is gathered into an incomplete record. A and C start together. B starts as soon as A
covers the batch stretch, and D as soon as B holds a complete batch set. E and F run beside D. G needs B's play
recordings and D; it does not wait for F. K follows the first stretches of G, H the first play stretch w2m runs, and L
the first frame. J follows the first frame, so the second game meets a method that has been through every step once.

The existing pieces stay: the machine-level judge already meets rule 5 and moves to the laptop's CPU as its reference
(today GitHub runners' virtual machines); the family judge and the call comparison are the base D and E extend; the
runtime, the translation cache and the gates are unchanged. The several-vCPU lock work stops until H has measured the
figure it is meant to move.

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
- The paper's own references for each algorithm (Kocsis 2006, Auer 2002, Mokhov 2018, Zeller 2002, Veeraraghavan 2011,
  Bala 2000, Agache 2020, Tero 2007, 2010, Reid 2012, Bonifaci 2012), in the paper's section 10.
