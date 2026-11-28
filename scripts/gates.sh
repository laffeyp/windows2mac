#!/bin/sh
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
# Copyright (C) 2026 Peter Laffey
# Every gate in WORKING_AGREEMENT.md, in order; exits non-zero at the first failure (set -e).
# Added Sprint 028 after two closes recorded passing gates that had failed: a gate piped
# through tail (Sprint 026) and gates chained with ';' before a commit (Sprint 028).
#
# Usage: scripts/gates.sh [--all]. By default (Sprint 168; user 2026-10-28: "must use established methods to run tests
# closer to code, not all tests all the time") the gates the change since origin/main reaches, committed or not,
# new files included: the Rust tests by the crate graph (cargo-nextest's rdeps(), nexte.st filterset reference), the
# substrate samples and the Python gates by the paths they read, and the records checks over the new records. A change
# the selection cannot map runs those gates whole. --all runs every gate over everything.
set -eu
cd "$(dirname "$0")/.."
gates_start=$(date +%s)
# the tree this run tests, read at its start: the sprint (the newest card with `status: active`), HEAD, and the sha256
# of `git diff HEAD` (Sprint 184; reviewer-2's Medium 3 of its review of 178-181)
gates_sprint=$(grep -l '^status: active$' sprints/sprint-*.md | sort | tail -1 | sed -E 's|.*/sprint-([0-9]{3})-.*|\1|')
# one sprint at a time: with two cards active the run is booked to the newer (reviewer-3's High 1 of its review of
# Sprint 210, when card 211 was active beside 210)
if [ "$(grep -l '^status: active$' sprints/sprint-*.md | wc -l)" -gt 1 ]; then
  echo "gates: more than one card has status: active: $(grep -l '^status: active$' sprints/sprint-*.md | tr '\n' ' ')"
  exit 1
fi
gates_head=$(git rev-parse HEAD)
gates_diff=$(git diff HEAD | shasum -a 256 | cut -c1-64)
# and the trees this run tests (Sprint 187; reviewer-2's Medium 2 of its review of 182-184: the line's HEAD and diff were
# written and never read): the work tree staged into a temporary index, `store/gates/` left out (the pass line lands
# there after the run), and each directory's tree id, which `signal_report --check` compares with the sprint's work
# commit
# (Sprint 192, reviewer-2's Medium 3 of its review of 185-189: the six directories left out Cargo.toml, Cargo.lock,
# rust-toolchain.toml, .cargo/, specs/, signals/, schemas/ and harness/; the run now keeps one tree, the whole work tree
# less the bookkeeping paths a close commit may change, and the session's own .claude/)
# (Sprint 195: the step is scripts/gated-tree.sh, shared with signal_report's test, and keeps design_check's documents)
gates_trees="root=$(sh scripts/gated-tree.sh)"
# rustup installs cargo in ~/.cargo/bin, which a non-login shell may not have on its PATH (Sprint 126: the gates failed
# with "cargo: command not found")
[ -d "$HOME/.cargo/bin" ] && PATH="$HOME/.cargo/bin:$PATH"
all=0
plan=0
[ "${1:-}" = "--all" ] && all=1
[ "${1:-}" = "--plan" ] && plan=1

