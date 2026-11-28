# SIGNAL_REPORT — Sprint 386 — The runtime word's waits measured by host request class (C2's measuring card)

Made by `signal_report 386` from 3 records under store/runs/ whose baseline names one of the sprint's 3 commits, or which those commits or the commit that holds this report added. The self-grade and the Rubber Duck observations are the BLACKBOARD tail entry's for Sprint 386.

## 1. Observed

### scope_confirmation

> The Decision "G3 met at Sprint 368, and the order after it" puts the 26 waits and threads of
> `docs/unserved-declared-imports-2026-11-27.md` first, then C2's measuring card. Sprint 385 served the APCs and the
> waitable timer from a stored laptop run; every other waits-and-threads family needs a new laptop probe run, and the
> Decision "What waits on the user's answer on Smart App Control" holds each of them on the user's answer. None of the
> 26 is reached by the reference (each "reference calls 0"), so no G3 run stops on one. So this card takes the next item
> of that order that waits on nothing: C2's measuring card, card M of
> `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` (347-362), which names "Sprint 369" for a card that
> never ran (Sprint 369 served the named sync objects). One concept: where the two-vCPU batch run waits on the runtime
> word, split by the host request class held when it waits.

### work_performed

- e927f7361 Sprint 386 card amendment: the measurement on the record as MEASUREMENT_RECORDED, the runtime word's metrics split by holder, not off the record as KIT_DIARY #115 warns
- d630d5221 Sprint 386 card amendment: the critical sections', SRW locks' and condition variables' holds of the runtime word timed on the same runs, as the order after G3 assigns to C2's measuring card
- 601fef1b2 Sprint 386 card: the runtime word's waits measured by host request class, C2's measuring card, taken while the waits-and-threads families wait on the Smart App Control answer

### signal_trace

