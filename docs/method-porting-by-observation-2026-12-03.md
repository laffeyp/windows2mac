# How w2m ports a Windows program to the Mac

Date: 2026-12-03, revised 2026-12-04. Status: live.

w2m runs unmodified Windows x86-64 programs on Apple-silicon Macs. It does not reproduce Windows as a whole. It builds
the parts of Windows that one particular program uses, and it checks each part against a real Windows machine running
the same program. This document describes how w2m discovers what a program needs, how it builds those parts, and how
it checks them.

Section 1 states the method in general terms, without reference to Windows or the Mac. Sections 2 to 10 describe how
w2m applies it. Section 11 records where each part of the method comes from and why its rules take the form they do.
Section 12 is the plan for w2m's first program, the Unity game Hail to the Rainbow.

## 1. Correctness, evidence and growth

### 1.1 The problem

There is a reference system, which can be run but not copied, and a program that runs on it. The task is to build a
new system on which the program behaves as it may behave on the reference. Here the reference is Windows on an x86-64
machine, the program is called the subject, and the new system is w2m's runtime on the Mac.

Three facts make the task hard. Windows is too large to reimplement in full. Its documentation does not describe all of
the behaviour programs depend on. And Windows is nondeterministic: given the same program and the same input, it can
schedule threads differently, assign different handle values and report different times, so it allows many executions
rather than one.

### 1.2 What counts as correct

Write $M$ for the reference, $M'$ for the runtime, $G$ for the subject, and $e$ for an environment: the subject's
initial state, the input supplied to it, and the time supplied from outside (the wall-clock time at start, the time
zone). The environments the port supports form a declared set $E$. Write $\pi$ for the projection that keeps only what
the subject can observe, and $\mathcal R$ for the comparison relations of section 7, which state when an observation on
the Mac counts as equal to one on Windows.

The runtime is correct if every finite prefix of the subject's execution on it matches some prefix of an execution the
reference allows in the same environment:

