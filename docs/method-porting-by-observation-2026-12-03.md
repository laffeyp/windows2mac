# The method: porting a Windows program to the Mac by observation

Date: 2026-12-03. Status: live. This is the method w2m works by. It is drawn from the founding direction
(`windows_to_macos_research_direction_v0_2.md`, cited as v0.2), the research paper
(`docs/research-paper-growing-a-runtime-from-observation-2026-10-18.md`, cited as the paper), the rule of entering what
is knowable first (`docs/recentering-2026-10-16-knowable-first.md`), and the findings of
`docs/method-and-theory-interrogated-2026-12-03.md` and `docs/response-to-review-method-and-theory-2026-12-03.md`.
Section 1 states the method without naming Windows, the Mac or any program. Sections 2 to 10 state it for Windows
programs on the Mac. Section 11 lists every original idea and where it lives. Section 12 applies the method to Hail to
the Rainbow.

## 1. The method in general form

**The problem.** A reference system $M$ exists and can be run. A subject $G$ runs on it. The task is to build a new
system $M'$ on which $G$ runs and produces only traces $M$ allows: $T(G, M') \subseteq T(M)$, over the part of $M$'s
interface that $G$ reaches, $R(G)$ (paper §4.1). $M$ is too large to copy and too poorly specified to rebuild from its
documents alone, and nondeterministic, so it defines a set of allowed traces, not one trace.

**The way of finding truth.** An answer is accepted into $M'$ only when evidence backs it, and the evidence is of three
kinds, kept apart (v0.2 §11.1): a documented requirement, a behaviour observed on the reference by a named probe, or a
hypothesis, marked as such until a probe confirms it. The reference answers two kinds of question. A membership query,
a probe, asks what $M$ does on one chosen input. An equivalence query, whether $M'$ is right, has no oracle for a
system of this size, so conformance testing against recorded traces of $G$ on $M$ stands in for it. With that stand-in
the guarantee is approximate correctness on the distribution the tests were drawn from (Angluin 1988; paper §4.1), and
the guarantee widens only when the distributions widen. In kind this is differential testing (McKeeman 1998), with the
reference as the second implementation. Martignoni et al. (2009) found defects in each of QEMU, Valgrind, Pin and BOCHS
that years of running real software had not shown, which is why the subject's own inputs are never the only ones.

**How $M'$ grows.** It starts from what is knowable without running anything: the documents, the subject's own files,
the specifications (knowable-first rule). Then $G$ runs on $M'$ until $M'$ cannot answer. That point is the edge. The
subject decides where $M'$ must learn next, and the reference decides what is true there (paper §4.1). Three mechanisms
govern the growth (paper §2-3, which takes each from a measured behaviour of the slime mould *Physarum polycephalum* and
replaces it with an algorithm with known properties):

1. **Explore, then prune.** At an edge several candidate answers are tried at once, each from a saved state, and the
   reference prunes the ones it contradicts (tree search with upper-confidence allocation; paper §4.2).
2. **Effort follows use.** Work on speed and coverage goes where the subject spends its time (proportional allocation
   and bandit rules, tiered compilation; paper §4.2, §4.6).
3. **Memory outside the run.** Every checked result is stored with the identities of what it depended on, reused while
   those are unchanged and redone only when they change (verifying traces and early cutoff; paper §4.3).

Two further mechanisms make the growth cheap: a divergence is localised by halving between saved states (paper §4.4),
and checking runs in parallel over epochs of one fast run (paper §4.5).

**What the method claims.** Where the reference has been recorded and queried, $M'$ does nothing $G$ could tell apart
from $M$, under the relation each kind of observation allows. Where it has not, $M'$ may run, and its answers there are
hypotheses. The size of $M'$ is measured as the share of what $G$ executed on $M$ that it executes on $M'$ with every
check passing (the growth measure, paper §5.4).