# the change: every path that differs from the sprint's base, and every new file (.claude/ is the session's, never
# committed). The base is the previous sprint's close, scripts/gates-base.sh (Sprint 273; reviewer-3's High 1 at 272,
# KIT_DIARY #111: the merge base with origin/main was the pushed work commit itself, and the passes of 267 to 272
# selected from the uncommitted bookkeeping alone)
base=$(sh scripts/gates-base.sh)
changed=$({ git diff --name-only "$base"; git ls-files --others --exclude-standard; } | grep -v '^\.claude/' | sort -u)
# GATES_CHANGED, newline-separated paths, stands in for the change: the selection's plants set it (Sprint 171)
[ -n "${GATES_CHANGED:-}" ] && changed=$GATES_CHANGED
# touched PATTERN [EXCEPT]: some changed path matches PATTERN and not EXCEPT
touched() { printf '%s\n' "$changed" | grep -E "$1" | grep -Ev "${2:-^$}" | grep -q .; }
said() { echo "gates: $*"; }
# each step timed (Sprint 334; Deferred (Sprint 332), "The gates' time not spent in `codesign -d`": about 50 minutes of
# Sprint 332's run the log did not place): `timed NAME COMMAND...` prints "step NAME started", runs the command, and at
# its end prints the step's seconds and keeps them, one row a step in store/gates/steps.tsv (the run's UTC start, the
# sprint, the step, its seconds). A stage of several commands is a function run through it, so its end is stamped by
# the same call that started it. A command that fails stops the gates (`set -e`) with its start the last step printed
# and no row. At the end the run's seconds no step holds are printed and kept as the row `unplaced`.
gates_started=$(date -u -r "$gates_start" +%Y-%m-%dT%H:%M:%SZ)
steps_seconds=0
timed() {
  step_name=$1
  shift
  step_start=$(date +%s)
  said "step $step_name started"
  "$@"
  step_seconds=$(( $(date +%s) - step_start ))
  steps_seconds=$(( steps_seconds + step_seconds ))
  said "step $step_name $step_seconds s"
  printf '%s\tsprint %s\t%s\t%s\n' "$gates_started" "$gates_sprint" "$step_name" "$step_seconds" >> store/gates/steps.tsv
}
# a change to the gates themselves runs every stage, so no stage it changed is skipped (Sprint 198; reviewer-2's Low 2
# of its review of 193-196)
touched '^scripts/(gates|gated-tree|gates-base)\.sh$' && all=1
[ $all = 1 ] && said "--all: every gate" || said "the change since $(git rev-parse --short "$base") ($(git log -1 --format=%s "$base" | cut -c1-60)): $(printf '%s\n' "$changed" | grep -c .) paths"

# the selection, decided before any gate runs, so `--plan` prints it and stops (Sprint 171)
crates=$(printf '%s\n' "$changed" | sed -n 's|^crates/\([^/]*\)/.*|\1|p' | sort -u)
# the store paths only one crate's tests read run that crate's dependants, not every test (Sprint 200: every sprint
# changes one of them, and each made the gates run all): store/gates/ is signal_report's, store/batch_run/ and
# store/family_runs/ w2m_vm's
touched '^store/gates/' && crates=$(printf '%s\nsignal_report\n' "$crates" | grep . | sort -u)
touched '^store/(batch_run|family_runs)/' && crates=$(printf '%s\nw2m_vm\n' "$crates" | grep . | sort -u)
rust=none
if [ $all = 1 ]; then
  rust=all; why="--all"
elif touched '^(Cargo\.(toml|lock)|\.cargo/|\.config/|rust-toolchain\.toml|scripts/sign_and_run\.sh|corpus/|signals/|harness/|probes/|specs/|tools/|tests/data/|store/|build\.rs)' '^store/(runs|gates|batch_run|family_runs)/'; then
  # the cargo runner, the toolchain and corpus/ (read by crates/pe_image/tests/llvm_objdump.rs 266) are inputs of every
  # test binary (Sprint 171; reviewer-2's Medium 1: Sprint 168 changed the runner and ran no Rust test); and from Sprint
  # 384 .config/, whose nextest.toml nextest reads for every test binary it runs (reviewer-4's sixty-first review)
  rust=all; why="an input outside one crate changed"
# a document three tests read from the repository's root (Sprint 323): a change to it alone runs the list in
# `scripts/tree-tests.txt`, which holds them, through `scripts/test-filter.sh` with no crate named
elif [ -n "$crates" ] || touched '^(docs/|BLACKBOARD\.md$)'; then
  rust=crates
