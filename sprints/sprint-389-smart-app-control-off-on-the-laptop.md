# Sprint 389 — Smart App Control off on the laptop, and the laptop's answers shown unchanged by it

```yaml
---
id: 389
status: active
phase: 6
pass_kind: functional
---
```

## scope

Smart App Control on the reference laptop (state 1, enforcement) refuses every new probe binary with exit 4551
(CodeIntegrity 3077), and refused stored runner binary 3a8a76e2 (Sprints 379, 381). Every waits-and-threads family
after Sprint 385, the display adapters 3 and 4, `thread_slots_race`, `specs/windows_exports.json` and the nested-wait
rows wait on new laptop runs. The user's direction of 2026-12-03: there is no Smart App Control answer coming; the answer
is SDD best practice. The Decision this card records: Smart App Control off on the laptop, because the project's rule is
that every probe runs on the laptop, Smart App Control admits no per-app exception, and signing the probes needs a paid
certificate, which is money; and its effect on the reference measured, not assumed. One concept: the reference laptop
admits the project's binaries, with its answers shown unchanged.

- **The user's words.** Recorded verbatim as a user Decision at this card's close: "There is no smart app control
  answer coming. The answer is signal driven development best practices." (chat, 2026-12-03). That moves the question
  off the closed list's "risk only the user can accept".
- **Before the switch.** The laptop's optional diagnostic data setting read into the job's `profile.txt`, since
  Microsoft's FAQ (BLACKBOARD 61) says Smart App Control cannot be turned back on without a reinstall when it is off;
  the card states which case the laptop is in.
- **The switch, by the supervisor.** On 2026-11-27 this session's permission check refused the supervisor's command to
  turn Smart App Control off (BLACKBOARD 61). That is a permission boundary, so the switch is made by the supervisor's
  own command in this session, through its permission prompt, never through a builder or another session. If it is
  refused again, the card closes partial on that fact. The switch: `VerifiedAndReputablePolicyState` under
  `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy` set to 0 (off), with the reboot or refresh Microsoft's page names; `citool.exe -lp` read before and after, and
  `profile.ps1`'s `code_integrity` field read in the job's profile, its state 0. Sources quoted with URL and date:
  Microsoft Learn's "Test your app with Smart App Control" and Microsoft Support's "What is Smart App Control".
  Recent Windows 11 25H2 updates allow turning it back on without a reset (evaluation mode excepted); the laptop's
  build and revision are read from its profile and named.
- **The reference unchanged.** One family whose laptop rows are stored and whose binary Smart App Control admitted
  before (for example `version` or `named_sync_objects`) run again on the laptop with Smart App Control off: its bodies
  byte for byte equal to the stored laptop run's, or every difference named and measured. Then the binaries Smart App
  Control refused before (Sprint 379's `system_info`, Sprint 376's `handler_trace.dll`, Sprint 372's pair) each run and
  are stored, so a refusal that persists shows.
- **Not here:** the waiting families themselves; they are the cards after this one.

## prerequisites

- 388 (closed)

## context_files

- `tools/windows_machine/profile.ps1` (`code_integrity`), `tools/windows_machine/run-job.ps1`, `crates/windows_machine/src/lib.rs`
  (`code_integrity`, `LAPTOP_PROFILE`), `tools/windows_machine/SETUP.md`.
- `sprints/sprint-379-version-and-system-info-as-the-laptop.md` (the refusals and the CodeIntegrity window's miss).
- `RUNBOOK-2026-12-03-w2m-r2.md` (working with the laptop).
- `WORKING_AGREEMENT.md` lines 137-266 and 301.

## signal contract

### Emits

- The `windows_machine` job's record events as every laptop job writes them (EXECUTION_STARTED, EXECUTION_COMPLETED).

### Invariants

- Every stored laptop row unchanged in the store; no committed family's contract changes; the gates' runs as held.

## artifact contract

### Files modified

- `tools/windows_machine/` (the switch's job), its Rust caller and tests, the new laptop runs under `store/probe-runs/`;
  file count recorded.

### Command exit codes

- the `windows_machine` job returns 0
- `scripts/gates.sh` returns 0
- `target/release/signal_report --check` returns 0 on the tree

## observation contract

- **Expected values:**
  - `citool.exe -lp` and the profile's `code_integrity` before (state 1) and after (state 0).
  - The rerun family's bodies against its stored laptop run, byte for byte or each difference named.
  - The refused probe's run exiting 0 with its rows.
- **Planted faults:**
  - (1) The profile's stored state edited back to 1 in the job's copy: the check that reads it names the run.

## done criteria

Smart App Control is off on the laptop, the laptop's answers for a stored family are shown unchanged, and a probe it
refused before now runs.

## notes

This card's commit also carries the two reviews' application (BLACKBOARD `## Surfaced for review`, 2026-12-04):
`docs/review-2026-12-03-method-and-theory-r2.md` committed with round 1 in `docs/superseded/`; the Decisions on Smart
App Control and the order after Sprint 388; `WORKING_AGREEMENT.md` 297's TSV rule and 325's account name; KIT_DIARY
#118.

## self-review checklist

- [x] Scope names one verifiable property: the laptop admits the project's binaries, its answers unchanged.
- [x] context_files cite the profile, the job, the refusals and the runbook.
- [x] Emits: the laptop job's record events.
- [x] Artifact contract gradable by command; file count recorded.
- [x] Observation contract: the state before and after, the rerun family, the refused binaries; a numbered plant.
- [x] One concept; the switch made by the supervisor in this session.

## result

(filled at the close)