$$\forall e \in E,\ \forall t \in \mathrm{Pref}\big(T(G, M', e)\big),\ \exists u \in \mathrm{Pref}\big(T(G, M, e)\big):\quad \pi(t)\ \mathcal R\ \pi(u)$$

One reference prefix $u$ must account for the whole of $t$. It is not enough for each observation in $t$ to match an
observation in some reference execution, because observations drawn from different executions can combine into a
sequence no single execution could produce.

Correctness so defined is satisfied by a runtime that executes ten instructions correctly and then stops. The method
therefore states two further properties. Progress: whenever every execution the reference allows, under the scheduling
and environment assumptions the contract states, produces a further observation, the runtime produces it too, within
the bound the contract gives. Capability: the subject completes the operations and sessions the port claims to
support, such as reaching the main menu, finishing a level or saving a game. Tretmans's work on input-output
conformance and quiescence (1996) treats the first two formally; the division into three properties is this method's
own.

### 1.3 Evidence

Every requirement the runtime meets has one of three statuses. A documented requirement cites the documentation it
comes from. An observed requirement cites the probe or recording that showed the behaviour on the reference machine. A
hypothesis cites neither; the runtime may act on it, but it awaits a probe.

The reference can be questioned in two ways. A probe is a small program that calls one function with chosen arguments
on the reference machine and records everything the call returns and writes. On a nondeterministic system a probe shows
that one outcome is possible. It cannot show that another outcome is impossible. A probe is therefore weaker than the
membership query of Angluin's theory of learning (1988), which returns the definite answer of a deterministic system.

No procedure can show that the runtime is correct as a whole. In its place the method compares the runtime with
recordings of the subject running on the reference. Angluin's theory frames this comparison, but it does not by itself
give a statistical guarantee. A bound of that kind holds only under three conditions: the implementation is fixed while
it is tested, the test inputs are drawn independently from a defined distribution, and the check detects the failure
when it occurs. When those conditions hold and $n$ tests all pass, the probability that a failure rate of $\epsilon$ or
more went unseen is at most $(1-\epsilon)^n$; 299 passing tests rule out a 1% failure rate at about 95% confidence. The
calls of one run of the subject are not independent of each other, so the bound does not apply to them. It can apply
to generated inputs (rule 5). If the implementation is changed in response to a failure found in such a sample, the
changed implementation needs a fresh sample.

### 1.4 Differential testing

The method is a form of differential testing (McKeeman 1998): two implementations receive the same input, and any
difference in their behaviour is investigated. Here one implementation is Windows. Martignoni and his colleagues
(2009) used generated instruction tests to compare four widely used x86 emulators, QEMU, Valgrind, Pin and BOCHS, with
physical processors, and found defects in all four, although each had run real software for years. A program's own
inputs exercise only part of what it could do. The method therefore tests every implementation on generated inputs as
well as on the subject's own.

### 1.5 How the runtime grows

The developer first records everything that can be learned without running the subject: its imports, its
instructions and its file formats, read from its executable files, together with the documented behaviour of each
function it imports. Then the subject runs on the runtime until the runtime meets something it cannot do: an
instruction it cannot translate, a function it does not implement, an argument it has no tested behaviour for, an
observation that contradicts the reference, or the end of the reference recordings. That point is called a stop. The
developer builds what the stop requires, checks it against the reference, and runs the subject again.

The subject decides where the runtime must learn next, and the reference decides what is true there (paper §4.1).

Three positions in each session measure how far this has gone. The evidence frontier is the furthest point to which
the reference has been recorded. The verified frontier is the furthest point to which the runtime's execution has
passed every required check. The execution frontier is the furthest point the runtime reaches at all. The verified
frontier can never pass the evidence frontier, and the execution frontier can pass both. The gaps between the three
show where work is needed.

### 1.6 Mechanisms that may speed the work

The research paper (§2-3) took three measured behaviours of the slime mould *Physarum polycephalum* and, for each,
named an algorithm with known properties that does the same job. These algorithms may make the method faster. The
method works without any of them, and each is to be adopted only when it is measured to help.

The first behaviour is exploration followed by pruning. The mould spreads over many paths and then withdraws from most
of them. In the method, when a stop has several candidate implementations, the runtime tries all of them at once, each
from the same saved state, and the reference eliminates those it contradicts. Tree search with upper-confidence
allocation decides how to divide the work among them (paper §4.2).

The second behaviour is that tubes carrying more flow grow thicker. In the method, optimisation effort goes to the code
the subject executes most and the functions it calls most often. Bandit allocation and tiered compilation are the
algorithms (paper §4.2, §4.6).

The third behaviour is that the mould marks the ground it has covered and avoids it. In the method, every checked
result is stored with the identities of everything it depended on. The result is reused while those identities are
unchanged and recomputed when one of them changes. Build systems call this a verifying trace with early cutoff (paper
§4.3).

Two further mechanisms come from computer science rather than biology. Bisection between saved states finds the first
point in an execution at which a contradiction can be detected (paper §4.4). Epoch-parallel checking divides one fast
execution into intervals and checks the intervals at the same time on separate cores (paper §4.5).

### 1.7 What the method establishes

Where the reference has been recorded and probed, the method establishes conformance over the observations it has
judged, under the applicable contracts and comparison relations. Its claim extends only as far as that evidence and
those checks. Beyond them, the runtime may still execute the subject, but the method makes no claim about that
execution until evidence and checks reach it.

## 2. Contract, runtime and judge

The method builds three things at once, and each depends on the other two.

The contract is the versioned, machine-readable statement of what the subject may observe. Each contract states a rule,
the reference machine profiles it applies to, the evidence for it and the questions it leaves open (v0.2 §2, §11.1). The
runtime is the implementation built to meet the contracts. The judge is the means of telling a correct runtime from an
incorrect one. It consists of the recordings, the probes, the comparison relations, the counts of what each check
covered, and the planted faults that show each check can fail.

If the runtime changes while the evidence and the judge stay the same, the runtime is no longer being tested where it
is changing. The judge is therefore developed in the same way as the runtime. Each claim the judge makes is backed by a
planted fault that it detects, and each interval of the subject's execution that the runtime reaches must be one the
judge can check.

When a check fails, the judge writes a failure report. The report contains the smallest program that reproduces the
failure, its initial state, the trace up to the first divergence that matters, the contract identifiers involved, the
profiles of both machines and the kind of mismatch (v0.2 §11.3). The developer then takes one of two courses. If the
contract is right, the developer repairs the runtime until it meets the unchanged contract. If new evidence shows the
contract to be wrong or incomplete, the developer writes a new version of the contract with the evidence for the
change, and every implementation and every result that depended on the old version is checked again. An implementation
may never change an expected result in order to pass (v0.2 §11.3).

The founding direction (v0.2 §2, §11.2) calls for a specification compiler that turns each contract into tests, input
generators, trace checkers and normalisation rules. It has not been built. w2m's contracts, 75 identifiers under
`contracts/`, are versioned files of expected results that the judges read. The judge described in section 7 is the
first part of such a compiler: it executes the contract's state transitions over two runs.

## 3. Terms

Each term below has one meaning throughout the document.

| Term | Meaning |
|---|---|
| reference machine | the Windows machine whose executions are the standard: bare hardware, with its hardware and software profile recorded with every run (v0.2 §11.1) |
| subject | the unmodified Windows program being ported, with its executable files and data |
| runtime | w2m's implementation on the Mac: the instruction translator, the implemented Windows functions and the graphics layer |
| environment | the subject's initial state, the input supplied to it, and the time supplied from outside |
| contract | a versioned statement of behaviour the subject can observe, with its evidence and the profiles it applies to |
| requirement status | documented, observed or hypothesis (section 1.3) |
| implementation | the code in the runtime that meets a contract |
| candidate implementation | a proposed implementation at a stop, taken from the contract, the documented failure behaviour, another implementation such as Wine, or a model's draft |
| session | one way of running the subject: its command line and the input played into it from a stored input script |
| semantic recording | a fully instrumented run of a session on the reference machine, the evidence for behaviour (section 6) |
| performance recording | a lightly instrumented run of a session, the evidence for speed (section 6) |
| recording set | a declared number of recordings of one session |
| observation | a value the subject can see: a return value, bytes a function wrote, a message, an instruction's result, a pixel |
| comparison relation | the rule under which an observation on the Mac counts as equal to one on Windows (section 7) |
| judge | the code that compares an execution of the runtime with the reference under the contracts and the comparison relations |
| verdict | conforming, contradicted, unresolved or unjudged (section 8) |
| test level | machine, system, composition, application or product (section 8) |
| probe | a small program that calls one function with chosen arguments on the reference machine |
| probe result | one probe call's arguments and everything the call returned and wrote |
| function family | a group of related Windows functions implemented and checked together |
| stop | the point where the runtime cannot continue: an untranslated instruction, an unimplemented function, an argument with no tested behaviour, a contradicted observation, or the end of the reference recordings |
| interval | a contiguous part of one session's execution, given by its first and last call |
| inventory | the record of what can be learned about the subject without running it (section 5) |
| frontier | the evidence, verified or execution frontier of a session (section 1.5) |
| coverage count | the number of observations a check examined, against the number there were to examine, the second counted by a witness |
| witness | a count established independently of the counter being checked (section 6) |
| planted fault | a fault put into the runtime, the recorder or a judge's input on purpose, to show that the check detects it |
| snapshot | the complete state of a runtime execution at one point, with the identities of everything that state depends on |
| unit of work | one sprint's task, with its record (rule 13) |

## 4. Rules

The rules below govern the developer's work, the judge's decisions and the records the runtime keeps. Section 11
explains the experience behind each.

1. Before the subject first runs, the developer records in the inventory everything the subject's files and the
   documentation state (section 5). Recording an item in the inventory does not mean implementing it. The developer
   implements an item when the subject's execution needs it.
2. Every requirement cites its evidence and carries its status. The judge reports conformance only against documented
   and observed requirements.
3. Every check reports its coverage as "conforms over X of Y". The developer establishes Y with a witness that does
   not share a counter with X.
4. The judge applies each of the six comparison relations of section 7 to the kinds of observation it governs, or it
   reports those kinds as unjudged. The judge accepts an execution only if a single execution the reference allows
   accounts for all of it.
5. At the machine, system and composition levels, each implementation is tested on three sets of inputs: inputs taken
   from the recordings, inputs generated over the argument range the documentation defines, and held-out inputs that
   the developer does not see while implementing. At the application level the three sets are recorded sessions,
   sessions generated from varied input scripts, and held-out sessions; at the product level they are recorded machine
   states, generated machine states (a clean install, an update, an interrupted install) and held-out states. When a
   held-out input reveals a failure, it becomes a regression test, and the developer draws fresh held-out inputs to
   replace it. A result obtained on recorded inputs alone is reported as such.
6. For each item a coverage count lists as unexamined, the developer plants a fault once the judge claims to examine
   it. For each comparison relation, the developer plants a fault that breaks it. For the recorder, the developer
   plants a call that bypasses its hooks.
7. A failure report leads either to a repair of the runtime or to a revision of the contract, never to both (section
   2).
8. Among the implementations a contract allows, the developer chooses the one with the lowest measured time and memory
   on the path the subject uses, counting the time the checks themselves take (v0.2 §13). The translator and the
   runtime perform each operation at the earliest stage at which all of its inputs are known and fixed: shipped code
   is translated at install time, and only code that appears during execution is translated during execution (v0.2
   §6). The developer measures a speed before the work meant to change it and again afterwards, on the load the work
   is for.
9. Beyond the evidence frontier, the runtime may continue to execute the subject. A function whose contract is
   documented and probed keeps its system-level verdict there. The composition and application verdicts for that
   interval are unresolved until a recording covers it (paper §5.3).
10. A snapshot contains guest memory, the registers, every thread, pending operations, the virtual clocks, the
    synchronisation objects and the host's resources, and an execution started from it must reach what an execution
    from the start reaches. A stored result records everything it depends on: the contract versions, the runtime and
    judge versions, the configuration, the initial state, the input data and the scheduling assumptions. Keeping a
    result that should have been dropped is a defect in the judge. Dropping one that could have been kept only loses
    time (paper §4.3). A snapshot may be used only for an interval whose entire state it contains. Its use extends as
    more of the runtime's services gain the ability to save their state.
11. Every run's record contains the hashes of its actual inputs, its contract versions and the profiles of the
    machines involved, and the record is kept (v0.2 §14). No new evidence is gathered into a run whose record is
    incomplete. The gates refuse a record that lacks these.
12. A runtime built for one subject and run unchanged on a second subject built with the same engine should need only
    the second subject's own additions (paper §5.5, §7). A second subject shows that the runtime transfers to that
    subject. Each further subject widens the claim.
13. Before a unit of work begins, its record states the objective, the present measured state, the state required at
    the close, the checks that decide whether that state has been reached, and the number of units allowed for it. At
    the close the record states the resulting state. The unit closes as done only if its checks pass; otherwise it
    closes as not done, with the resulting state stated. A measurement is evidence that the objective was reached, not
    a substitute for it: a baseline measurement, for example, is reached when the measurement is reproducible, whatever
    its value. If an objective is not reached within the allowed number of units, the work stops and its direction is
    reviewed. Passing the same checks again is regression testing, not progress.

## 5. Static inventory

Before the subject runs, the developer reads its executable files and the documentation of every function it imports,
and records what they state. The inventory distinguishes what is complete from what is partial, because reading files
cannot find everything. An x64 leaf function needs no entry in the function table (Microsoft, x64 exception handling),
so a decoder that starts from the table can miss it. `GetProcAddress` accepts an ordinal as well as a name, so the
strings in an image do not list every function the subject looks up while running.

| Item | Source | Status |
|---|---|---|
| imports and delay imports, by DLL and by name or ordinal | each image's import tables | complete |
| functions looked up at run time | the `GetProcAddress` strings in each image's data | partial |
| run-time lookups made | the recordings | observed |
| prototypes and documented behaviour | Windows SDK and mingw-w64 headers; Microsoft's documentation | documented |
| instructions reachable without running | functions listed in the exception directory, exports and entry points, decoded by recursive descent | partial |
| instructions executed | the recordings' block coverage | observed |
| indirect branch targets not resolved; code generated at run time | no static source | unknown, listed |
| image formats | each image's machine type, subsystem and format | complete |

Running the subject reveals what neither the files nor the documentation establish: undocumented behaviour, the order
in which the subject calls functions, the arguments it actually passes, its timing and its scheduling.

## 6. Windows recordings

The recorder runs on the reference machine and captures a session. It produces two kinds of recording, because full
instrumentation slows a program and changes the order in which its threads run. A semantic recording captures
everything listed below and is the evidence for behaviour. A performance recording carries only light instruments:
per-thread instruction counts from the processor's counters, the time of each `Present`, and the system calls in each
frame. It is the evidence for speed. For each session the developer measures how much the semantic recorder changes
frames per second and the main thread's progress, and reports the difference with the recording.

The semantic recording's own wall-clock timing is not evidence of speed. Its clock readings and timeouts are evidence
of behaviour: the judge checks them against the clock and progress contracts (section 7), not against the time a
performance recording took.

A function's arguments and return value do not show everything the function sees and does, so the recorder is
specified boundary by boundary. It records every call through every import of every image the subject loads, including
images loaded after start, and streams the calls to disk with no limit on their number. For each call it records the
integer and floating-point arguments, the return value and the last error.

It also records the memory behind pointer arguments, in both directions. A function may read a structure, a string, an
array or a chain of nested pointers, and it may write any of these. The function signatures in `specs/signatures.json`
do not describe all of this, so each function's recording contract states, for each pointer argument, the extent of
the memory, whether the function reads it, writes it or both, how long the pointer stays valid, and when the recorder
reads it.

Memory that the subject writes between calls is recorded where the other side reads it. A Direct3D 11 dynamic buffer
is filled through the pointer `Map` returns and handed back by `Unmap` (Microsoft, "How to: Use dynamic resources"), so
the recorder reads its contents at `Unmap`. The mapping mode decides which bytes are defined. After a map with
`D3D11_MAP_WRITE_DISCARD`, the buffer's previous contents are undefined, so only the bytes the subject wrote since the
map are recorded and compared. Mapped files and shared memory sections are read at their synchronisation points.

The recorder also captures calls through COM interfaces such as Direct3D 11, DXGI, audio and input, by hooking each
interface's methods when the subject obtains the interface. It captures the callbacks the subject receives (window
procedures, thread entry points, asynchronous procedure calls, completion routines) and the exceptions delivered to
it, with the state the subject sees at each. It captures direct system calls and indirect calls that bypass the import
tables, which the instruction-level witness described below finds. It captures every window message the subject sends
and receives, the input events played into it, and every clock reading by kind of clock, so that a replay can supply
the same readings to the runtime (v0.2 §3.1).

The recorder captures the basic blocks the subject executes, for the verified and execution measures of section 9.
Microsoft's Time Travel Debugging can provide them. It records user-mode code only, replays a recording without
allowing changes, slows a program by about 10 to 20 times in typical use, and writes several gigabytes within a few
minutes (Microsoft, TTD overview). A lighter block-coverage tool is the alternative.

Each recording ends with a manifest giving the session, the hash of its input script, the reference machine's profile,
the recorder's version, the hashes of the recorded files, the recording's kind and its coverage counts.

The recorder's coverage is checked by witnesses that do not share its counters, because two counters kept in the same
hook agree even when a class of calls goes around the hook. The developer runs test programs with a known number of
each kind of event through the recorder. The developer takes an instruction-level record of one interval, which gives
an independent count of the system calls and import calls the recording should contain for that interval. And the
developer plants calls that bypass the hooks, which the recorder must report as missed. A witness establishes coverage
only for the interval and recorder version it examined. The manifest states the scope of each witness and marks every
other coverage count as inferred from an earlier witness of the same recorder version.

A recording set has a declared size. Clock readings and system-assigned values differ on every run, and a rare thread
schedule may not appear in a hundred runs, so a rule such as "record until no new value appears" either never ends or
ends too soon. Each recording set states how many recordings it contains, which values are normalised before comparison
(clock readings by their contract, system-assigned values by their lifetimes), and which behaviours it is meant to
cover. It lists the behaviours it does not cover.

## 7. Comparison relations

The founding direction (v0.2 §3) names six comparison relations. The judge needs each one stated exactly.

| Relation | Applies to | What the judge requires |
|---|---|---|
| exact bits | integers, defined flags, bytes a function wrote, error codes, an instruction's defined results | byte-for-byte equality, excluding the undefined flags, padding and unspecified bytes the contract names |
| state relation | handles, pointers, system-assigned values, objects the host represents differently | a pairing of each object in one execution with one object in the other for the whole of that object's lifetime, from creation through use and waiting to closure, so that a value reused for a new object is paired anew; aliasing, offsets and ownership preserved |
| allowed outcome set | documented nondeterministic results; values Windows varies between runs | an outcome allowed by the contract given the state and events that precede it |
| partial order | calls on different threads, messages, waits, callbacks, memory accesses | each thread's own order, and across threads the orders that synchronisation, causality and the memory model require (v0.2 §9) |
| numerical envelope | floating-point results with documented latitude; rendered frames | agreement within the tolerance the contract states, including NaN, infinities, denormals and accumulated error (v0.2 §10.2) |
| progress obligation | waits, timeouts, wakeups, execution beyond the evidence frontier | the occurrence of the stated event under the stated conditions within the stated time or amount of work |

The relations apply together, because Windows objects connect calls to one another. One function returns a handle,
another uses it, a thread waits on it, a fourth function closes it, and Windows may then give the same value to a new
object. A judge that compares each value separately cannot follow such a sequence.

The judge therefore maintains, for the execution being checked, the set $S_i$ of reference states consistent with the
first $i$ observations. Each state records the objects that exist and their lifetimes, each thread's position, and the
clocks. For each new observation $o_{i+1}$, the judge applies every transition the contract allows from each state in
$S_i$ and keeps the resulting states that are compatible with $o_{i+1}$ under the comparison relations:

$$S_{i+1} = \mathrm{Compatible}\big(\mathrm{Transition}(S_i),\ o_{i+1}\big)$$

The judge can reach one of three conclusions about an interval, depending on the evidence it has.

| Evidence available | What the judge establishes |
|---|---|
| a recorded reference execution of the same interval | conformance to an observed execution |
| a contract that specifies every transition in the interval | conformance to an execution derived from the contract |
| recordings and contracts that leave some transitions undefined | an unresolved verdict for the observations those transitions would explain |

If $S_{i+1}$ is empty and every transition involved is fully specified, the observation is contradicted. If $S_{i+1}$ is
empty only because the contract leaves a transition undefined, the observation is unresolved. A runtime execution that
combines values seen in two different recordings is therefore accepted when the contract allows the combination,
contradicted when it breaks an established constraint, and unresolved otherwise.

The judge need not begin as a general symbolic execution engine. Each contract can implement its own state and
transitions, beginning with the contracts the subject uses most. A recorded thread schedule is one allowed execution
among many (v0.2 §3). Normalising a trace may not erase a timeout, reorder a callback or drop a clock comparison in
order to make two traces agree (v0.2 §3.1).

## 8. Verdicts and test levels

For each observation it checks, a judge gives one of four verdicts.

| Verdict | Meaning |
|---|---|
| conforming | the applicable evidence supports the observation under the comparison relation that governs it |
| contradicted | the observation breaks a documented requirement or a controlled observation |
| unresolved | no evidence shows the observation to be allowed, and none shows it to be forbidden |
| unjudged | no check of this kind was made |

An outcome that Windows was never seen to produce is unresolved, not contradicted, unless a contract or a controlled
probe forbids it. Unresolved observations go to the developer's queue of probes to run.

The method checks the runtime at five test levels, which the founding direction defines (v0.2 §12).

| Level | What the judge checks | Inputs (rule 5) | Reference |
|---|---|---|---|
| machine | instructions, flags, memory accesses, atomic operations, faults, memory ordering | generated over every encoding and boundary state; litmus tests for memory ordering (v0.2 §9); held-out generator seeds | the reference machine's processor |
| system | one function family at a time: handles, objects, loading, threads, files, the registry, timing | probe inputs taken from the recordings; generated over the documented argument range; held-out | probes on the reference machine |
| composition | effects that cross components: a memory write that becomes GPU input, a fault that becomes an exception, a thread's exit that ends another thread's wait | generated sequences of calls across function families (v0.2 §11.2); held-out sequences | probes on the reference machine |
| application | the subject's whole execution: calls, memory written between calls, messages, interface calls, frames | recorded sessions; sessions generated from varied input scripts; held-out sessions | the recording sets, read through the contracts |
| product | acquiring, installing, launching, closing and relaunching the subject with one command (v0.2 §1, §12.1) | recorded machine states; generated machine states; held-out states | the documented product contract |

Each judge writes its verdicts and coverage counts into the run's record, and each has its planted faults (rule 6).

## 9. Measures of progress

A runtime can execute nearly all of a subject's start-up code and none of its gameplay, so no single number measures
progress. For each session, every judged run reports the following measurements.

| Measurement | What it counts |
|---|---|
| evidence frontier | the furthest point of the session recorded on the reference machine, with the number of recordings and the behaviours they cover |
| verified frontier | the furthest point to which every required check on the runtime's execution is conforming; the share of the basic blocks the reference executed up to that point that the runtime also executes, $\lvert B_{M'} \cap B_M\rvert / \lvert B_M\rvert$, per image (paper §5.4) |
| execution frontier | the furthest point the runtime reaches, verified or not |
| implementation | the instructions and functions the runtime implements, against those the inventory lists |
| verification | the observations judged, counted by verdict |
| capability | the subject operations and sessions completed: the main menu, a level, a save, a session of its full length |
| reuse | the share of a second subject's needs that the runtime meets unchanged |
| speed | frames per second, instructions per second per thread, host crossings per second, memory used, and the time a check and a repair take |