**Where it failed, and why the rules below exist.** w2m's subject reached the end of its recordings at Sprint 068 and
reached no further point in the 320 sprints after. The edge had become the end of the evidence, and the judge's reports
did not state how little evidence there was.

## 2. The two loops

The method runs as two linked loops over one artifact, the contract: the versioned, machine-readable statement of what
the subject may observe (v0.2 §2, §11.2).

- **The contract loop** builds the contract from evidence: documents, the reference's answers to probes, and recordings
  of the subject. A contract carries its rule, its applicability (which reference profiles), its evidence and its open
  questions (v0.2 §11.1).
- **The implementation loop** builds $M'$ against the contract and checks it.

A failed check produces a structured discrepancy: the smallest program that shows it, its initial state, the trace up to
the first relevant divergence, the contract ids, both profiles and the kind of mismatch (v0.2 §11.3). It then takes one
of two paths, never both:

- **Implementation repair.** The contract is right; $M'$ is changed until it meets the unchanged contract.
- **Contract revision.** New evidence shows the contract wrong or incomplete; a new version is accepted with its
  grounds, and every implementation and piece of evidence that depended on the old version is checked again.

An implementation is never allowed to change the expected answer to pass (v0.2 §11.3).

v0.2 §2 also asks that the contract be compiled: a specification compiler deriving tests, input generators, trace
checkers and normalisation from the contract (§11.2). That half is not built; w2m's contracts today are versioned row
files read by judges (`contracts/`, 75 ids). Until it is built, the generators of rule 5 are written by hand against
the contract.

## 3. Terms

| Term | Meaning |
|---|---|
| reference machine | the Windows machine whose runs are the truth; bare hardware, its profile recorded with every run (v0.2 §11.1) |
| subject | the unmodified Windows program being ported: its executable, its DLLs, its data |
| contract | a versioned statement of a behaviour the subject can observe, with its evidence and applicability (section 2) |
| evidence | one of three kinds: documented requirement, observed behaviour, hypothesis (v0.2 §11.1) |
| session | one way of running the subject: its command line and the input played into it, from a stored input script |
| recording | one run of one session on the reference machine, holding everything section 6 lists |
| recording set | several recordings of one session; a value conforms when some recording shows it, and a value some show and some do not is one Windows varies |
| observation | one value the subject can see: a return value, bytes a call wrote, a message, an instruction's result, a pixel |
| relation | the rule under which an observation on the Mac is held equal to Windows' (section 7) |
| judge | the code that compares w2m's observations with the reference's under the relations and states its coverage |
| level | what a judge checks: machine, system, composition, application, product (v0.2 §12; section 8) |
| row | one probe result on the reference machine: a function called with one input, everything it returned and wrote |
| stop | the edge: a missing instruction, an unserved function, an argument shape no row covers, a divergence, or the end of a recording |
| candidate | a proposed answer at a stop, with its source: the contract, the documented failure, another implementation, a model's draft (paper §5.1) |
| discrepancy | a failed check in the structured form of section 2 |
| coverage statement | a judge's account of what it saw and did not see, as counts (section 9) |
| plant | a fault put into w2m or into a judge's input on purpose, to show the judge fails on it |
| snapshot | the whole state of a w2m run at one point, with the identities of every rule and service its prefix used (paper §5.1) |

## 4. The rules

Each rule names its source: an original idea, or a finding of the interrogation.

1. **Knowable first.** Everything a document, a header, a specification or the subject's own files state is entered
   before a run looks for it: the declared imports, the instruction forms in the images, the documented argument
   spaces. The edge finds only the residue (knowable-first rule).
2. **No claim without evidence, and evidence by kind.** A piece built from documentation alone is a documented
   requirement; one checked on the reference is observed; one built from neither is a hypothesis. A judge reports
   conformance only over observed evidence (v0.2 §11.1). Finding: the edge stopped where the recordings stopped (M1).
3. **Every judge states its coverage.** A result reads "conforms over X of Y", with X and Y counted (section 9); a
   judge that cannot count Y is not yet a judge. Finding: "conforms" meant the first 32 calls of each function in one
   scene, and no report said so (M2).
