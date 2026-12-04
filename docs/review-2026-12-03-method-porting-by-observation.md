# Review: porting a Windows program to the Mac by observation

Date: 2026-12-03. Status: complete. A review of `docs/method-porting-by-observation-2026-12-03.md` as of commit
7358da408, received from the user in chat on 2026-12-03 and kept as received, citation marks included. The
verification and its disposition follow the review.

---

# **Analysis and verification: Porting a Windows program to the Mac by observation**

## **1. Overall finding**

**The method is fundamentally sound. Its central construction principle is correct. Its formal statement of correctness, however, is stronger than its proposed verification machinery can establish, and several of the operational rules still permit the kind of stagnation the document was written to eliminate.**

The important idea is the relationship between three objects:

- The existing system, which supplies empirical evidence.
- The subject program, which determines what needs to be constructed.
- The new system, which grows through successive, independently verified constructions.

This is a coherent method of software construction. It avoids requiring a complete specification of Windows before beginning to build a replacement runtime. It also provides a principled way of determining what to build next.

The most important sentence in the document is:

> The subject decides where M′ must learn next, and the reference decides what is true there.

That is the organizing principle. The contracts, probes, judges, snapshots, allocation mechanisms and compilation strategies are subordinate to it.

My assessment of the document's major components is as follows:

| Component                         | Finding                                                  |
| --------------------------------- | -------------------------------------------------------- |
| Subject-directed construction     | Sound                                                    |
| Knowable-first rule               | Sound, with limits to static discovery                   |
| Evidence-derived contracts        | Sound                                                    |
| Separation of repair and revision | Sound and important                                      |
| Observable trace refinement       | Correct direction; incomplete formalization              |
| Active learning interpretation    | Valid, but the mathematical claim is overstated          |
| Differential testing              | Well supported                                           |
| Recording methodology             | Insufficiently specified                                 |
| Six observation relations         | Useful, but their composition is underspecified          |
| Snapshot-based construction       | Sound, subject to state completeness                     |
| Search and allocation mechanisms  | Plausible; benefits remain empirical questions           |
| Growth measure                    | Useful but insufficient as the primary measure           |
| Application plan                  | Requires changes to dependencies and acceptance criteria |

I would retain the architecture of the method. I would correct its semantics and the execution rules before undertaking another substantial implementation cycle.

This review verifies the supplied document's internal reasoning and relevant external research. The underlying repository, sprint records and earlier research documents were not supplied, so the historical findings and statements about what is currently implemented remain reported findings rather than independently verified facts.

## **2. The formal definition of correctness needs correction**

Section 1 defines the objective as:

\\[ T(G,M')\subseteq T(M) \\]

The intended relationship is right, but the two sides are not sufficiently constrained. They must describe comparable executions of the same subject under corresponding conditions.

A more precise definition is:

\\[ \forall e\in E,\quad \pi(T(G,M',e)) \subseteq\_{\mathcal R} \pi(T(G,M,e)) \\]

Where:

| Symbol           | Meaning                                         |
| ---------------- | ----------------------------------------------- |
| \\(G\\)          | The subject program                             |
| \\(M\\)          | The reference system                            |
| \\(M'\\)         | The constructed system                          |
| \\(e\\)          | The initial conditions and environmental inputs |
| \\(E\\)          | The declared space of supported environments    |
| \\(\pi\\)        | Projection onto subject-observable behavior     |
| \\(\mathcal R\\) | The applicable observation relations            |

This expresses the desired relationship more accurately: executions of the subject on the constructed system must correspond to executions permitted on the reference system under equivalent conditions.

There is also a fundamental distinction between **correctness and completeness**.

An implementation that executes the first ten instructions correctly and then stops could satisfy certain definitions of finite trace inclusion. It would nevertheless be an unsuccessful port.

The method consequently needs three separate properties:

- **Correctness:** The behavior produced is permitted.
- **Progress:** The program continues to execute where it is required to.
- **Capability:** The program completes the supported operations and sessions.

Section 7 already contains progress obligations, but they need to appear in the founding definition, rather than merely as one kind of observation.

The distinction is well established in input/output conformance testing, including work on observable inactivity and quiescence by Jan Tretmans.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://ris.utwente.nl\&sz=32)

ris.utwente.nl+1



## **3. The principal epistemological error: observing a system is not the same as knowing its permitted behavior**

This is the most significant theoretical issue.

The document defines a recording set such that a value conforms when some recording shows it.

Consider a hypothetical system that produces these pairs of observations:

Reference recordings

**Recording A**

Call 1 → 0

Call 2 → 1

**Recording B**

Call 1 → 1

Call 2 → 0

Independently accepting observed values

**Constructed system**

Call 1 → 1

Call 2 → 1

Each individual value has been observed.

The combined execution may be impossible.

The individual values conform to observations. The combined behavior may violate a system invariant.

This matters enormously for Windows behavior involving handles, threads, waits, clocks, memory ownership, asynchronous operations and graphics resources.

The judge must preserve the relationships between observations, not merely their individual admissibility.

There is a second problem. If Windows has 100 permitted outcomes and five have been observed, the remaining 95 are not necessarily incorrect.

The appropriate verdicts are therefore:

| Verdict      | Meaning                                                                    |
| ------------ | -------------------------------------------------------------------------- |
| Conforming   | Supported by applicable evidence under the declared relation               |
| Contradicted | Violates an established requirement or sufficiently controlled observation |
| Unresolved   | Neither established nor contradicted                                       |
| Unjudged     | No applicable verification was performed                                   |

The method must distinguish **absence of evidence from evidence of impossibility**.

This strengthens rather than changes the original idea. It makes the contract a progressively acquired representation of the reference system instead of a collection of interchangeable recorded answers.

## **4. Verification of the theoretical foundations**

### **Angluin — active learning**

The citation is relevant and correctly identified.

Angluin's 1988 paper distinguishes membership queries, equivalence queries and learning through random sampling.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://doi.org\&sz=32)

DOI+2



However, two corrections are necessary.

First, a probe of a nondeterministic Windows system is not generally a membership query in Angluin's strict sense. It obtains one execution outcome. It cannot necessarily determine whether another outcome is impossible.

Second, the following statement is not established by the method:

> With that stand-in the guarantee is approximate correctness on the distribution the tests were drawn from.

A PAC-style guarantee requires an appropriate sampling procedure, an error definition, a confidence bound and assumptions about the samples and hypotheses being evaluated.

For example, for a fixed implementation tested on \\(n\\) independent samples, observing no failures gives a simple bound:

\\[ P(\text{zero failures}\mid p\geq\epsilon) \leq(1-\epsilon)^n \\]

Under those assumptions, 299 independent successful tests would exclude a failure probability of 1% or greater at approximately 95% confidence.

But 299 calls within a single game execution are not necessarily 299 independent samples.

The correct conclusion is that active learning supplies a theoretical framework for the method. A statistical correctness guarantee would require additional machinery.

### **McKeeman — differential testing**

**Verified.**

The 1998 paper describes differential testing of comparable implementations using mechanically generated inputs and the investigation of divergent behavior. This is directly applicable to w2m.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://www.mrynet.com\&sz=32)

mrynet.com



The document's insistence on generating inputs beyond those encountered by the game is particularly well founded.

### **Martignoni et al. — testing CPU emulators**

**Verified.**

The 2009 research tested QEMU, Valgrind, Pin and BOCHS against physical IA-32 processors using generated instruction tests and discovered defects in all four.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://expertise.unimi.it\&sz=32)

Testing CPU emulators+1



This is strong empirical support for the machine-level judge.

Running commercial software successfully does not exercise the full space of instruction semantics, particularly boundary conditions, flags, exceptional behavior and unusual operand combinations.

### **Physarum, tree search, bandits and incremental computation**

These are plausible sources of computational mechanisms. Nothing in the supplied document establishes that their combination will be efficient for this particular construction problem.

Their status should be architectural hypotheses with measurable costs and benefits.

The method does not depend on their success. Subject-directed construction can operate without tree search, bandit allocation or epoch-parallel execution.

That independence is important.

## **5. The knowable-first rule is correct but needs a stricter interpretation**

Section 5 is one of the strongest parts of the document.

There are substantial quantities of information already present in the executable images and their specifications. Discovering that information through successive runtime failures would be an unnecessarily expensive procedure.

However, the static analysis cannot guarantee discovery of every function or instruction form.

For example, Microsoft documents that x64 leaf functions may not have function-table entries. Recursive disassembly beginning at exception-table entries, exports and entry points can therefore miss code.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://learn.microsoft.com\&sz=32)

Microsoft Learn+1



Similarly, `GetProcAddress` supports runtime lookup by ordinal as well as by name. Looking for strings in the binary cannot establish the complete dynamic dependency surface.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://learn.microsoft.com\&sz=32)

Microsoft Learn



The inventory needs to distinguish:

| Surface                                        | Status     |
| ---------------------------------------------- | ---------- |
| Declared imports and delay imports             | Enumerated |
| Statically identified dynamic dependencies     | Discovered |
| Statically reachable instructions              | Discovered |
| Dynamically executed instructions              | Observed   |
| Unresolved indirect targets and generated code | Unknown    |

There is also an important operational distinction.

**Enumerating a surface does not require implementing the entire surface.**

The method should enter everything that can be established statically, then use the subject to determine which parts need executable implementations.

Otherwise, knowable-first could turn into another open-ended implementation program disconnected from actual subject progress.

## **6. The recorder is not yet adequately specified**

Section 6 is moving in the right direction, but recording every imported function call is not equivalent to recording every subject-observable interaction.

The missing categories include memory-mapped operations, asynchronous writes, direct system calls, indirect function calls, callbacks, exceptions and state changes that occur between calls.

Direct3D 11 provides a concrete example.

Both API calls can be recorded correctly while the resource data written between them remains unrecorded.

This is exactly how Direct3D permits applications to update dynamic resources.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://learn.microsoft.com\&sz=32)

Microsoft Learn+2



Recording function arguments and return values is necessary but insufficient. The recorder must be constructed against the semantics of each boundary.

### **The coverage denominator**

The requirement that calls counted equal calls recorded is also insufficient unless the two counts are independently established.

If both counters reside within the same hook, they can agree perfectly while an entire class of calls bypasses the hook.

Recorder verification therefore needs independent witnesses, such as controlled test programs with known event counts, instruction-level observations and deliberately introduced bypasses.

### **Time Travel Debugging**

Microsoft's TTD is an appropriate supplementary instrument, but its limitations are material:

- It operates in user mode.
- It cannot modify recorded history during playback.
- Microsoft reports typical recording overhead of approximately 10–20 times, with substantial variation.
- Recording and replay defects can leave gaps in recorded execution.&#x20;

  [image](https://www.google.com/s2/favicons?domain=https://learn.microsoft.com\&sz=32)

  Microsoft Learn+2



The method should distinguish high-fidelity semantic recordings from lightly instrumented performance runs.

A completely instrumented execution may exhibit different scheduling and timing behavior from an ordinary execution. Measuring the overhead is necessary, but does not by itself eliminate that difference.

### **Recording termination**

The rule that a session is repeatedly recorded until no new variable value appears is not a reliable stopping condition.

Some values, particularly clocks and identifiers, may continually vary. Rare scheduling outcomes may remain undiscovered after many apparently identical executions.

Recording sets need explicit sampling budgets, normalization rules, coverage objectives and declared limits.

## **7. The six relations are necessary, but not independent**

The six relations form a useful basis for constructing the judge. Each needs additional semantics.

| Relation            | Required refinement                                                        |
| ------------------- | -------------------------------------------------------------------------- |
| Exact bits          | Exclude undefined flags, padding and unspecified bytes where appropriate   |
| State relation      | Preserve object identity, lifetime, aliasing, offsets, ownership and reuse |
| Allowed outcome set | Condition permitted outcomes on preceding state and events                 |
| Partial order       | Include memory-model constraints, synchronization and causal dependencies  |
| Numerical envelope  | Define tolerances, exceptional values and accumulation of error            |
| Progress obligation | Define the required event, conditions and applicable time or work bound    |

The important property is that the relations operate together.

For example, an object returned by one function may subsequently be supplied to another function, waited upon by a thread, closed and eventually replaced by a new object assigned the same handle value.

The judge must preserve that entire lifetime. A permanent one-to-one mapping of numerical handles is insufficient.

This suggests that the judge should itself maintain an abstract state of the reference execution and the constructed execution.

It is not merely a trace comparator. It is a stateful interpreter of the contract.

That observation gives considerably more substance to the proposed specification compiler.

## **8. Snapshots, search and incremental verification**

These mechanisms are technically credible, but the document understates their prerequisites.

### **Snapshots**

A complete snapshot must preserve or reconstruct everything that can influence subsequent subject behavior, including guest memory, registers, threads, pending operations, virtual clocks, synchronization objects and external resource state.

Copy-on-write memory alone does not accomplish this.

Graphics resources, in particular, may require explicit serialization, reconstruction or replay from an earlier boundary.

The first snapshot mechanism can legitimately support only a restricted phase of execution. Its applicability should be extended as additional stateful services are implemented.

### **Bisection**

Bisection works when the predicate being tested supports it.

If the predicate is whether *any divergence has occurred in the execution prefix*, it can be monotonic and suitable for binary search.

If the predicate is whether two systems currently have different states, divergence may appear and subsequently disappear. Ordinary bisection is then insufficient.

The document needs to identify which predicate its divergence search uses.

### **Epoch-parallel verification**

DoublePlay provides a genuine precedent. Its authors demonstrated parallel execution of replay epochs using checkpoints and a specific strategy for handling shared-memory nondeterminism.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://researchconnect.suny.edu\&sz=32)

SUNY Research Connect



It does not follow that arbitrary epochs of w2m execution can be independently verified simply because snapshots exist.

The method must also establish reproducible epoch inputs, correct boundary states and the treatment of external effects.

### **Dependency-based reuse**

This is potentially one of the most valuable ideas in the project.

However, the dependency set must cover more than the identities of contract rules and services invoked. It must include implementation versions, configuration, initial state, input data, scheduling assumptions and any other information that affects the saved result.

Invalidating too much wastes computation. Invalidating too little corrupts the verification system.

Correct invalidation comes first.

## **9. The growth measure is useful, but it does not measure the entire object**

The proposed measure is:

\\[ g=\frac{|B\_{M'}\cap B_M|}{|B_M|} \\]

This is a legitimate measure of basic-block coverage relative to a reference execution.

It is not, by itself, a measure of how much of the program works.

For illustration, a runtime could exhibit the following progress:

Hypothetical example — not measured w2m data

Startup blocks

**98%**

Menu operation

**0%**

Gameplay

**0%**

The runtime may execute substantial amounts of code without acquiring any new usable capability.

Section 9 already recognizes several different measurements. They should remain separate rather than being collapsed into a single growth score.

| Dimension            | Measurement                                         |
| -------------------- | --------------------------------------------------- |
| Evidence acquisition | Newly recorded and characterized reference behavior |
| Implementation       | Newly served instructions and service operations    |
| Verification         | Newly judged behavior                               |
| Execution            | Furthest valid subject execution                    |
| Capability           | Completed subject operations and sessions           |
| Reusability          | Behavior transferred to another subject             |
| Efficiency           | Cost of execution and verification                  |

These dimensions reveal where work is actually occurring.

A sprint may legitimately improve verification or reduce execution cost without extending gameplay. The issue is whether that was the declared objective and whether the relevant measurement improved.

## **10. The document's own account of failure**

This is where the document becomes particularly interesting.

It reports that the subject reached the end of its recordings at Sprint 068, and that the following 320 sprints did not extend that frontier.

If accurate, this is not fundamentally a failure of binary translation, runtime construction or reverse engineering.

**It is a failure of the controlling process.**

The document describes the following situation:

The control system allowed successful local activity to continue indefinitely without advancing the object being constructed.

The proposed new rules improve this considerably. But they still lack one essential invariant:

**Every unit of construction work must declare which measured property it is intended to advance, and completion must be determined by that property.**

The process should distinguish legitimate outcomes such as:

- Acquisition of previously unavailable evidence.
- Establishment of a previously unknown contract.
- Resolution of a specific discrepancy.
- Extension of verified execution.
- Improvement of a measured performance or verification cost.

Repeated success against an unchanged test set is regression verification. It is not evidence of further construction.

There also needs to be an enforced review condition when a declared objective fails to advance within its allocated work budget.

Otherwise, the newly proposed recorder, judge and snapshot mechanisms could themselves become the subjects of another 320 sprints.

## **11. Problems in the application plan**

Section 12 is directionally correct but contains several dependency errors.

| Piece                | Finding                                                                       |
| -------------------- | ----------------------------------------------------------------------------- |
| A. Recorder          | Necessary, but completeness must be bounded by a declared observation surface |
| B. Sessions          | Correct; acquire progressively longer evidence                                |
| C. Knowable surface  | Should begin immediately, alongside A                                         |
| D. Application judge | Correct; must enforce correlated state and explicit unresolved verdicts       |
| E. Generated rows    | Correct; held-out tests must remain separate from implementation feedback     |
| F. Snapshots         | Valuable, but should not block all further subject progress                   |
| G. Play edge         | Correct primary construction objective                                        |
| H. Speed             | Correct; measure before optimizing                                            |
| I. Whole records     | Must precede new evidence collection, not follow it                           |
| J. Second game       | Correct transfer experiment, but not sufficient to prove broad reusability    |

There are also two omissions. The document requires composition and product judges, yet neither receives a distinct construction task in Section 12.

This is an internal inconsistency.

I would change the dependency structure to the following:

Snapshots accelerate the construction loop; they need not be a prerequisite to executing it. The recorder and judge should grow with the play frontier.

The difference is that the infrastructure and the subject grow together. The infrastructure does not become an independent, open-ended program of work.

## **12. The deeper structure of the method**

I think there are actually three coupled construction processes here, not two.

The contract, the implementation and the ability to verify the implementation are all incomplete objects undergoing construction.

The failure described in this document appears to have occurred because these three objects did not grow together.

The runtime continued changing. The body of reference evidence did not grow. The judge did not adequately characterize the limits of what it verified.

Recognizing the judge as a construction object in its own right explains why the coverage statements and fault plants are so important. The method must continually establish not only that the runtime works, but also that its instruments can distinguish working behavior from incorrect behavior.

## **13. Final determination**

The founding method survives examination. The following are the substantive corrections required:

1. Formalize correctness as conditional trace refinement with explicit progress obligations.
2. Preserve correlated behavior and distinguish unresolved outcomes from contradicted outcomes.
3. Remove the unconditional PAC guarantee.
4. Specify recording completeness relative to independently verified observation surfaces.
5. Treat the contract, runtime and judge as three coupled construction objects.
6. Make reproducible records foundational and snapshots incrementally applicable.
7. Introduce an enforceable relationship between construction work and measured progress.
8. Restore composition testing and product testing to the actual execution plan.

The most valuable idea here is not the application of active learning, differential testing or biological growth mechanisms individually. Those have precedents.

It is their organization into a general method for constructing an executable replacement for an incompletely understood system, with the subject program directing the acquisition of knowledge and the implementation of that knowledge.

That is a substantial and technically coherent research direction.

The immediate test of the revised method is whether it can advance the verified execution of *Hail to the Rainbow* beyond the existing frontier, while retaining independently inspectable evidence of what it learned, what it built and why the new behavior is correct.

Everything else should serve that construction.

---

## Verification and disposition (2026-12-03)

Each point was checked against the repository or a primary source before it was applied. The review had no access to
the repository; the repository checks below settle the points it left as reported findings.

| Point | Check | Result | Applied in the method |
|---|---|---|---|
| §2 conditional refinement over environments, projection, relations | the method's §1 formula | holds: the formula named no environment or projection | §1, the formula |
| §2 correctness, progress, capability as three properties | Tretmans (1996), quiescence in ioco: *Software: Concepts & Tools* 17(3), TACAS 1996 ([utwente](https://research.utwente.nl/en/publications/test-generation-with-inputs-outputs-and-repetitive-quiescence/)) | holds | §1, three properties |
| §3 values accepted independently can form an impossible combination | `crates/call_compare/src/lib.rs` `compare_set` (951-1010): w2m is judged against each Windows run separately, and a divergence is dismissed when another run agrees at that one key | holds: w2m may match run A at one call and run B at the next and pass | §7, relation by whole run; rule 4 |
| §3 four verdicts; absence of evidence apart from impossibility | the method's rules 2-3 | holds: the method had only conforms and unjudged | §8, four verdicts |
| §4 a probe of a nondeterministic system is not a strict membership query | Angluin (1988) defines membership for a deterministic target | holds | §1 |
| §4 the PAC sentence overstated; (1-ε)^n for n independent samples | 0.99^299 = 0.0495 | holds: the bound needs independent samples, and calls of one run are not | §1, the guarantee restated |
| §4 search, allocation and epochs are hypotheses, and the method stands without them | the paper §4.2-4.5 | holds | §1, §10 |
| §5 static discovery is incomplete: leaf functions, ordinals | Microsoft's x64 unwind rules give no table entry to a leaf function ([x64 exception handling](https://learn.microsoft.com/cpp/build/exception-handling-x64)); `GetProcAddress` takes an ordinal | holds | §5, status per surface |
| §5 enumerating is not implementing | the knowable-first rule enters facts; the subject decides what is implemented | holds | rule 1, §5 |
| §6 calls between which memory is written: `Map` then `Unmap` | Microsoft's "How to: Use dynamic resources" writes through `Map`'s pointer before `Unmap` ([Microsoft Learn](https://learn.microsoft.com/windows/win32/direct3d11/how-to--use-dynamic-resources)) | holds | §6, boundary by boundary |
| §6 the coverage count needs an independent witness | the method's manifest compared two counts from one hook | holds | §6, witnesses |
| §6 TTD: user mode, read-only replay, 10-20x | Microsoft's TTD overview: "about a 10x-20x performance hit in typical recording scenarios"; user mode only; traces of several gigabytes in minutes ([Microsoft Learn](https://learn.microsoft.com/windows-hardware/drivers/debugger/time-travel-debugging-overview)) | holds | §6, two kinds of recording |
| §6 "record until no new value" is no stopping rule | clocks vary on every run (`Space::Clock` in `call_compare` accepts any value) | holds | §6, declared counts |
| §7 a permanent one-to-one map breaks under reuse | `call_compare` `OneToOne::same` (720-738): one map per space for the whole run; kernel handles are not mapped at all, only compared by nullness (lib.rs 8-11) | holds, and the code is weaker than the review assumed | §7, lifetimes; the judge as a stateful interpreter |
| §8 snapshot completeness; bisection's predicate; epoch prerequisites; the dependency set | the paper §4.3-4.5 | holds | rule 10, §10 |
| §9 the growth measure is one dimension of seven | the method's §9 | holds | §9, seven dimensions |
| §10 every unit of work declares the measured property it advances, with a review when it does not advance | the roadmap's step 6 ran 120 sprints without its figure | holds | rule 13 |
| §11 dependency errors: C with A; I first; F not a gate; composition and product pieces missing | the method's §12 | holds | §12, reordered, two pieces added |
| §12 three coupled objects: contract, runtime, judge | the method's §2 named two loops | holds | §2, three objects |

One term is changed on the way in: the review's "cost of execution and verification" is stated as time, since the
project uses "cost" for money only.