Every unit of work names the measurement its objective concerns (rule 13). The record of each unit reports all three
frontiers, so the gaps between them are always visible.

## 10. The work loop

The developer repeats the following steps. They follow the loop of the research paper (§5.2), with the rules applied.

1. Before the first run of a new subject or session, the developer builds the inventory of section 5, marking each item
   complete, partial, observed, documented or unknown.
2. The recorder records a session not yet recorded, or a longer one, in both kinds (section 6), into a complete record
   (rule 11). The step ends when the recording set exists with its declared size and its coverage counts, checked by
   their witnesses.
3. The runtime runs the session, starting from the latest snapshot that contains the entire state of the interval
   ahead (rule 10) or else from the beginning, and streams its observations to the application-level judge until it
   reaches a stop.
4. The developer classifies the stop. An untranslated instruction goes to the machine level; an unimplemented function
   or an argument without tested behaviour goes to its function family; an unresolved observation goes to the probe
   queue; the end of the recordings returns the loop to step 2. For a contradicted observation, the developer bisects
   between snapshots on the question "has a contradiction been detected by this point?" Once the answer is yes it
   stays yes, so bisection finds the earliest detectable contradiction (paper §4.4). That point is where the fault
   becomes visible, which may be long after the fault itself, such as a wrong memory write made thousands of
   instructions earlier. The developer then diagnoses the cause separately. The question "do the two executions'
   states differ at this point?" can change from yes to no and back, so it is never bisected.