4. **Every kind of observation has its relation.** The six relations of v0.2 §3 are each enacted or the kind is listed
   as unjudged; an unjudged kind is never reported as conforming. Finding: two of six enacted (T1).
5. **Three sources of input at every level.** Rows from the recordings, rows from inputs generated over the space the
   documentation defines, and held-out rows the implementer did not see (paper §5.5). A piece checked on recorded inputs
   alone is reported as such. Finding: only the instruction judge generates its inputs (M2, T4).
6. **Every blind spot is planted against.** Each item a coverage statement lists as unseen gets a plant once the judge
   claims to see it, and each relation gets a plant that breaks it. Finding: no plant ever tested the trace's limits
   (M3).
7. **Repair and revision are separate.** A discrepancy goes down one of section 2's two paths; an expected answer is
   never edited to pass (v0.2 §11.3).
8. **Correctness admits, speed selects.** Among implementations the contract admits, the one that minimises the
   declared cost on the measured path is chosen (v0.2 §13); each piece of work runs at the earliest stage at which its
   inputs are fixed (v0.2 §6). A speed figure is measured before the work meant to move it and again after, on the load
   it is for. Finding: step 6 ran 120 sprints without measuring several vCPUs' speed (M4).
9. **Past the evidence, only progress is judged.** w2m may run past the end of a recording; every answer there is a
   hypothesis, the run is judged only on not stopping, and the stretch becomes judged when a recording covers it
   (paper §5.3, rule 4).
10. **Runs start from snapshots, and results are kept by their dependencies.** A fix is tested from the latest snapshot
    whose dependencies the fix does not touch; a result is reused while its dependencies' identities are unchanged
    (paper §4.3, §5.2). Finding: every fix reruns the game from its start.
11. **Records are whole.** Every run's record holds its real inputs' hashes, its contract versions and its profiles,
    and is kept (v0.2 §14). Finding: game records stamp the hash of empty bytes and the gates delete them (M5).
12. **The method is proven reusable only by a second subject.** A runtime grown on one game, run unchanged on a second
    of the same engine, should need only that game's delta (paper §5.5, §7). Until then the method is a method for one
    program (T4).

## 5. The knowable surface

Before the edge, the method enters what the subject and the documentation already state (rule 1).