fi
# the untracked inputs under build/ (the Windows results the case runner judges against; the Python words fixture until
# Sprint 238) against their committed manifest: a new download is a change no git path shows (Sprint 171; reviewer-2's Medium 2)
if [ $rust != all ] && [ -d build/probe-runs ]; then
  stale=$(shasum -a 256 -c store/case_runner/build-inputs.sha256 2>/dev/null | grep -v ': OK$' | head -1 || true)
  extra=$(ls build/probe-runs/*/result-1.bin build/case_runner/* 2>/dev/null | while read -r f; do grep -q "  $f\$" store/case_runner/build-inputs.sha256 || echo "$f"; done | head -1)
  if [ -n "$stale$extra" ]; then
    rust=all; why="a build/ input differs from store/case_runner/build-inputs.sha256: ${stale:-$extra new}"
  fi
fi
samples=0
if [ $all = 1 ] || touched '^(crates/(events|vocabulary_generator|vocabulary_samples|session_events)/|harness/|signals/|substrate\.commit)'; then
  samples=1
fi
# the new records, replayed and checked below
records=$(printf '%s\n' "$changed" | sed -n 's|^\(store/runs/[^/]*\)/.*|\1|p' | sort -u)
# no Python runs in the gates (BLACKBOARD Decision 2026-10-29, "No Python runs"): the frozen Python is a reference read
# as stored files, never executed; the pass line keeps its python=0 column, which `signal_report --check` reads
python=0
case $rust in
  all) said "Rust tests: all ($why)" ;;
  # shellcheck disable=SC2086
  crates) said "Rust tests: $(scripts/test-filter.sh $crates)" ;;
  none) said "Rust tests: none (no crate changed)" ;;
esac
[ $samples = 1 ] && said "substrate samples and their plants" || said "substrate samples: not run (no vocabulary, harness or event crate changed)"
said "Python gates: none (a Rust project)"
said "records: $(printf '%s\n' "$records" | grep -c .) new"
[ $plan = 1 ] && exit 0

# substrate is the clone ./substrate at substrate.commit (user 2026-10-10; review 2026-10-10 D1):
# CI clones that commit, so a local run judged on another kernel would not be the run CI repeats.
pin=$(cat substrate.commit)
head=$(git -C substrate rev-parse HEAD)
[ "$head" = "$pin" ] || { echo "gates: ./substrate is at $head, substrate.commit pins $pin"; exit 1; }
[ -z "$(git -C substrate status --porcelain -- src pyproject.toml)" ] || { echo "gates: ./substrate has uncommitted kernel changes"; exit 1; }
# every probe compiles against Windows headers (mingw-w64) before a runner sees it (Sprint 044: two
# runner rounds lost to compile errors); skipped where the headers are absent (CI's Ubuntu). The Windows
# SDK's rpcndr.h defines small and hyper, mingw's does not: defined here too (Sprint 046, two rounds lost). The
# runner's clang targets MSVC, where MS extensions (__try) are on; mingw's excpt.h declares __C_specific_handler
# dllimport, the SDK's does not (Sprint 053: a probe defines its own)
win=/opt/homebrew/opt/mingw-w64/toolchain-x86_64/x86_64-w64-mingw32/include
if [ -d "$win" ] && { [ $all = 1 ] || touched '^probes/.*\.(c|h)$'; }; then
  windows_probes_compile() {
  for c in $(grep -l "include <windows.h>" probes/*/*.c); do
    clang --target=x86_64-w64-mingw32 -fms-extensions -fsyntax-only -Wall -Werror -Wno-unknown-attributes -Wno-inconsistent-dllimport -Dsmall=char -Dhyper=__int64 -isystem "$win" "$c" \
      || { echo "gates: $c does not compile for Windows"; exit 1; }
  done
  }
  timed windows-probes-compile windows_probes_compile