5. The developer lists candidate implementations from the contract, the documented failure behaviour, other
   implementations and a model's drafts. If snapshots are available, the runtime runs one branch per candidate, up to
   the number of free cores, and the judge eliminates the branches the reference contradicts, in the order of the
   research paper's ranked rules (§5.3). Without snapshots, the developer tries the candidates one after another. A
   surviving candidate's behaviour has the status of a hypothesis.
6. The developer probes the reference machine to distinguish the surviving candidates, using inputs from all three
   sets of rule 5.
7. The developer repairs the runtime or revises the contract (rule 7). The judge then checks the result at the stop's
   own test level and at the application level over every recorded session, and reports its coverage.
8. The developer plants faults against the judge's new claims and against the observations it lists as unexamined.
9. The runtime discards every snapshot and stored result whose dependencies changed. It keeps a result whose
   dependencies changed only if replaying the affected calls alone gives the same observations (paper §4.3). The loop
   returns to step 3.

Speed work follows the same loop. The developer measures the speed on a performance recording's session, the runtime
promotes the code it executes most and the functions it calls most to faster implementations (paper §4.6), and the
developer measures the speed again (rule 8). Epoch-parallel checking (paper §4.5) needs more than snapshots: each
epoch's inputs must be reproducible, and its boundary state and its effects outside the runtime must be known. The
developer adopts it only after showing those three things. When several stops are open, the developer chooses the next
by the objective of the current unit of work (rule 13).

