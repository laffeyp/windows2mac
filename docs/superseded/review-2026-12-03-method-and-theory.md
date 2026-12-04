# Review — the method w2m is built by, and whether it reaches the goal

Date: 2026-12-03. Status: review. Scope: the method and the theory by which w2m is built — what they are, whether they
are written down, and whether they carry to the goal of the game playing on the Mac. This is a standalone review: it
assumes no prior reading. It proposes no code and gates nothing.

## The goal

One Windows game — Hail to the Rainbow (Steam app 1699230) — running on this Apple-silicon Mac, unmodified, at playable
speed, obtained and launched from the Mac command line with no Windows installation. The first milestone that proves the
premise is a single drawn frame: the game putting a picture on the screen through Metal. Play follows, then the
command-line product.

## The method

The method is a loop. The unmodified game is run inside the layer until it stops — at an x86 instruction the translator
cannot yet handle, a Windows function the runtime does not yet implement, an argument shape no reference covers, or a
result that disagrees with a recorded run of the same game on real Windows. The missing or wrong piece is built. It is
checked. The game is run again, and it stops later than it did before. Repeat.

This is the whole outer loop of the project. It is not a plan drawn up in advance and then executed; it is the running
game itself that says what to build next, and in what order, because it stops at the first thing it needs. The game is
the specification, read one stop at a time.

Three things make the loop trustworthy rather than merely forward-moving:

- **Windows is the judge, at three grains.** Every x86 instruction class is checked case by case against results
  recorded on a real Intel CPU. Every family of Windows functions is checked row by row against small probe programs run
  on a reference Windows laptop. The game's own stream of calls is checked against recordings of the same game running
  on Windows. A piece is accepted only when it agrees with Windows; a disagreement is a defect to fix, not a result to
  keep. A check is trusted only once a deliberately planted fault has been shown to make it fail.

- **The program reports on itself; a person does not describe it.** Every run leaves a structured, machine-readable
  record — what was called, with what arguments, what came back, in what order — and the build reads that record, not a
  human account of what seemed to happen. Natural language is where fidelity dies in this kind of work: "it hangs
  sometimes" is useless next to a trace showing which thread waited on which object. The record is the source of truth,
  and the build is driven off it.

- **Work advances in small, single-concept steps, each with one check.** Each step builds one thing, states the one
  observation that decides whether it is right, and closes only when that observation holds. Decisions the project, its
  own practice, or a named outside source already settle are made and written down with their grounds; only genuinely
  open choices go to the owner.

The order the loop currently follows is a fixed sequence of steps toward the first frame: redesign the host, split the
runtime's locks so several virtual CPUs run at once, translate the game's main library ahead of time, run on several
vCPUs, open the window, bring up the Direct3D-to-Metal path, draw the first frame, then play. Each step names the single
figure it moves and the check that measures it.

## The theory under it

Two ideas hold the method up.

**Correctness is a relation over what the program can observe, not sameness of internals.** The Mac uses different
registers, different kernel objects, a different scheduler, a different GPU. None of that has to match. What must match
is what the Windows program can *see*: its return values, error codes, memory effects, faults, the order of effects
other threads observe, its clock readings, its callbacks. Each kind of effect is checked against the relation that
actually governs it — exact bits where Windows defines an exact result, an allowed *set* of outcomes where Windows
permits several, a required ordering where Windows fixes an order but not a schedule, a numerical envelope for graphics,
a progress obligation for a wait that must eventually complete. A single recorded Windows run is therefore a *witness* —
one legal behavior — not the only acceptable one. This is the right notion of correctness for a port, because it is
exactly as strict as Windows is and no stricter, and it is what lets the Mac implement a function any way it likes so
long as the game cannot tell.

**Do each piece of work as early as the inputs allow, and compile away the rest.** Fix the game, fix this Mac, fix the
stable facts of the installation, and a great deal of what a general Windows emulator would decide at run time becomes
constant and can be done once, ahead of time. Known code is translated before the game runs; stable lookups collapse to
constants; a graphics pipeline known in advance is prepared in advance. Only what genuinely depends on live input —
actual keystrokes, mutable state, network replies, code discovered during execution — stays dynamic. This is why the
approach is a *compiler* for one game on one machine, not a general-purpose virtual machine.

## Is it documented?

Yes, though spread across a few places rather than stated as one thing. The correctness-as-observable-relation theory
and the earliest-valid-stage principle are in the founding research direction. The loop, the three judges, and the
order of work are in the roadmap and enacted in every sprint card and in the gates. The working discipline — program
reports on itself, small single-concept steps, decisions recorded with grounds — is the project's Signal-Driven
Development practice. What was *not* written down in one place before this review is the plain statement of the loop as
the method: that the running game drives the order of the build, and that Windows at three grains is the sole arbiter of
correct. This review states it.

## Where the project stands

The game runs, in batch, call for call to the point its Windows reference run stopped: on one virtual CPU its ~10,500
Windows calls match the reference's, row for row. Nearly every x86 instruction class and every Windows function family
in use conform to Windows. The game's main library is translated ahead of time into a cache the host installs. Work is
now on running several virtual CPUs at once, the step before opening the window.

There is no window, no graphics, and no sound yet. The first frame — the milestone that turns "runs correctly without a
picture" into "shows the game" — has not been reached. It is a few steps out.

## Does the method reach the goal?

The verification half is strong, and it is the real asset. Because the judge is Windows itself and not some proxy like
"the program didn't crash" or "more code ran," a piece that passes is correct in a strong and checkable sense — which is
why the game already runs call-for-call to its reference stop. The method reaches the frame and then play *by
construction*: each remaining step builds a named thing the game needs and accepts it only when it matches Windows. If
every step closes on its check, the game plays. Nothing exotic is required for that to be true.

Three risks sit between the method and a game you can actually play, and they are real:

- **Checked on recorded runs, played on new paths.** The game is certified against the inputs that have been recorded
  from Windows. Play goes places no recording went — a menu nobody opened, a level nobody reached — and there the
  implementation meets inputs it was never checked on. Its correctness on those paths is a hypothesis until exercised
  against Windows. The guard is to record more of the game on Windows and to test against generated and held-out inputs,
  not only the game's own; that breadth is not built yet.

- **The judge runs out where the recording ends.** Past the end of a recorded Windows run there is no value to compare
  against, and the method can only fall back to "did it keep making progress" — the very weakness it otherwise avoids.
  Live play runs past every recording eventually. More and longer recordings push this boundary out but do not remove
  it.

- **The hard pieces are specified but unbuilt.** The window, the Direct3D-to-Metal graphics path, the first frame, and
  the Steam session are the steps with the least Windows-reference coverage so far and the most new ground. They are
  planned but not begun, and the frame is the one that proves the whole premise.

The verdict: the method and the theory are coherent, and the discipline is strong enough that any piece which passes can
be trusted. Whether the game *actually plays* turns on two things, both already visible: closing the gap between what is
certified on recorded runs and what play will exercise, and building the graphics path to the first frame and beyond.
The project is on course to that frame and has not yet reached it. Everything before it — a Windows game executing
correctly, call for call, under a Mac-native layer that answers to Windows at every step — is done and holding.