fi
# the Rust workspace (Sprint 125; docs/rust-port-plan-2026-10-21.md set-up): format, lints as errors, tests, and a
# release build, then the session check under substrate: a Rust binary's events on a record, replayed
timed cargo-fmt cargo fmt --check
timed cargo-clippy cargo clippy --all-targets -- -D warnings -D clippy::collection_is_never_read  # a gathered list never read (Sprint 235)
# the workspace type-checked as CI's Linux builds it, where the Mac-only modules (lib.rs's `cfg`s) are absent (Sprint
# 211: CI run 40936387557 failed to compile record.rs, which named the Mac-only `run` module, after these gates passed)
linux_check() {
CARGO_TARGET_DIR=build/target-linux cargo check -q --target x86_64-unknown-linux-gnu --workspace --all-targets
}
timed linux-check linux_check
# the case runner (crates/w2m_vm/tests/case_runner.rs) fails rather than skips when its inputs are missing: the
# downloaded Windows results (build/probe-runs) and the Python words fixture (build/case_runner) (Sprint 149; the
# review of link 3 found it could pass having judged nothing). CI, on Linux, does not compile it.
# the batch run on the Rust host to its first stop, and each tests/data guest's stop (Sprint 186; reviewer-2's High 1
# of its review of 182-184): `w2m-vm` built and run, its stops written under build/batch_run/, which
# crates/w2m_vm/tests/batch_run.rs holds to store/batch_run/first-stop-2026-10-28.tsv; the game is the batch run's
# depot, ~/w2m-depots/hail-to-the-rainbow
if [ $rust != none ]; then
  # call_compare, the harness's second Producer, judges the game's calls against Windows (Sprint 217)
  timed runner-binaries-build cargo build --release --quiet --bin w2m-vm --bin check_records --bin call_compare
  batch_run() {
  mkdir -p build/batch_run
  rm -f build/batch_run/first-stop.tsv build/batch_run/guests.tsv build/batch_run/whole-blocks.tsv
  # with the exit ledger crates/w2m_vm/tests/exit_ledger.rs holds to the frozen host's (Sprint 206)
  mkdir -p build/exit_ledger
  rm -f build/exit_ledger/rust.tsv build/exit_ledger/rust.tsv.*
  # the game under harness/w2m-vm-game.toml, its execution record at build/batch_run/record-<ns>, which
  # crates/w2m_vm/tests/batch_record.rs holds and check_records and substrate's replay read (Sprint 210); the suffix
  # dates the record, without which check_records reports a violation and exits 0
  rm -rf build/batch_run/record-*
  record=build/batch_run/record-$(date +%s)000000000
  scripts/batch-run-record.sh "$record" > /dev/null  # the machine's state in its baseline (Sprint 240)
  }
  timed batch-run batch_run
  batch_run_records_check() {
  target/release/check_records --since 2026-10-17 --show 3 "$record" > /dev/null || { echo "gates: the batch run's record breaks a rule"; target/release/check_records --since 2026-10-17 --show 3 "$record"; exit 1; }
  }
  timed batch-run-records-check batch_run_records_check
  batch_run_replay() {
  uv run substrate replay "$record" --level 2 > /dev/null
  }
  timed batch-run-replay batch_run_replay
  # the game on two vCPUs beside it (Sprint 368; census G3), on the wall clock, through `scripts/batch-run-record.sh
  # --vcpus 2`: its stop and calls build/batch_run/first-stop-2-vcpus.*, which crates/w2m_vm/tests/batch_run.rs and
  # crates/call_compare/tests/call_compare.rs hold (the stop at the reference's row, call_compare's verdict with no value
  # divergence), and its record build/batch_run/record-2-vcpus-<ns>, which crates/w2m_vm/tests/batch_record.rs holds and
  # check_records and substrate's replay read, as the one-vCPU run's
  batch_run_two_vcpus() {
  record_two_vcpus=build/batch_run/record-2-vcpus-$(date +%s)000000000
  scripts/batch-run-record.sh "$record_two_vcpus" --vcpus 2 > /dev/null
  }
  timed batch-run-two-vcpus batch_run_two_vcpus
  batch_run_two_vcpus_records_check() {
  target/release/check_records --since 2026-10-17 --show 3 "$record_two_vcpus" > /dev/null || { echo "gates: the two-vCPU batch run's record breaks a rule"; target/release/check_records --since 2026-10-17 --show 3 "$record_two_vcpus"; exit 1; }
  }
  timed batch-run-two-vcpus-records-check batch_run_two_vcpus_records_check
  batch_run_two_vcpus_replay() {
  uv run substrate replay "$record_two_vcpus" --level 2 > /dev/null
  }
  timed batch-run-two-vcpus-replay batch_run_two_vcpus_replay
  guests() {
  for p in tests/data/timed_waits/*.exe; do
    n=$(basename "$p" .exe)
    # w2m-vm writes the guest's stop by name (Sprint 191); a guest that fails before its run leaves none, and its
    # stderr, kept beside it, names why
    rm -f "build/batch_run/guest-$n.stop"
    echo '{}' | ./scripts/sign_and_run.sh target/release/w2m-vm "$p" --output "build/batch_run/guest-$n.txt" \
      --stop "build/batch_run/guest-$n.stop" > /dev/null 2> "build/batch_run/guest-$n.stderr" || true
    printf '%s\t%s\n' "$n" "$(cat "build/batch_run/guest-$n.stop" 2>/dev/null)" >> build/batch_run/guests.tsv
  done
  }
  timed guests guests
  # twoproc on the instruction clock, the machine clock's run-level judge, as tests/test_timed_waits.py 152 runs it
  # (Sprint 199; reviewer-2's High 1 of its review of 196-198)
  twoproc_instruction_clock_guest() {
  rm -f build/batch_run/guest-twoproc-ic.stop
  echo '{}' | ./scripts/sign_and_run.sh target/release/w2m-vm tests/data/timed_waits/twoproc.exe \
    --output build/batch_run/guest-twoproc-ic.txt --stop build/batch_run/guest-twoproc-ic.stop --instruction-clock \
    > /dev/null 2> build/batch_run/guest-twoproc-ic.stderr || true
  printf '%s\t%s\n' twoproc-ic "$(cat build/batch_run/guest-twoproc-ic.stop 2>/dev/null)" >> build/batch_run/guests.tsv
  }
  timed twoproc-instruction-clock-guest twoproc_instruction_clock_guest
  # the module families on the Rust host (Sprint 196; census row 6): each runner binary a contract's evidence names,
  # run as probe.exe, its printed rows and stop under build/family_runs/, which crates/w2m_vm/tests/family_runs.rs
  # holds to its contract version's rows or to store/family_runs/sweep-held-2026-10-29.tsv. From Sprint 221 every run
  # the family index judged, 273 in 68 families, from the lookup store/family_runs/known-2026-10-29.tsv: the binary,
  # its beside DLL (name:sha256), an instruction budget so a hang ends by count; from Sprint 231 the family's start
  # options, the lookup's JSON object, as --start (`read -r` keeps the block's backslashes). From Sprint 351 (census
  # G2; reviewer-4's twentieth review, High 1) every run again on two vCPUs, `w2m-vm --vcpus 2`, its rows, stop and
  # stderr beside the one-vCPU run's as <family>-<run>-two-vcpus.*, which family_runs.rs holds to the one-vCPU run's
  # rows or held entry, or by name to the host's refusal of a child process until 4f (a family's start on the
  # instruction clock runs on the wall clock on two vCPUs from Sprint 360)
  # (store/family_runs/two-vcpus-refused-2026-11-26.tsv): `family_runs VCPUS SUFFIX`, the one-vCPU step first, as
  # before, and it alone clears the directory
  family_runs() {
  vcpus=$1
  suffix=$2
  if [ "$vcpus" = 1 ]; then
    rm -rf build/family_runs
    mkdir -p build/family_runs
  fi
  tab=$(printf '\t')
  grep -v '^#' store/family_runs/known-2026-10-29.tsv | while IFS=$tab read -r c run b _contract beside _imports options _rule; do
    set --
    if [ "$beside" != "-" ] && [ "${beside#*:}" != "$beside" ]; then
      set -- --beside "${beside%%:*}" "store/binaries/${beside#*:}.dll"
    fi
    [ "$options" = "-" ] || set -- "$@" --start "$options"
    [ "$vcpus" = 1 ] || set -- "$@" --vcpus "$vcpus"
    echo '{}' | ./scripts/sign_and_run.sh target/release/w2m-vm "store/binaries/$b.exe" \
      --output "build/family_runs/$c-$run$suffix.txt" --stop "build/family_runs/$c-$run$suffix.stop" "$@" \
      --max-steps 20000000000 > /dev/null 2> "build/family_runs/$c-$run$suffix.stderr" || true
  done
  }
  timed family-runs family_runs 1 ''
  timed family-runs-two-vcpus family_runs 2 -two-vcpus
fi
if [ $rust = all ]; then
  # a process a test, so the case runner's two passes run side by side (Sprint 200: 347 s under `cargo test`, its two
  # passes taking turns behind one VM a process; 188 s under nextest, measured 2026-10-28), then the doc tests nextest
  # does not run
  nextest() {
  W2M_REQUIRE_CASE_RUNS=1 cargo nextest run --cargo-quiet --status-level fail
  }
  timed nextest nextest
  timed doc-tests cargo test --quiet --doc
elif [ $rust = crates ]; then
  # the changed crates' dependents and the tests that read beyond their crate (Sprint 322), one place for both
  nextest() {
  # shellcheck disable=SC2086
  filter=$(scripts/test-filter.sh $crates)
  W2M_REQUIRE_CASE_RUNS=1 cargo nextest run --cargo-quiet --status-level fail -E "$filter"
  }
  timed nextest nextest
  doc_tests() {
  docs=$(for c in $crates; do [ -f "crates/$c/src/lib.rs" ] && printf -- '-p %s ' "$c"; done; true)
  # nextest does not run doc tests (a compile_fail doc test holds Vcpu to !Send, Sprint 157)
  if [ -n "$docs" ]; then cargo test --quiet --doc $docs; fi
  }
  timed doc-tests doc_tests
fi
# the timing stage (Sprint 224; reviewer-3's Medium 2 of its review at Sprint 222's close): the exit time, a wall-clock
# bound ignored in the correctness run above, measured after it with the machine's one-minute load average; the figure,
# the load and the outcome kept in store/gates/timing.tsv. Three outcomes, kept apart (reviewer-3's Low 1 of its review
# at Sprint 224): passed; over-bound, a figure over the bound, which stops the gates only on a quiet machine, a load
# under 6, the performance cores of this Mac (6 of 18), and under load is reported; no-figure, the test did not run to
# its figure (a build failure, hv_vm_create refused), which stops the gates at any load.
if [ $rust != none ]; then
  timing_stage() {
  load=$(sysctl -n vm.loadavg | awk '{print $2}')
  if cargo nextest run --cargo-quiet -p hypervisor --test exit_time --run-ignored only --no-capture \
    > build/gates-timing-last.txt 2>&1; then outcome=passed; else outcome=over-bound; fi
  ns=$(sed -n 's/^exit_time: [0-9]* exits, \([0-9]*\) ns each.*/\1/p' build/gates-timing-last.txt | head -1)
  [ -n "$ns" ] || outcome=no-figure
  printf '%s\t%s\tsprint %s\t%s ns\tload %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$outcome" "$gates_sprint" "${ns:-?}" \
    "$load" >> store/gates/timing.tsv
  echo "gates: timing stage: $outcome, ${ns:-?} ns an exit at load $load"
  if [ $outcome = no-figure ]; then
    tail -5 build/gates-timing-last.txt
    echo "gates: the exit time test gave no figure"
    exit 1
  fi
  if [ $outcome = over-bound ]; then
    if awk -v l="$load" 'BEGIN { exit !(l < 6) }'; then
      tail -5 build/gates-timing-last.txt
      echo "gates: the exit time is over its bound on a quiet machine (load $load)"
      exit 1
    fi
    echo "gates: reported, not stopping (load $load, store/gates/timing.tsv)"
  fi
  }
  timed timing-stage timing_stage