## 11. Where each part comes from

### 11.1 The experience behind the rules

In its first week against the game, from 7 to 14 October 2026, w2m's runtime went from the game's first 13
instructions to 80.9 billion. By Sprint 068 it ran the game's batch-mode start-up to the end of the Windows
recordings: 168 lines of the game's log, and the 217 calls its main thread makes in that time. In the 320 sprints that
followed, the project rewrote the host in Rust, added an ahead-of-time translation cache and began running the game on
several virtual processors, and every one of those changes passed the project's checks. The recordings were never
extended, and the game never ran further. The checks did not require it to.

An analysis of 3 December 2026 (`docs/method-and-theory-interrogated-2026-12-03.md`) found the reasons, and each rule
below answers one of them.

| Rule | Finding |
|---|---|
| 1 | Before 16 October 2026, the runtime learned of each imported function only when a run stopped on it, though the import tables listed all of them (`docs/recentering-2026-10-16-knowable-first.md`). |
| 3 | The Windows recorder kept the first 32 calls of each function (`tools/jit_capture/call_trace.h` line 33): 3,499 of 69,601,860 calls in laptop run `c8814547-01`. Reports of "conforms, 0 defects" did not say so. |
| 4 | The call comparison applied two of the six relations. It accepted each value if any Windows run showed it (`crates/call_compare/src/lib.rs` lines 951-1010), kept system-assigned values in one map for the whole run, and compared kernel handles only as null or not null (lines 8-11, 720-738). |
| 5 | Only the machine-level judge used generated inputs; every function-family probe used fixed inputs built around the game's own calls. |
| 6 | No planted fault ever tested the recorder's 32-call limit, its missing memory contents or its missing COM calls. |
| 8 | Roadmap step 6, several virtual processors, ran for about 120 sprints without measuring the game's speed on more than two of them. |
| 11 | Every game run's record stamped its inputs with the hash of empty bytes, and the gates deleted each record before the next run (`scripts/gates.sh` line 178). |
| 13 | Each roadmap step named a measurement, but nothing stopped work when the measurement did not move. |

