# Review of the method, round 2: verification and editorial review

Date: 2026-12-04. Status: complete. Two reviews of `docs/method-porting-by-observation-2026-12-03.md` as of commit
996cd983c, received from the user in chat on 2026-12-04 and kept as received. The first verifies the revision that
applied `docs/review-2026-12-03-method-porting-by-observation.md`; the second reviews the writing against E. B. White
and George Orwell. The verification of both and where each point was applied follow them.

---

# **Verification of the revised method**

The revision resolves most of the substantive problems identified in the preceding review. It is considerably stronger as a specification of a construction process.

In particular, it now recognizes that **the contract, runtime and judge are three distinct objects that must grow together**, and it connects the construction process to measured progress.

The remaining problems are more specific. They concern what a judge can actually establish, how verified progress is distinguished from speculative execution, and whether the rules of the method are enforced by the work loop.

## **1. Verification against the previous review**

| Previous finding                                  | Revised document       |
| ------------------------------------------------- | ---------------------- |
| Incorrectly scoped trace inclusion                | Corrected              |
| Correctness without progress                      | Corrected in principle |
| Independent acceptance of correlated outcomes     | Corrected              |
| Unjustified PAC guarantee                         | Mostly corrected       |
| Incomplete static discovery presented as complete | Corrected              |
| Recorder coverage without independent witnesses   | Corrected in principle |
| Recording until variation ceases                  | Corrected              |
| Missing stateful comparison                       | Corrected              |
| Insufficient snapshot state and dependencies      | Corrected              |
| Invalid assumptions about bisection               | Mostly corrected       |
| Premature epoch-parallel verification             | Corrected              |
| Overreliance on block coverage                    | Corrected              |
| Missing enforcement of progress                   | Partially corrected    |
| Snapshots blocking construction                   | Corrected              |
| Missing composition and product judges            | Corrected              |
| Incomplete records                                | Corrected in principle |

The revision has addressed the earlier review substantively, rather than merely adopting its terminology.

I would not reopen its founding direction or reorganize the document again. The remaining corrections can be made within its existing structure.

## **2. The remaining primary error: the claim exceeds the evidence**

Section 1 still states:

> Where the reference has been recorded and probed, the method claims that G cannot tell M′ from M.

That is stronger than what the method establishes. It also contradicts the much more careful treatment of evidence introduced elsewhere in the revision.

A recording establishes particular observed behaviors. A probe establishes behavior under particular conditions. Neither establishes general indistinguishability.

The corrected statement should be:

> Where the reference has been recorded and probed, the method establishes conformance over the observations judged, under the applicable contracts and comparison relations. Its claim extends only as far as that evidence and those checks.

This is important because the rest of the document now correctly distinguishes conformance, contradiction, uncertainty and absence of judgment. The founding claim must respect those distinctions.

## **3. The judge needs an explicit computational model**

Sections 4 and 7 now require that one allowed reference execution explain the entire constructed execution. This is semantically correct.&#x20;

Pasted text(10).txt



But how does the judge determine whether such an execution exists?

There are three distinct cases.

| Available evidence                           | What the judge can establish                |
| -------------------------------------------- | ------------------------------------------- |
| A corresponding recorded execution           | Conformance to an observed execution        |
| A sufficiently specified behavioral contract | Conformance to a contract-derived execution |
| Incomplete recordings and contracts          | Unresolved behavior                         |

Consider a reference machine with three possible state transitions, only two of which have been recorded.

The judge must retain a set of possible reference states or an equivalent symbolic representation. Each observation constrains that set.

The general operation is:

\\[ S\_{i+1}=\operatorname{Compatible} \bigl(\operatorname{Transition}(S_i),o\_{i+1}\bigr) \\]

Where \\(S_i\\) represents the possible reference states consistent with the execution so far.

An incomplete contract may prevent the judge from constructing or eliminating all those states. That produces an unresolved verdict, not an automatic contradiction.

This need not initially be implemented as a general symbolic execution engine. Individual contracts can implement their own state transitions and constraints. But this is the computational meaning of the stateful judge described in the document.

It also provides a much clearer direction for the eventual specification compiler.

## **4. Verified execution and speculative execution are still conflated**

Section 9 defines execution progress as:

> The furthest point of each session w2m reaches with nothing contradicted.

This is incorrect as a measure of verified execution. An entirely unjudged execution can contain nothing contradicted.

The method needs to distinguish three frontiers.