fi
timed release-build cargo build --release --quiet
# the Rust judges' discrepancy ledger is what their records say (Sprint 154; review of Sprints 151-152)
timed case-runs-ledger-check target/release/case_runs --check-ledger
# the planted discrepancy chain (Sprint 171; reviewer-2's Low 1): the Rust case runner with the first run's CF flipped
# writes 32 discrepancies, each after its REDUCTION_COMPLETED and naming its case's hashes, which `check_records` holds
# to rules S5 and E1 (Sprint 167); from Sprint 175 also FCOS's and FSIN's, the open pair this profile reports unplanted
# (tests/test_class_runs.py 33), so 34
if [ $rust != none ] && [ -d build/probe-runs ]; then
  planted_chain() {
  chain=$(mktemp -d)/case-runs-planted-$(date +%s)000000000
  W2M_CASE_PROFILE="INTEL(R) XEON(R) PLATINUM 8573C; gha-windows-2022-x64-10.0.20348.5622-Server" \
    uv run substrate run --file harness/case-runs-planted.toml --root "$chain" --strict > /dev/null
  reports=$(cat "$chain"/events-*.jsonl | grep -c '"kind":"DISCREPANCY_REPORTED"' || true)
  [ "$reports" = 34 ] || { echo "gates: the planted chain holds $reports DISCREPANCY_REPORTED, not 34"; exit 1; }
  }
  timed planted-chain planted_chain
  planted_chain_records_check() {
  target/release/check_records --since 2026-10-17 --show 3 "$chain" > /dev/null || { echo "gates: the planted chain breaks S5 or E1"; target/release/check_records --since 2026-10-17 --show 3 "$chain"; exit 1; }
  }
  timed planted-chain-records-check planted_chain_records_check