### 11.2 Sources of the method

| Idea | Source | Where it appears | What w2m has built |
|---|---|---|---|
| a porting compiler specialised to one program and one Mac | v0.2 §2 | section 2 | ahead-of-time translation of UnityPlayer.dll |
| correctness as a relation over observable behaviour, with six relations | v0.2 §3 | sections 1.2 and 7, rule 4 | exact values; one map per run for some system-assigned values; outcome sets applied value by value |
| clocks as inputs; controlled replay | v0.2 §3.1 | section 6 | none; any clock reading is accepted |
| work at the earliest valid stage; partial evaluation | v0.2 §2, §6 | rule 8 | the translation cache |
| concurrency as legal execution; litmus tests | v0.2 §9 | sections 7 and 8 | litmus tests for several virtual processors (`crates/w2m_vm/tests/litmus.rs`) |
| page geometry as a question of memory semantics | v0.2 §8 | machine and system levels | each guest page's state and protection kept in the host's own table (`crates/virtual_memory`) |
| contracts built from evidence of three kinds | v0.2 §11.1 | sections 1.3 and 2, rule 2 | contracts with status and applicability; no status per requirement |
| contracts compiled into tests, generators and checkers | v0.2 §11.2 | sections 2 and 7 | none |
| structured failure reports; repair kept apart from revision | v0.2 §11.3 | section 2, rule 7 | contract versions; no structured report |
| an orchestration harness with typed events and an append-only record | v0.2 §11.4 | rule 11 | typed run records (`crates/events`, vocabulary 0.14) |
| five test levels, with composition checked rather than assumed | v0.2 §12 | section 8 | machine, system and application judges |
| other implementations measured, not adopted | v0.2 §12.2 | section 10, step 5 | DXMT studied |
| correctness decides what is allowed, speed chooses among it | v0.2 §13 | rule 8 | no declared speed objective |
| artifact identity and reproducibility | v0.2 §14 | rules 10 and 11 | records with empty input hashes |
| the method as active learning | paper §4.1 | section 1.3, without a statistical guarantee | probes and conformance testing |
| exploration and pruning: branches and tree search | paper §2-3, §4.2 | section 10, step 5 | none |
| effort where the subject spends its time: bandits, tiered compilation | paper §4.2, §4.6 | section 10 | ahead-of-time translation; no promotion of frequently executed code |
| results stored with their dependencies: verifying traces, early cutoff | paper §4.3 | rule 10, section 10 step 9 | content identities for function families and instruction classes; no snapshots |
| bisection and delta debugging | paper §4.4 | section 10, step 4 | none |
| epoch-parallel checking | paper §4.5 | section 10 | none |
| snapshot restore by private memory mapping | paper §4.6 | rule 10 | none |
| ranked elimination of candidates; behaviour beyond the evidence | paper §5.3 | rule 9, section 10 step 5 | none |
| the block-coverage measure | paper §5.4 | section 9, within the verified frontier | none |
| three input sets; a second subject | paper §5.5, §7 | rules 5 and 12 | generated inputs at the machine level only; one subject |
| the 15-minute scenario: play on Windows while the Mac learns | paper §1.3, §6 | section 12, increment 5 | none |
| static knowledge first; execution finds the rest | `docs/recentering-2026-10-16-knowable-first.md` | rule 1, section 5 | the census of declared imports |
| progress and capability as properties apart from correctness | Tretmans 1996 | section 1.2 | progress checked only as reaching the batch-mode stop |
| four verdicts; unresolved kept apart from contradicted | `docs/review-2026-12-03-method-porting-by-observation.md` | section 8 | conforms or diverges only |
| the judge as an object built alongside the runtime | the same review | section 2 | none |
| the judge's set of consistent reference states | `docs/review-2026-12-04-method-porting-by-observation-r2.md` | section 7 | none |
| three frontiers | the same review | sections 1.5 and 9 | none reported |
| a unit of work closed by its acceptance checks | the same review; the roadmap's measurement per step | rule 13 | a measurement named for each roadmap step, never enforced |