Illustrative execution — not actual w2m measurements

Each frontier answers a different question:

- **Evidence frontier:** How far has the reference been observed?
- **Verified frontier:** How far has the constructed execution satisfied the required checks?
- **Execution frontier:** How far can the constructed runtime execute?

The distinction is particularly relevant here because the reported failure involved the evidence frontier remaining stationary for 320 sprints.

These should be independently reported, with the gaps between them visible in every construction record.

Rule 9 also goes slightly too far in saying that every answer beyond a recording is a hypothesis. A service may already have a documented and independently tested contract even though the game has never been recorded invoking it at that point.

What remains unverified is the new **composition and application execution**, not necessarily every component answer.

## **5. Rule 13 needs one further refinement**

Rule 13 is the most important operational addition:

> Every unit of work names the dimension of progress it will move ... It closes when the figure has moved, or closes as not done with the figure stated.

This addresses the original control failure. However, moving a measurement is not necessarily the same as achieving the purpose of the work.

For example:

| Work                    | Insufficient completion condition | Actual completion condition                                          |
| ----------------------- | --------------------------------- | -------------------------------------------------------------------- |
| Extend the recorder     | More events recorded              | Specified missing event classes captured and independently checked   |
| Extend a service family | More functions implemented        | Required operations satisfy their contracts                          |
| Advance execution       | More instructions executed        | A previously blocked subject operation completes                     |
| Improve speed           | FPS changes                       | Target improvement achieved under unchanged correctness requirements |
| Establish a baseline    | Performance improves              | Reproducible measurement obtained                                    |

The last case exposes an internal inconsistency: the plan's performance measurement task H is legitimate work even though it may not improve performance at all.

The unit of construction should therefore declare:

```
Objective
Existing measured state
Required resulting state
Acceptance checks
Work budget
Actual resulting state
```

The measurement is evidence of the objective's achievement. It is not a substitute for the objective.

This distinction prevents the process from optimizing coverage counts, instruction counts, implemented-function counts or other figures without advancing the actual construction.

## **6. Verification of the revised theoretical claims**

### **Trace refinement and progress**

The revised formal statement is substantially correct.

Two qualifications remain. First, the inclusion relationship must explicitly quantify over complete traces or prefixes and specify how the relations are applied. Second, progress obligations must depend on the corresponding reference conditions, including the permissible scheduling and environmental assumptions.

Tretmans's 1996 paper is correctly cited. It supplies a formal treatment of input/output conformance and observable quiescence. It supports the direction of the revision, although the document's three-part distinction between correctness, progress and capability is its own engineering formulation.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://research.utwente.nl\&sz=32)

UT Research Information+1



### **Active learning and statistical testing**

The revised interpretation of Angluin is correct. Her framework distinguishes queries that establish membership or equivalence from random-sampling approaches to approximate identification.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://doi.org\&sz=32)

DOI+1



The numerical example is also correct:

\\[ 0.99^{299}\approx0.0495 \\]

However, independent inputs alone are insufficient. The bound requires a fixed implementation, independent trials from a defined distribution, and an applicable failure detector.

If the implementation changes in response to failures encountered during those trials, the final implementation needs a fresh evaluation sample.

This also affects the held-out testing rule. Held-out failures can legitimately become implementation work, but the affected tests then cease to be held out. They enter the regression suite, and fresh held-out tests must replace them.

The document's rule that held-out tests never feed back into implementation is unnecessarily restrictive.

### **Bisection**

The revised monotonic predicate is correct.

One wording correction remains: bisection finds the earliest **detectable contradiction**, not necessarily the source of that contradiction.

A bad memory write may occur thousands of instructions before its observable consequence.

Localization and causal diagnosis remain separate operations.

## **7. The recorder is now correctly directed, but its boundary specification needs more precision**

The distinction between semantic and performance recordings is sound. Microsoft's documentation confirms the substantial overhead of Time Travel Debugging, including typical slowdowns of approximately 10–20 times.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://learn.microsoft.com\&sz=32)

Microsoft Learn



There are three remaining technical issues.

**Input memory.** Recording integer arguments, floating-point arguments and output memory does not necessarily record the input data behind pointer arguments. Structures, strings, arrays, nested pointers and resource contents may all influence the reference's behavior.

A function signature alone cannot describe these completely. The recording contract must describe the memory's extent, direction, lifetime and observation point.