- **The service surface.** Every image's imports and delay imports by DLL and name, the names it looks up at run time
  (its `GetProcAddress` strings and the recordings' dynamic lookups), each with its prototype from the Windows SDK or
  mingw-w64 headers, grouped into families built and judged together.
- **The instruction surface.** Every image's functions from its exception directory, exports and entry points, decoded
  by recursive descent: the instruction classes and forms the subject holds, against the translator's rules.
- **The contracts already written.** For each function, its documented behaviour, error codes and argument space, the
  source of rule 5's generated inputs.
- **The formats.** Every image's machine, subsystem and format, so no image type is first met at run time.

What stays for the edge is what no file states: undocumented behaviour, the subject's own order of calls, the
arguments it actually passes, timing and scheduling.

## 6. The reference: what a recording holds

A recording is the evidence the observed contracts and the program-level judge rest on, so it is specified completely.

- **Every call.** Every call through every import of every image the subject loads, the images loaded after start
  included, streamed to disk; no first-N limit. The recorder's own effect is measured: the same session with the
  recorder and without it, on frames a second and the main thread's progress, the difference reported with the
  recording.
- **What each call saw and did.** Its integer and floating-point arguments, its return value, its last error, and the
  memory it wrote, read through the function's signature (`specs/signatures.json`).
- **The interface calls.** Calls through COM interfaces (Direct3D 11, DXGI, audio, input), hooked on each interface's
  methods when the subject obtains it.
- **The window and its input.** Every window message the subject receives and sends, and the input events played in.
- **The clocks.** Every clock the subject reads, by kind, so a controlled replay can inject the same readings into w2m
  (v0.2 §3.1).
- **The machine's side.** Per-thread instruction counts, each `Present` with its time, frames saved at fixed points,
  system calls a frame.
- **Code reached.** The executed basic blocks, from Time Travel Debugging or a block-coverage tool, for the growth
  measure (paper §5.4).
- **The manifest.** Session, input script hash, reference profile, recorder version, file hashes, and the recording's
  own coverage statement: calls counted against calls recorded, which must be equal.

A session is a stored input script the reference machine's input player plays, so it repeats. Each session is recorded
until a new recording adds no value Windows varies; the count is reported with the set.

## 7. The relations

From v0.2 §3, with the kinds each applies to.

| Relation | Applies to | What the judge does |
|---|---|---|
| exact bits | integers, flags, bytes a call wrote, error codes, an instruction's results | equal, byte for byte |
| state relation | pointers, handles, ids the system assigns, objects represented differently on the host | held through one-to-one maps between the two runs' values |
| allowed outcome set | documented nondeterministic results; values Windows varies across recordings | conforms when the contract or some recording allows it |
| partial order | calls across threads, messages, waits, callbacks | each thread's order kept; across threads, only the orders the subject's synchronisation forces (v0.2 §9) |
| numerical envelope | floating-point results with documented latitude; frames | within the bound the contract states (v0.2 §10.2) |
| progress obligation | waits, timeouts, wakeups, the run past the evidence | the run makes progress under its clock and scheduling assumptions |

A recorded schedule is a witness, not the only allowed result (v0.2 §3). Trace normalisation may not erase a timeout,
reorder a callback or drop a clock comparison to make two traces agree (v0.2 §3.1).

## 8. The levels and their judges

v0.2 §12's five levels, each with its judge.

| Level | Subject | Inputs | Reference |
|---|---|---|---|
| machine | instructions, flags, memory accesses, atomics, faults, memory order | generated over every encoding and boundary state; litmus tests for order (v0.2 §9); held-out seeds | the reference machine's CPU, bare hardware |
| system | handles, objects, loading, threads, files, registry, timing, one function family at a time | rows from the recordings; generated over the documented argument space; held-out | probes on the reference machine |
| composition | effects across components: a memory write that becomes a GPU input, a fault that becomes an exception, a thread's exit that ends another's wait | generated sequences of operations across families (v0.2 §11.2) | probes on the reference machine |
| application | the subject's whole call stream, messages, interface calls, frames, speed | the recording sets of its sessions | the recording sets |
| product | acquiring, installing, launching, closing, relaunching the subject from one command (v0.2 §1, §12.1) | the product's own operations | the documented product contract |

Each judge writes its verdict and its coverage statement into the run's record and has its plants (rule 6).

## 9. The measure of progress

Every judged run reports these counts, per session:

- calls judged, of calls the recordings hold;
- distinct functions served and judged, of those the recordings call, and of those the subject declares;
- basic blocks w2m executed with every check passing, of those the reference executed: the growth measure,
  $|B_{M'} \cap B_W| / |B_W|$ per image and stretch (paper §5.4);
- sessions passed, and seconds of each reached;
- frames judged, of frames saved;
- each piece's evidence kind: how many answers are observed, documented, hypotheses.

A count that does not rise over a stretch of work shows the work is not reaching new parts of the subject.

## 10. The loop

The paper's loop (§5.2) with the rules applied.

1. **Enter the knowable.** Section 5's surfaces, before any run of a new subject or session.
2. **Record.** A session not yet recorded, or longer than the last, recorded to section 6. Exit: the set, with a coverage
   statement whose calls counted equal calls recorded.
3. **Run** the session on w2m from the latest valid snapshot, writing a snapshot every Δ instructions with its
   dependencies and streaming calls to the application judge, until a stop.
4. **Classify the stop.** A missing instruction goes to the machine level; an unserved function or uncovered argument
   shape to its family; a divergence is localised by halving between snapshots (paper §4.4) and goes to the family whose
   call diverged; the end of a recording goes to step 2.
5. **List candidates** from the contract, the documented failure, other implementations and model drafts; fork one
   branch per candidate from the snapshot, up to the free cores; prune by the ranked rules of paper §5.3; keep the
   survivors' answers as hypotheses.
6. **Probe** on the reference machine to separate the survivors, with rows from all three sources (rule 5).
7. **Repair or revise** (rule 7), then judge at the stop's own level and at the application level over everything
   recorded, with coverage stated.
8. **Plant** against the new judge's claims and blind spots.
9. **Invalidate** exactly the snapshots and results whose dependencies changed; keep the rest by early cutoff, replaying
   the affected calls alone (paper §4.3). Go to step 3.

Speed runs in the same loop: the figure measured, the hottest code and busiest services promoted (paper §4.6), the
figure measured again on the same session (rule 8). Checking runs in parallel over epochs of the fastest run
(paper §4.5). The next stop to work on, among several open, is chosen by expected growth (paper §4.2).

## 11. The original ideas, and where each lives

| Idea | Source | In this method | Built in w2m today |
|---|---|---|---|
| a binary-porting compiler specialised to one program and one Mac | v0.2 §2 | section 2 | ahead-of-time translation of UnityPlayer.dll only |
| correctness as a relation over observable execution, six relations | v0.2 §3 | section 7, rule 4 | exact values, a weak state relation, outcome sets |
| clocks as inputs; controlled replay | v0.2 §3.1 | section 6 | no |
| work at the earliest valid stage; partial evaluation | v0.2 §2, §6 | rule 8 | the translation cache |
| concurrency as legal execution; litmus tests | v0.2 §9 | section 7, section 8 | litmus tests for several vCPUs |
| page geometry as a memory-semantics problem | v0.2 §8 | machine and system levels | each guest page's state and protection kept in the host's own table (`crates/virtual_memory`) |
| contracts built from evidence, three kinds of evidence | v0.2 §11.1 | section 2, rule 2 | contracts with status and applicability; evidence kinds not recorded per answer |
| the contract compiled into tests, generators, checkers | v0.2 §11.2 | section 2 | no |
| structured discrepancies; repair apart from revision | v0.2 §11.3 | section 2, rule 7 | contract versions; no structured discrepancy |
| an orchestration harness with typed events and an append-only record | v0.2 §11.4 | the records of rule 11 | typed run records (`crates/events`, vocabulary 0.14) |
| five test levels; composition checked, not assumed | v0.2 §12 | section 8 | machine, system, application; no composition or product judge |
| other implementations measured, not adopted | v0.2 §12.2 | candidates in step 5 | DXMT studied |
| correctness admits, speed selects | v0.2 §13 | rule 8 | no declared cost objective |
| artifact identity and reproducibility | v0.2 §14 | rule 11 | records with empty input hashes |
| the frontier as active learning; PAC limit | paper §4.1 | section 1 | probes and conformance testing |
| explore, then prune: fork and tree search | paper §2-3, §4.2 | step 5 | no |
| effort follows use: bandits, tiered compilation | paper §4.2, §4.6 | step 9, speed | ahead-of-time translation; no promotion of hot code |
| memory outside the run: verifying traces, early cutoff | paper §4.3 | rule 10, step 9 | content identities for families and classes; no snapshots |
| localising a divergence by bisection and delta debugging | paper §4.4 | step 4 | no |
| epoch-parallel checking | paper §4.5 | section 10 | no |
| snapshot restore by private mapping | paper §4.6 | rule 10 | no |
| ranked pruning; past the evidence, progress only | paper §5.3 | rule 9 | no rule past the evidence |
| the growth measure | paper §5.4 | section 9 | no |
| three input distributions; a second subject | paper §5.5, §7 | rules 5, 12 | generated inputs at the machine level only; one subject |
| the 15-minute scenario: play on Windows, learn on the Mac | paper §1.3, §6 | the long play sessions of section 12 | no |
| knowable first; the edge finds the residue | recentering 2026-10-16 | rule 1, section 5 | the declared-import census; the services not all entered |

## 12. Applying the method to Hail to the Rainbow

The pieces in the order their dependencies set. The last column is the item of section 4 of the response to the review
that each covers.

| Piece | Rules | Closes when | Response §4 item |
|---|---|---|---|
| A. The recorder made complete: no 32-call limit, buffers written, floats, interface calls, late images, messages, clocks | 3, 6 | a test program's every call, buffer and interface call is in its recording, each shown by a plant; the recorder's effect on the game measured on the laptop | 1 |
| B. Sessions recorded: batch re-recorded complete; play with recorded input through the menu and the first level; then longer, toward 15 minutes | 2, 3 | each session's recording set stored with its coverage statement and its count of recordings | 1 |
| C. The knowable surface entered: every declared import of the game's images grouped into families with prototypes; every instruction form in its images against the translator's rules | 1 | the counts of section 9 for the declared surface, against what is served | (not in §4) |
| D. The application judge rebuilt on section 7's relations and section 9's counts, and the batch stretch judged again against the complete recordings | 3, 4, 6 | the batch stretch's verdict over all its calls with its coverage statement; each relation planted | 1, 5 |
| E. The families given generated and held-out rows, the play path's families first; evidence kind recorded per answer | 2, 5 | every family on the play path has rows from all three sources | 3 |
| F. Snapshots, with their dependencies and invalidation | 10 | a run started from a snapshot reaches the same stop, with the same calls, as a run from the start; a change outside a snapshot's dependencies keeps it | 8 |
| G. The play edge: from call 1538 to the first Direct3D call, then the window, the Direct3D 11 boundary through DXMT and the first `Present` | 2, 9 | each stretch judged against B's play recordings; the first frame within its envelope against the saved frames | 2, 6 |
| H. Speed under play: frames a second and per-vCPU idle and busy time on a play session at 1, 2 and 4 vCPUs, before more lock work | 8 | the figures recorded on the Mac and on the laptop for the same session | 7 |
| I. Whole records | 11 | every run's record carries its inputs' hashes and survives the gates | (not in §4) |
| J. A second game of Unity 2019.4, run unchanged through the same loop | 12 | its stops counted and classified; the pieces it needed that the first did not | 4 |

A comes first, because every later piece is judged on what A records. B follows A, and D follows B. C, E and F can run
beside D. G needs B, D and F. H needs a play session on w2m, so it follows G's first stretch. J follows G's first frame,
so the second game meets a method that has been through every step once. Fork-and-prune, bisection and epoch checking
(section 10, steps 4 and 5) need F and are added once snapshots exist.

The existing pieces stay: the machine-level judge already meets rule 5 and moves to the laptop's CPU as its reference
(today GitHub runners' virtual machines); the family judge and the call comparison are the base D and E extend; the
runtime, the translation cache and the gates are unchanged. The several-vCPU lock work stops until H has measured the
figure it is meant to move.

## Sources

- Angluin, D. (1988). Queries and concept learning. *Machine Learning* 2(4):319-342.
- McKeeman, W. M. (1998). Differential testing for software. *Digital Technical Journal* 10(1).
- Martignoni, L., Paleari, R., Fresi Roglia, G., Bruschi, D. (2009). Testing CPU emulators. *ISSTA 2009*.
  [academia.edu](https://www.academia.edu/181677895/Testing_CPU_emulators)
- [TTD.exe command-line utility, Microsoft Learn](https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-ttd-exe-command-line-util)
- The paper's own references for each algorithm (Kocsis 2006, Auer 2002, Mokhov 2018, Zeller 2002, Veeraraghavan 2011,
  Bala 2000, Agache 2020, Tero 2007, 2010, Reid 2012, Bonifaci 2012), in the paper's section 10.