## 12. Plan for Hail to the Rainbow

The plan is a sequence of five increments. Each increment applies the whole method once: it extends the inventory, the
recordings, the contracts, the runtime and the judge only as far as that increment's interval of the game requires, and
it closes only when that interval is verified. Nothing is built for its own sake; each part is built for the interval
that needs it.

At present the evidence frontier and the verified frontier both lie at the end of the game's batch-mode start-up in its
Intro scene: 168 log lines, the main thread's 217 calls, 80.3 billion instructions on one virtual processor. The
execution frontier is the same point, because the runtime stops by rule when it reaches the end of the recordings
(`crates/w2m_vm/src/batch_stop.rs`). The runtime has never run the game in play mode; a Windows play run (GitHub run
38113343972) leaves the batch path at its call 1538.

Increment 1 re-establishes the batch frontier on complete evidence. The runtime's records gain the hashes of their
actual inputs, their contract versions and their machine profiles, and the gates are changed to refuse a record without
them and to stop deleting records (rule 11). The developer builds the inventory for the game's seven x86-64 images
(section 5). The recorder is extended to the boundaries of section 6 for the batch interval, and the developer checks
it with its witnesses. The developer records batch sessions in both kinds on the laptop. The application-level judge is
rebuilt to keep the set of consistent reference states (section 7), to apply the six relations and to give the four
verdicts, and it checks the batch interval again against the new recordings. The increment closes when the batch
interval's observations are counted by verdict over every call; when a planted runtime execution that combines values
in a way the contract forbids is contradicted; when a planted fault in the pairing of a closed handle's reused value is
caught; and when the recorder's planted bypass is reported as missed.