**Mapped memory.** Recording Direct3D resource contents at `Unmap` is directionally correct, but it must distinguish defined data from unspecified contents and account for the mapping mode. For example, `D3D11_MAP_WRITE_DISCARD` makes previous resource contents undefined. A byte-for-byte comparison of an entire mapped resource could therefore produce invalid failures.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://learn.microsoft.com\&sz=32)

Microsoft Learn+1



**Independent coverage.** An instruction-level witness over one stretch establishes coverage for that stretch. It does not establish that all subsequent recordings have complete coverage.

The manifest should identify the scope of each independent witness and distinguish measured coverage from coverage inferred from previously validated instrumentation.

These are refinements to the recorder specification, not reasons to alter the recorder's architecture.

## **8. Minor internal inconsistencies**

| Location                    | Remaining issue                                                                                                                                                                        |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Section 1                   | A hypothesis is classified as evidence even though it is explicitly unsupported. It is better classified as an epistemic status.                                                       |
| Section 1                   | Clock readings are included in the environment. Distinguish externally supplied time from clock responses produced by the runtime.                                                     |
| Rule 5                      | All five testing levels require three input sources, but the application and product test specifications do not fully enact that rule.                                                 |
| Rule 8                      | Measured time replaces the original declared cost objective. Time may be the primary cost, but memory and verification costs may also matter.                                          |
| Section 6                   | Semantic recording timing is excluded as evidence, yet clock behavior and timeout semantics still require verification. Distinguish performance measurement from temporal correctness. |
| Section 12, D               | A planted mixture of two recordings should be rejected only when the mixture violates an established constraint. Different recordings can contain legally composable behavior.         |
| Section 12, D               | Handle reuse is legal. The planted fault should be incorrect identity or lifetime tracking across reuse.                                                                               |
| Section 12, J               | Reaching the first frame does not establish that every step of the method has been exercised.                                                                                          |
| Section 12, final paragraph | The gates cannot remain entirely unchanged if they must begin enforcing complete records and new acceptance rules.                                                                     |

None requires architectural revision.

## **9. The application plan is now viable**

The revised order addresses the most serious dependency problems.

In particular:

- Whole records precede new evidence.
- Static inventory and recording infrastructure proceed together.
- The recorder and judge expand with the actual execution frontier.
- Snapshots are no longer prerequisites for forward progress.
- Performance work has a measurement requirement.
- Composition and product verification have explicit places in the plan.

I would make one further change to the immediate execution of the plan.

Instead of treating the first Direct3D call, the window and the first frame as one substantial construction phase, use each as an independently closed application of the complete method.

Successive construction increments

1. **Reestablish the existing batch frontier**

   Complete records, widened instrumentation, reconstructed verdicts and independently checked coverage.
2. **Cross the existing stop**

   Obtain new reference evidence, identify the precise missing behavior, construct it and verify the newly reached stretch.
3. **Reach the first Direct3D operation**

   Extend the applicable contracts, recorder and judge only as required.
4. **Produce the first verified frame**

   Establish the necessary graphics operations, cross-component behavior and output comparison.
5. **Extend into sustained interactive execution**

   Repeat the same method with increasingly substantial sessions.

This is already implicit in the revised document. Making it explicit in the construction records would prevent the individual infrastructure tasks from becoming detached from their purpose again.

## **10. Final determination**

The document is now substantially correct as a research and engineering method.

The remaining essential changes are:

1. Narrow the claim of indistinguishability to what the evidence establishes.
2. Define the computational semantics of the stateful judge.
3. Separate the evidence, verification and execution frontiers.
4. Tie each unit of work to a concrete acceptance condition, not merely a changing figure.
5. Tighten the recording and statistical-testing requirements.

I would make those corrections locally and proceed with construction. I would not commission another general methodological rewrite.

The outstanding questions are now predominantly empirical: whether the recorder can capture the necessary boundaries, whether the judge can express the required contracts, whether the runtime can advance efficiently, and whether its constructed behavior transfers to another subject.

The repository, cited internal research documents and sprint records remain unavailable in this review, so I cannot independently verify the reported implementation status or historical measurements.

**The method is ready to be exercised. The next substantive evidence should come from constructing and verifying the first previously unreachable stretch of the subject, rather than from further elaboration of the method itself.**

---

# **Editorial review: E. B. White and George Orwell**

The document should be examined according to the principles of *The Elements of Style* and Orwell's *Politics and the English Language*: whether the writer has a clear picture of what he means, whether his words convey that picture, and whether anything in the writing obstructs the reader's understanding.