fi
# the vocabulary generated into Rust and substrate's schema file, byte for byte (Sprint 126)
vocabulary_generator_check() {
target/release/vocabulary_generator --check > /dev/null
}
timed vocabulary-generator-check vocabulary_generator_check
# every sprint from 108 marked done has its Signal Report (Sprint 127: the reports stopped unnoticed three times)
signal_report_check() {
target/release/signal_report --check > /dev/null
}
timed signal-report-check signal_report_check
# every plan and design from 2026-10-24 on states the goal's figures and names the systems that solved the same
# problem, with sources (Sprint 128; Decision 2026-10-24 user, fix (a))
design_check() {
target/release/design_check > /dev/null
}
timed design-check design_check
if [ $samples = 1 ]; then
  session_check() {
  session=$(mktemp -d)/session-check
  uv run substrate run --file harness/session-check.toml --root "$session" --strict > /dev/null
  uv run substrate replay "$session" --level 2 > /dev/null
  }
  timed session-check session_check
  # its own name, so `samples` stays the stage's 0 or 1 for the pass line (Sprint 198: the column read the directory)
  vocabulary_samples() {
  samples_root=$(mktemp -d)/vocabulary-samples
  uv run substrate run --file harness/vocabulary-samples.toml --root "$samples_root" --strict > /dev/null
  uv run substrate replay "$samples_root" --level 2 > /dev/null
  }
  timed vocabulary-samples vocabulary_samples
  # the planted sample: a version ending in a newline, refused by substrate as by the Rust type (Sprint 126)
  planted_samples() {
  planted=$(mktemp -d)/vocabulary-samples-planted
  if uv run substrate run --file harness/vocabulary-samples-planted.toml --root "$planted" --strict > /dev/null 2>&1; then
    echo "gates: the planted sample was accepted"; exit 1
  fi
  # the failure itself, not the record's start, which names vocab_version in its config (Sprint 162 found the check read it)
  uv run substrate tail "$planted" --format jsonl --no-follow | grep '"kind":"substrate.ProducerFailed"' | grep -q "vocab_version" || { echo "gates: the planted failure does not name vocab_version"; exit 1; }
  # the planted metric: a value vocabulary 0.11 does not name, refused by substrate as by the Rust type (Sprint 162)
  planted=$(mktemp -d)/vocabulary-samples-planted-metric
  if uv run substrate run --file harness/vocabulary-samples-planted-metric.toml --root "$planted" --strict > /dev/null 2>&1; then
    echo "gates: the planted metric was accepted"; exit 1
  fi
  uv run substrate tail "$planted" --format jsonl --no-follow | grep '"kind":"substrate.ProducerFailed"' | grep -q "Invalid enum value 'exit_ns_p95'" || { echo "gates: the planted failure does not name the metric value"; exit 1; }
  # the planted guest_trace: a string where 0.12 types a bool, refused by substrate's schema past the Rust type (Sprint
  # 171; reviewer-2's Medium 4: Sprint 170's plant stopped at the Rust type)
  planted=$(mktemp -d)/vocabulary-samples-planted-guest-trace
  if uv run substrate run --file harness/vocabulary-samples-planted-guest-trace.toml --root "$planted" --strict > /dev/null 2>&1; then
    echo "gates: the planted guest_trace was accepted"; exit 1
  fi
  uv run substrate tail "$planted" --format jsonl --no-follow | grep '"kind":"substrate.ProducerFailed"' | grep -q 'at `$.guest_trace`' || { echo "gates: the planted failure does not name guest_trace"; exit 1; }
  }
  timed planted-samples planted_samples