Increment 2 runs past the end of the batch path. The developer records play sessions on the laptop from a stored input
script, through the main menu and into the first level, in both kinds. The runtime runs the play session from the
start, past call 1538, to its first new stop. The developer classifies that stop and each later one, builds what each
requires and checks it, adding generated and held-out inputs to each function family the interval uses (rule 5). The
developer also takes the first reproducible speed measurement of play: instructions per second per thread, and each
virtual processor's idle and busy time, at one, two and four virtual processors on the Mac, against a performance
recording on the laptop. The several-virtual-processor lock work stays stopped until this measurement exists. The
increment closes when the verified frontier lies past call 1538.

Increment 3 reaches the first Direct3D call. The recorder gains the COM interface calls of Direct3D 11 and DXGI,
checked by its witnesses. The runtime runs the play session to the game's first Direct3D call, and the judge verifies
the interval. Snapshots are built in this increment if reruns from the start have become the slowest step in the loop;
the developer measures that time first. The increment closes when the verified frontier reaches the first Direct3D
call.

Increment 4 produces the first verified frame. The runtime gains the window on AppKit's main thread, the Direct3D 11
boundary through DXMT, and the game's first `Present` on a `CAMetalLayer`. The recorder captures dynamic buffer
contents at `Unmap`, with only defined bytes compared. The composition judge checks the effects that cross from the CPU
to the GPU, and the frame judge compares the first frame with the laptop's saved frames within the contract's
numerical tolerance. The increment closes when the first frame is verified.

Increment 5 extends into sustained play. The developer records longer play sessions, toward the fifteen minutes of the
research paper's scenario (§6), and the loop extends the verified frontier through them. Speed is measured in frames
per second against the laptop's 112. The product judge follows with milestone D, step 7 of the roadmap
(`docs/rust-port-plan-2026-12-04.md`): it checks acquiring, installing, launching, closing and relaunching the game with
one command.

After increment 4, a second Unity 2019.4 game runs unchanged through the same loop. It tests whether the runtime
transfers to another game; it does not by itself show that every step of the method has been exercised. The developer
counts and classifies its stops and records what it needed that the first game did not.

The machine-level judge already uses generated inputs. Its reference moves from GitHub's runner virtual machines to the
laptop's own processor. The function-family judge and the call comparison are what the new application-level judge is
built from. The gates gain the checks of rules 3, 4, 11 and 13. These increments cover the eight necessities of section
4 of `docs/response-to-review-method-and-theory-2026-12-03.md`.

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
- [D3D11_MAP enumeration, Microsoft Learn](https://learn.microsoft.com/windows/win32/api/d3d11/ne-d3d11-d3d11_map)
- The research paper's references for each algorithm (Kocsis 2006, Auer 2002, Mokhov 2018, Zeller 2002, Veeraraghavan
  2011, Bala 2000, Agache 2020, Tero 2007, 2010, Reid 2012, Bonifaci 2012), listed in its section 10.