The central defect is that the document **mistakes simplicity of vocabulary for clarity of expression**. It frequently replaces precise technical language with short, ordinary words. The resulting sentences look simple but require considerable interpretation.

White would object to the unnecessary burden placed on the reader. Orwell would object to the distance between the words and the actual events they describe.

Neither would recommend making the document less technical. Both would recommend making it more intelligible.

## **1. E. B. White: clarity, order and economy**

### **The document does not introduce its subject**

The opening begins:

> This is the method w2m works by. It comes from the founding direction ...

The reader is immediately presented with the history of the document before being told what w2m is, what it does or why it exists.

White's principles of composition favor an intelligible order. Give the reader the subject before giving its history.

A better opening:

> w2m is a system for running unmodified Windows programs on the Mac. Rather than reproduce Windows in its entirety, it constructs the parts of Windows that a particular program requires. This document describes how those requirements are discovered, implemented and verified.

The references to earlier research can follow. They establish the origin of the method, but they do not explain it.

### **Brevity has been achieved at the expense of meaning**

Consider:

> Enter the surfaces of section 5, with their status, before the first run of a new subject or session.

This is a short sentence, but nearly every significant word requires interpretation.

A clearer sentence:

> Before running a program, examine its executable files. Record its imports, instruction forms and file formats, distinguishing complete findings from partial ones.

Strunk and White's injunction to omit needless words does not mean omitting necessary explanations. Concision requires every word to serve a purpose, not every sentence to be short.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://wacclearinghouse.org\&sz=32)

WAC



The document repeatedly violates this distinction.

### **The prose has acquired a mannerism**

Throughout the document, the author uses constructions such as:

> Three things are unfinished.

> The edge is left with what no file states.

> Two more mechanisms serve the same end.

> What exists stays.

Taken individually, these sentences are unobjectionable. Taken together, they produce an affected terseness.

The writer appears to be attempting to sound plain rather than simply explaining the subject. White warns against precisely this kind of self-conscious style.

Name the objects. Describe their properties. Explain their relationships. There is no need to give ordinary engineering statements a literary cadence.

### **Paragraphs contain too many subjects**

Section 1 moves from formal correctness to evidence, active learning, statistics, differential testing, biological inspiration, search algorithms and project history.

Each subject deserves its own paragraph and a clear relationship to the preceding one.

The paragraph about *Physarum polycephalum*, for example, contains five computational mechanisms. It introduces them, identifies their origins and qualifies their empirical status, all within one paragraph.&#x20;

Pasted text(10).txt



The reader needs an explanation of what each mechanism accomplishes before being presented with the next.

White's concern would be the organization of the thought, not merely the length of the paragraph.

## **2. Orwell: words must correspond to things**

### **The vocabulary is unnecessarily abstract**

Orwell's principal concern was language that separates the reader from the thing being described. His instruction was to “let the meaning choose the word.”&#x20;