```
w2m-vm-game-1795885886000000000: SESSION_INIT 1, EXECUTION_STARTED 1, MEASUREMENT_RECORDED 71, EXECUTION_COMPLETED 1, COMPARISON_COMPLETED 1, SESSION_COMPLETED 1; producers failed 0; not finalised 0
  t=  189.603  w2m_vm_game -> SESSION_INIT (contract_version=0.14, harness_version=0.1.0, profile=w2m-vm, purpose=application, vocab_version=0.14)
  t=  189.603  w2m_vm_game -> EXECUTION_STARTED (execution_id=frontier-643a6283510c-1795886072047169000, initial_state_sha256=sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4..., injected_inputs_sha256=sha256:e3b0c44298fc1c149afbf4c8996
  t=  189.603  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.603  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.603  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.606  w2m_vm_game -> EXECUTION_COMPLETED (elapsed_seconds=189.196, execution_id=frontier-643a6283510c-1795886072047169000, exit_code=None, exit_status=killed, guest_line_count=0, guest_trace=False, trace_sha256=sha256:e3b0c442
  t=  190.133  call_compare -> COMPARISON_COMPLETED (comparison_id=cmp-set-frontier-643a6283510c-1795886072047169000, contract_id=windows.game.calls, contract_version=0.2.0, first_divergence=None, reference_ref=game-run-38216081440 + g
  t=  190.133  call_compare -> SESSION_COMPLETED (accepted_count=0, discrepancy_count=0, elapsed_seconds=189.365, outcome=completed)
  ... MEASUREMENT_RECORDED 68 more
w2m-vm-game-1795886091000000000: SESSION_INIT 1, EXECUTION_STARTED 1, MEASUREMENT_RECORDED 67, EXECUTION_COMPLETED 1, COMPARISON_COMPLETED 1, SESSION_COMPLETED 1; producers failed 0; not finalised 0
  t=  189.091  w2m_vm_game -> SESSION_INIT (contract_version=0.14, harness_version=0.1.0, profile=w2m-vm, purpose=application, vocab_version=0.14)
  t=  189.091  w2m_vm_game -> EXECUTION_STARTED (execution_id=frontier-643a6283510c-1795886275454410000, initial_state_sha256=sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4..., injected_inputs_sha256=sha256:e3b0c44298fc1c149afbf4c8996
  t=  189.091  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.091  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.091  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.093  w2m_vm_game -> EXECUTION_COMPLETED (elapsed_seconds=189.048, execution_id=frontier-643a6283510c-1795886275454410000, exit_code=None, exit_status=killed, guest_line_count=0, guest_trace=False, trace_sha256=sha256:e3b0c442
  t=  189.255  call_compare -> COMPARISON_COMPLETED (comparison_id=cmp-set-frontier-643a6283510c-1795886275454410000, contract_id=windows.game.calls, contract_version=0.2.0, first_divergence=None, reference_ref=game-run-38216081440 + g
  t=  189.255  call_compare -> SESSION_COMPLETED (accepted_count=0, discrepancy_count=0, elapsed_seconds=189.205, outcome=completed)
  ... MEASUREMENT_RECORDED 64 more
w2m-vm-game-1795886280000000000: SESSION_INIT 1, EXECUTION_STARTED 1, MEASUREMENT_RECORDED 71, EXECUTION_COMPLETED 1, COMPARISON_COMPLETED 1, SESSION_COMPLETED 1; producers failed 0; not finalised 0
  t=  189.054  w2m_vm_game -> SESSION_INIT (contract_version=0.14, harness_version=0.1.0, profile=w2m-vm, purpose=application, vocab_version=0.14)
  t=  189.054  w2m_vm_game -> EXECUTION_STARTED (execution_id=frontier-643a6283510c-1795886464963133000, initial_state_sha256=sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4..., injected_inputs_sha256=sha256:e3b0c44298fc1c149afbf4c8996
  t=  189.054  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.054  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.054  w2m_vm_game -> MEASUREMENT_RECORDED (application_profile_id=hail-to-the-rainbow-643a6283510c, artifact_state=cold, backend=managed_vm, destination_profile_id=w2m-vm, holder=None, lock=None, measurement_id=frontier-643a62
  t=  189.056  w2m_vm_game -> EXECUTION_COMPLETED (elapsed_seconds=189.011, execution_id=frontier-643a6283510c-1795886464963133000, exit_code=None, exit_status=killed, guest_line_count=0, guest_trace=False, trace_sha256=sha256:e3b0c442
  t=  189.217  call_compare -> COMPARISON_COMPLETED (comparison_id=cmp-set-frontier-643a6283510c-1795886464963133000, contract_id=windows.game.calls, contract_version=0.2.0, first_divergence=None, reference_ref=game-run-38216081440 + g
  t=  189.217  call_compare -> SESSION_COMPLETED (accepted_count=0, discrepancy_count=0, elapsed_seconds=189.167, outcome=completed)
  ... MEASUREMENT_RECORDED 68 more
```

### signal_trace_tags

- `COMPARISON_COMPLETED`
- `EXECUTION_COMPLETED`
- `EXECUTION_STARTED`
- `MEASUREMENT_RECORDED`
- `SESSION_COMPLETED`
- `SESSION_INIT`

## 2. Expected

> - `MEASUREMENT_RECORDED` (amended at grading, reviewer-4's sixty-fifth review, Medium 1; KIT_DIARY #115: a step's
>   measurement off the record), on each measuring run's record through `measurement_line_on` with `vcpus` 2, as
>   Sprints 356 and 358 did: the vocabulary's own metrics (0.14) `runtime_word_takings`, `runtime_word_hold_ns_p50`,
>   `_p99`, `runtime_word_wait_ns_p50`, `_p99`, split by `holder` (`service`, `host_request`, `compile_install`,
>   `turn_start`, `spin`), and `lock_*` for `GuestLock`. The finer split, by host request class and by service, goes in
>   `variant` if its note admits a class's name; if not, it is a typed vocabulary proposal (0.15) ratified in this card,
>   or a Decision that keeps the class split in the card's text with the totals on the record, its grounds named. The
>   Signal Report's round trip checks that the tag fired.

## 3. Delta

### emits_check

- `MEASUREMENT_RECORDED`: fired 209 times
- fired, not named in Emits: `COMPARISON_COMPLETED` (3), `EXECUTION_COMPLETED` (3), `EXECUTION_STARTED` (3), `SESSION_COMPLETED` (3), `SESSION_INIT` (3)

## 4. Hypothesis

See the BLACKBOARD tail entry for Sprint 386: its Rubber Duck Pass and close.