fi
if [ $all = 1 ]; then
  # the vocabulary's rules over every record; records made from 2026-10-17 on are held to them (Sprint 109), by the
  # Rust port (Sprint 169), whose printed lines last equalled the Python's in Sprint 222's fourth gates run, 38,650
  # records; the Python is not run (2026-10-29)
  timed records-check target/release/check_records --since 2026-10-17 --show 0
elif [ -n "$records" ]; then
  records_replay() {
  for r in $records; do uv run substrate replay "$r" --level 2 > /dev/null; done
  }
  timed records-replay records_replay
  # shellcheck disable=SC2086
  timed records-check target/release/check_records --since 2026-10-17 --show 0 $records
fi
# the run's seconds no step holds (Sprint 334), printed and kept as the row `unplaced`
gates_seconds=$(( $(date +%s) - gates_start ))
said "steps $steps_seconds s of the run's $gates_seconds s, unplaced $(( gates_seconds - steps_seconds )) s"
printf '%s\tsprint %s\tunplaced\t%s\n' "$gates_started" "$gates_sprint" "$(( gates_seconds - steps_seconds ))" >> store/gates/steps.tsv
echo "gates: all passed"
# each passing run is kept, so `signal_report --check` can find the run a closed tail entry's gates line names
# (Sprint 179; reviewer-2's Medium 3 of its review of 175-177: the close check read tokens, not the gates' state)
# (Sprint 184: the run's sprint, HEAD and diff sha256 follow, the sprint matched by `--check` from Sprint 184; Sprint
# 187: then the trees, compared with the work commit's from Sprint 187, and the file tracked, committed with the work, so
# a fresh clone's check reads it)
mkdir -p store/gates
# the eighth column, the stages this run ran (Sprint 198; reviewer-2's Medium 2 of its review of 193-196), which
# `signal_report --check` holds a closed entry's multi-vCPU sentence to
# the ninth column, the base the change was taken from (Sprint 273), which `signal_report --check` holds to the
# previous sprint's close
printf 'exit 0 in %s s\t%s\t%s\tsprint %s\t%s\t%s\t%s\trust=%s python=%s samples=%s\tbase=%s\n' "$(( $(date +%s) - gates_start ))" \
  "$([ $all = 1 ] && echo all || echo default)" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$gates_sprint" "$gates_head" \
  "$gates_diff" "$gates_trees" "$rust" "$python" "$samples" "$base" >> store/gates/passes.tsv