[image](https://www.google.com/s2/favicons?domain=https://www.orwellfoundation.com\&sz=32)

The Orwell Foundation



The document contains a peculiar form of abstraction. It avoids elaborate vocabulary but substitutes vague, ordinary words for precise ones.

| Word or expression | What it might mean                                        |
| ------------------ | --------------------------------------------------------- |
| Piece              | Function, component, implementation, task                 |
| Answer             | Return value, behavior, hypothesis, implementation        |
| Figure             | Measurement, count, proportion, performance metric        |
| Enter              | Discover, record, specify, implement                      |
| Stretch            | Execution interval, trace prefix, session segment         |
| Surface            | Interface, inventory, set of dependencies                 |
| Holds              | Records, contains, preserves, represents                  |
| Grows              | Acquires evidence, adds functionality, increases coverage |

These words are not inherently bad. They become bad when the reader must determine their meaning afresh in each sentence.

For instance:

> A piece built from documentation alone is a documented requirement.

The words obscure the distinction between a requirement and an implementation.

Write:

> A requirement derived from documentation cites that documentation as its source.

The sentence now refers to a definite object and makes a definite statement about it.

### **Metaphors have displaced their referents**

The central metaphor of growth is useful. It conveys the incremental construction of a runtime.

The metaphor of the edge is also useful. It denotes the point beyond which the runtime cannot yet execute or establish correctness.

But the document extends these metaphors too far:

> The edge is left with what no file states.

An edge cannot discover anything, and a file need not state everything it contains.

Write:

> Runtime observation reveals behavior that static analysis and documentation do not establish.

Orwell did not oppose metaphor. He opposed metaphor that performed the work of thought badly.

Keep the metaphors that illuminate the method. Remove those that require the reader to translate them back into engineering terms.

### **Passive constructions conceal responsibility**

Consider:

> Each piece of work runs at the earliest stage at which its inputs are fixed.

Who decides when the inputs are fixed? What operation is being performed? Is this a rule for compilation, implementation or project management?

The sentence conceals the actor and the action.

Where the document specifies a procedure, it should identify the system or person performing it. Where it specifies a property, it should identify the object possessing it.

This is particularly important in the rules and the work loop.

### **Assertions are stronger than their supporting explanations**

> Translation did not fail. Control did.

This is vigorous prose. It is also a sweeping conclusion.

The preceding evidence establishes that the project continued implementation work without advancing beyond its recordings. The sentence should state that finding rather than turn it into an epigram.

A better version:

> The project continued to implement and test the runtime for 320 sprints without extending the recorded execution. Its tests did not require further progress.

The facts are more compelling than the rhetorical conclusion.

## **3. What both writers would preserve**

Several passages are excellent.

> Entering a surface does not mean implementing it. The subject decides which parts get built.

The first sentence needs a more precise verb, but the distinction is clearly drawn.

> Keeping a result that should have been dropped is a defect in the judge. Dropping one that could have been kept only loses time.

This is good writing. It expresses an important asymmetry in two parallel sentences. Nothing needs to be added.

> The subject decides where M′ must learn next, and the reference decides what is true there.

This is the strongest explanatory sentence in the document. The metaphor is intelligible, the construction is balanced, and the sentence expresses the governing idea of the method.

> Passing the same checks again is regression testing, not progress.

This is direct, specific and memorable.

These passages work because the underlying thoughts are clear. Their brevity is a consequence of that clarity.

## **4. Organization of the document**

The document is burdened by its own history.

References to earlier papers, reviews, roadmap steps, sprint numbers and internal findings continually interrupt the explanation. Section 12 even lists its tasks in the order I, A, C, B, D, E, G, K, F, H, L, J.

That order may be intelligible to someone who has followed the project's development. It is needlessly difficult for a new reader.

The document should stand on its own. References should establish the source of an idea, not supply explanations missing from the text.

Section 11 is an appropriate place for the history and provenance of the method. The other sections should concentrate on explaining it.

The rules likewise should not require the reader to consult several earlier documents to understand their operation.

## **5. Editorial instructions for the revision**

- Introduce the subject before its history.
- Arrange explanations in the order in which the reader needs them.
- Use definite, specific and concrete language.
- Use technical terms when they are more precise than ordinary words.
- Give each term one meaning.
- Name the actor, the action and the object.
- Retain useful metaphors; remove strained ones.
- Explain mechanisms before stating their consequences.
- Remove unnecessary cross-references and repeated explanations.
- Avoid affected terseness, rhetorical conclusions and artificial literary cadence.
- Retain every detail necessary to understand or execute the method.

## **6. Conclusion**

The document does not need to become shorter. Parts of it need to become longer.

Its principal weakness is compression: the author knows considerably more than the sentences communicate. The reader is consequently required to reconstruct the thought behind the writing.

The appropriate standard is not whether the prose sounds like White or Orwell. It is whether it satisfies their principles.

**Write plainly, but not simplistically. Be economical with words, not with meaning.**

---

## Verification and disposition (2026-12-04)

The reviewer had no access to the repository. The repository facts both reviews depend on were checked before the
first round was applied (`docs/review-2026-12-03-method-porting-by-observation.md`, its verification table); the points
below were checked against the method document as reviewed and against the sources named.

### The verification review

| Point | Check | Result | Where applied |
|---|---|---|---|
| §2 the claim of indistinguishability exceeds the evidence | the reviewed §1 said "the method claims that G cannot tell M′ from M" | holds | §1.7 states conformance over the observations judged, under the applicable contracts and relations |
| §3 the judge needs a computational model | the reviewed §7 required one allowed execution but did not say how the judge finds it | holds | §7, the set of consistent reference states, its update, and the three cases of evidence |
| §4 "nothing contradicted" is no measure of verified execution | an unjudged execution contains nothing contradicted | holds | §1.5 and §9, the evidence, verified and execution frontiers |
| §4 rule 9 too broad | a documented and probed function keeps its system-level verdict past a recording's end | holds | rule 9 |
| §5 a moved measurement is not the objective; the baseline case | the reviewed plan's speed baseline could not move the speed it measured | holds | rule 13, the unit of work's six statements; "work budget" stated as the number of units allowed, since the project uses money words for money only |
| §6 prefixes and progress conditions | the reviewed formula quantified over traces without prefixes | holds | §1.2, the formula over finite prefixes; progress conditioned on the reference's scheduling and environment assumptions |
| §6 the three-property division is the method's own | Tretmans 1996 treats conformance and quiescence, not capability | holds | §1.2 says so |
| §6 a bound needs a fixed implementation, independent trials and a detector; a changed implementation needs a fresh sample | standard sampling argument; 0.99^299 = 0.0495 | holds | §1.3 |
| §6 held-out failures become regression tests and are replaced | the reviewed rule 5 forbade any feedback | holds | rule 5 |
| §6 bisection finds the earliest detectable contradiction, not its source | a wrong memory write precedes its visible effect | holds | §10 step 4 |
| §7 memory behind pointer arguments | the reviewed §6 recorded memory a call wrote, not memory it read | holds | §6, the per-argument recording contract |
| §7 mapped memory and `D3D11_MAP_WRITE_DISCARD` | Microsoft's `D3D11_MAP` reference: after a discard map the previous contents are undefined | holds | §6, only bytes written since the map compared |
| §7 a witness covers only its own scope | the reviewed §6 implied one witness covered all recordings | holds | §6, each witness's scope in the manifest |
| §8 hypothesis as a status, not evidence | the reviewed §1 listed it as a kind of evidence | holds | §1.3, three requirement statuses |
| §8 external time apart from clock responses | the reviewed environment included clock readings | holds | §1.2, the environment holds externally supplied time; clock readings are observations |
| §8 rule 5 at the application and product levels | the reviewed §8 gave those levels one input source each | holds | rule 5 and §8 |
| §8 memory and the checks' time as well as speed | the reviewed rule 8 named time only | holds | rule 8, time and memory, the checks' time included |
| §8 temporal correctness apart from speed | the reviewed §6 excluded semantic timing without saying clocks are still judged | holds | §6 |
| §8 the mixture plant and the handle-reuse plant | combinations can be legal; handle reuse is legal | holds | §7 and §12 increment 1: the mixture plant breaks a constraint the contract states; the reuse plant is a fault in the pairing |
| §8 the second game does not exercise every step | the reviewed §12 said it would meet a method "through every step once" | holds | §12, the second game tests transfer only |
| §8 the gates must change | the reviewed §12 said the gates were unchanged | holds | §12, the gates gain the checks of rules 3, 4, 11 and 13 |
| §9 five increments, each a whole application of the method | the reviewed plan's twelve lettered pieces in the order I, A, C, B, D, E, G, K, F, H, L, J | holds | §12, five increments |

### The editorial review

| Point | Result | Where applied |
|---|---|---|
| introduce the subject before its history | holds: the reviewed opening began with the documents the method came from | the opening paragraph says what w2m is and does; the sources moved to §11 |
| brevity at the expense of meaning | holds: "Enter the surfaces of section 5, with their status" required decoding | the loop's steps name the actor, the operation and the object |
| affected terseness | holds: "Three things are unfinished", "What exists stays" | removed; the passages explain instead |
| paragraphs with several subjects | holds: §1 ran from correctness to project history | §1 divided into seven subsections; each mechanism in §1.6 has its own paragraph |
| vague ordinary words: piece, answer, figure, enter, stretch, surface, holds, grows | holds | §3 gives each term one meaning: implementation, requirement, measurement, interval, inventory; the vague words removed |
| strained metaphors | holds: "the edge is left with what no file states" | the stop is defined in §1.5; §5 ends with what running the subject reveals |
| passive constructions hiding the actor | holds: "each piece of work runs at the earliest stage" | rules and loop name the developer, the recorder, the runtime, the translator or the judge |
| "Translation did not fail. Control did." | holds | §11.1 states the facts: 320 sprints, the changes made, the recordings never extended, the checks not requiring it |
| history interrupting the explanation; the lettered order of §12 | holds | findings moved from the rules to the table in §11.1; §12 is five numbered increments |
| passages to keep | kept: the subject and reference sentence, the invalidation asymmetry, the regression sentence | §1.5, rule 10, rule 13 |
