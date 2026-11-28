// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright (C) 2026 Peter Laffey
//! The batch run's record (Sprint 210; the Decision "Sequence after Sprint 208"): `scripts/gates.sh` runs `w2m-vm
//! --game` under `harness/w2m-vm-game.toml`, which writes the run's execution record to build/batch_run/record-<ns>. The
//! frozen host writes its measurements and its completion at a run's end, past where the Rust run stops, so the record
//! is held two ways. In form, to the frozen host's recorded run of 2026-10-21 (`REFERENCE`): EXECUTION_STARTED's fields
//! but the run's id, each measurement's metric among the reference's and in its unit, with its conventions (phase,
//! backend, profiles, artifact state), and the record's kinds the reference's but TRACE_INGESTED and
//! COMPARISON_COMPLETED (the Rust host writes no guest-plane trace; census row 14), SERVICE_UNIMPLEMENTED at a stop
//! added. In count, to the frozen host's own run to the same stop, the exit ledger fixture (`FIXTURE`, Sprint 206):
//! `vm_exits` by hvc and the instructions at the stop (reviewer-3's Medium 2 of its review of Sprint 210: the held stop
//! file is this host's earlier output). In kind, to the run's stop and its calls in flight: the end its stop names, the
//! service the Windows call in flight there, `guest_trace` false with the empty trace (0.12, P22).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use w2m_vm::record::w2m_events;

const REFERENCE: &str = "store/runs/frontier-643a6283510c-1792623423346201000";
/// The frozen host's exits to the game's first MAP_VIEW (WORKING_AGREEMENT gives its generator): the independent
/// count when the Rust run stops at that request; past it (Sprint 211) no frozen-host count is on disk until the
/// fixture runs further, and `exit_ledger.rs` holds the Rust ledger's rows to it up to MAP_VIEW
const FIXTURE: &str = "build/exit_ledger/python.tsv";
/// The run's held stop, whose exit counts hold the record's past the fixture
const HELD: &str = "store/batch_run/first-stop-2026-10-28.tsv";
/// The game calls contract's version `call_compare` judges under (Sprint 368: 0.2.0, an entry scoped to a thread;
/// `contracts/windows.game.calls/0.2.0.json`)
const CONTRACT_VERSION: &str = "0.2.0";
/// The empty trace's sha256 (P22)
const EMPTY: &str = "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// What the record is held to besides the reference: the run's stop line, the exits by kind and the instructions at
/// the stop (the frozen host's where its fixture stops at the same request, else the held stop file's exits and no
/// instruction count), the Windows calls in flight at the stop ("DLL!Function"), and the calls traced.
struct Facts {
    stop: String,
    exits: BTreeMap<String, f64>,
    /// the source of `exits`, named in a failure
    exits_from: &'static str,
    executed: Option<u64>,
    in_flight: Vec<String>,
    traced: u64,
    /// the run's vCPUs, the stop file's `vcpus` row, which a run on more than one writes, else 1 (Sprint 367)
    vcpus: u64,
    /// the reference set the comparison cites, `call_compare::Windows`' set from the stored game runs (Sprint 376);
    /// None holds it to the reference record's
    reference_ref: Option<String>,
}

/// The end a stop names, as `run_frontier.py` 400-407 maps it.
fn expected_status(stop: &str) -> &'static str {
    if stop.starts_with("HostRequest op ") || stop.starts_with("StepLimit: ") || stop.starts_with("ReferenceEnd: ") {
        "killed"
    } else if stop.starts_with("ExitProcess") {
        "exited"
    } else if stop.contains("the run's time limit") {
        "timed_out"
    } else {
        "faulted"
    }
}
/// The reference's kinds the batch run's record does not hold: the Rust host has no guest-plane trace to ingest (its
/// call stream is compared from Sprint 214, COMPARISON_COMPLETED, by the second Producer from Sprint 217)
const NOT_WRITTEN: [&str; 1] = ["TRACE_INGESTED"];
/// The measurement fields both hosts set alike (run_frontier.py 174-177); not `artifact_state`, "warm" on the
/// reference, whose translation cache had hits, and "cold" on the Rust host, which keeps none (Sprint 240)
const CONVENTIONS: [&str; 4] = ["phase", "backend", "application_profile_id", "destination_profile_id"];

/// `measurement_problems` (run_frontier.py 189-200), the rate's half (Sprint 240): `instructions_per_second` times the
/// record's `run_seconds`, every variant, is its `instructions_retired`, to one part in a million; and each measurement
/// is `cold`, the Rust host having no translation cache.
fn rate_problems(measurements: &[Value]) -> Vec<String> {
    let mut found = Vec::new();
    let value = |metric: &str, variant: &str| {
        measurements
            .iter()
            .find(|m| m["metric"] == metric && m["variant"] == variant)
            .and_then(|m| m["value"].as_f64())
    };
    let seconds: f64 = measurements
        .iter()
        .filter(|m| m["metric"] == "run_seconds")
        .filter_map(|m| m["value"].as_f64())
        .sum();
    match (
        value("instructions_per_second", "process"),
        value("instructions_retired", "process"),
    ) {
        (Some(rate), Some(instructions)) if (rate * seconds - instructions).abs() <= 1e-6 * instructions => {}
        (Some(rate), Some(instructions)) => found.push(format!(
            "instructions_per_second {rate} over {seconds} s is {} instructions, where {instructions} retired",
            rate * seconds
        )),
        _ => found.push("no instructions_per_second or instructions_retired for the process".into()),
    }
    // the load at the end, as run_frontier.py 173 writes it
    for span in ["1 min", "5 min", "15 min"] {
        if value("load_average", span).is_none() {
            found.push(format!("no load_average {span} at the run's end"));
        }
    }
    for m in measurements {
        if m["artifact_state"] != "cold" {
            found.push(format!(
                "{} {}: artifact_state {}, where the Rust host keeps no translation cache",
                m["metric"], m["variant"], m["artifact_state"]
            ));
        }
    }
    found
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// What a record's events say against the reference's and the facts; empty when they agree.
fn problems(ours: &[(String, Value)], reference: &[(String, Value)], facts: &Facts) -> Vec<String> {
    let mut found = Vec::new();
    let of = |events: &[(String, Value)], kind: &str| -> Vec<Value> {
        events
            .iter()
            .filter(|(k, _)| k == kind)
            .map(|(_, p)| p.clone())
            .collect()
    };
    // the kinds
    let allowed: BTreeSet<&str> = reference
        .iter()
        .map(|(k, _)| k.as_str())
        .filter(|k| !NOT_WRITTEN.contains(k))
        .chain(["SERVICE_UNIMPLEMENTED"])
        .collect();
    for (k, _) in ours {
        if !allowed.contains(k.as_str()) {
            found.push(format!("a {k}, which the reference's record does not hold"));
        }
    }
    for k in [
        "SESSION_INIT",
        "EXECUTION_STARTED",
        "EXECUTION_COMPLETED",
        "COMPARISON_COMPLETED",
        "SESSION_COMPLETED",
    ] {
        if of(ours, k).len() != 1 {
            found.push(format!("{} {k} where the reference has one", of(ours, k).len()));
        }
    }
    // the session closes after the comparison, which the second Producer writes after the run's completion (Sprint
    // 217), and the comparison judges this run
    let order: Vec<&str> = ours.iter().map(|(k, _)| k.as_str()).collect();
    if order.last() != Some(&"SESSION_COMPLETED")
        || order.iter().position(|k| *k == "COMPARISON_COMPLETED")
            < order.iter().position(|k| *k == "EXECUTION_COMPLETED")
    {
        found.push(format!(
            "the record's events end {:?}",
            &order[order.len().saturating_sub(3)..]
        ));
    }
    if let (Some(c), Some(done)) = (
        of(ours, "COMPARISON_COMPLETED").first(),
        of(ours, "EXECUTION_COMPLETED").first(),
    ) && c["target_execution_id"] != done["execution_id"]
    {
        found.push(format!(
            "COMPARISON_COMPLETED judges {} where the run is {}",
            c["target_execution_id"], done["execution_id"]
        ));
    }
    // EXECUTION_STARTED, field for field but the run's id; a field left out is null on a record substrate writes and
    // absent on the frozen host's, read alike (`events::FieldReader::optional`), so a null is a field left out: the
    // reference, a 0.9 record, holds no `vcpus` (0.13, P25)
    if let (Some(a), Some(b)) = (
        of(ours, "EXECUTION_STARTED").first(),
        of(reference, "EXECUTION_STARTED").first(),
    ) {
        let fields = |p: &Value| -> BTreeMap<String, Value> {
            p.as_object()
                .unwrap()
                .iter()
                .filter(|(k, v)| k.as_str() != "execution_id" && k.as_str() != "vcpus" && !v.is_null())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        };
        let (fa, fb) = (fields(a), fields(b));
        for k in fa.keys().chain(fb.keys()).collect::<BTreeSet<_>>() {
            if fa.get(k) != fb.get(k) {
                found.push(format!(
                    "EXECUTION_STARTED {k}: {} where the reference has {}",
                    fa.get(k).map_or("nothing".into(), Value::to_string),
                    fb.get(k).map_or("nothing".into(), Value::to_string)
                ));
            }
        }
    }
    // each measurement: a metric the reference has, in its unit, with its conventions
    let units: BTreeMap<String, Value> = of(reference, "MEASUREMENT_RECORDED")
        .iter()
        .map(|m| (m["metric"].as_str().unwrap().to_string(), m["unit"].clone()))
        .collect();
    let convention = of(reference, "MEASUREMENT_RECORDED")[0].clone();
    for m in of(ours, "MEASUREMENT_RECORDED") {
        let metric = m["metric"].as_str().unwrap_or("");
        match units.get(metric) {
            None if RUST_ONLY.contains(&(metric, m["unit"].as_str().unwrap_or(""))) => {}
            None => found.push(format!(
                "a measurement of {metric}, which the reference does not measure"
            )),
            Some(unit) if *unit != m["unit"] => {
                found.push(format!("{metric} in {} where the reference has {unit}", m["unit"]))
            }
            Some(_) => {}
        }
        for k in CONVENTIONS {
            if m[k] != convention[k] {
                found.push(format!(
                    "{metric} {}: {k} {} where the reference has {}",
                    m["variant"], m[k], convention[k]
                ));
            }
        }
    }
    // the run's vCPUs (Sprint 367): on EXECUTION_STARTED and each measurement, the count a run on more than one was
    // given, absent on one (0.13, P25), the reference's own form; not compared with the reference above, which ran on one
    let vcpus = if facts.vcpus > 1 {
        Value::from(facts.vcpus)
    } else {
        Value::Null
    };
    for (k, p) in ours
        .iter()
        .filter(|(k, _)| k == "EXECUTION_STARTED" || k == "MEASUREMENT_RECORDED")
    {
        if p["vcpus"] != vcpus {
            let what = match p["measurement_id"].as_str() {
                Some(id) => format!("{k} {id}"),
                None => k.clone(),
            };
            found.push(format!(
                "{what}: vcpus {} where the run had {} vCPUs",
                p["vcpus"], facts.vcpus
            ));
        }
    }
    // the counts, to the frozen host's run to the same stop
    let exits: BTreeMap<String, f64> = of(ours, "MEASUREMENT_RECORDED")
        .iter()
        .filter(|m| m["metric"] == "vm_exits")
        .map(|m| (m["variant"].as_str().unwrap().to_string(), m["value"].as_f64().unwrap()))
        .collect();
    if exits != facts.exits {
        found.push(format!(
            "vm_exits {exits:?} where {} holds {:?}",
            facts.exits_from, facts.exits
        ));
    }
    // the end, by the stop's kind; a service not implemented is the Windows call in flight at the stop, and a stop with
    // no call in flight (a created thread's stack growing, Sprint 211) names none
    let status = expected_status(&facts.stop);
    // the batch run ends where its reference did (Sprint 219); a step-budget stop is a game that never filled its log
    // (reviewer-3's Concern 3 of its review of Sprint 218)
    if facts.stop.starts_with("StepLimit: ") {
        found.push(format!(
            "the batch run spent the step budget, {:?}, before its log held the reference's lines",
            facts.stop
        ));
    }
    let unimplemented = of(ours, "SERVICE_UNIMPLEMENTED");
    match (status, unimplemented.as_slice()) {
        ("killed", []) if facts.in_flight.is_empty() => {}
        ("killed", [_]) if facts.in_flight.is_empty() => found.push(format!(
            "a SERVICE_UNIMPLEMENTED where no Windows call is in flight at the stop {:?}",
            facts.stop
        )),
        ("killed", [u]) => {
            let named = u["service"].as_str().unwrap_or("");
            if !facts.in_flight.iter().any(|c| c == named) {
                found.push(format!(
                    "SERVICE_UNIMPLEMENTED {named:?} where the calls in flight are {:?}",
                    facts.in_flight
                ));
            }
            if let Some(executed) = facts.executed
                && u["instructions_executed"].as_u64() != Some(executed)
            {
                found.push(format!(
                    "SERVICE_UNIMPLEMENTED instructions_executed {} where the frozen host's run had {executed}",
                    u["instructions_executed"]
                ));
            }
        }
        ("killed", _) => found.push(format!(
            "{} SERVICE_UNIMPLEMENTED where the stop {:?} needs one",
            unimplemented.len(),
            facts.stop
        )),
        (_, []) => {}
        (_, _) => found.push(format!("a SERVICE_UNIMPLEMENTED where the stop is {:?}", facts.stop)),
    }
    if let Some(done) = of(ours, "EXECUTION_COMPLETED").first() {
        if done["exit_status"] != status {
            found.push(format!(
                "EXECUTION_COMPLETED exit_status {} where the stop {:?} says {status}",
                done["exit_status"], facts.stop
            ));
        }
        // P22: no guest-plane trace, so the empty trace and 0 lines; the call stream named in `unobserved`
        if (
            done["guest_trace"].clone(),
            done["trace_sha256"].clone(),
            done["guest_line_count"].clone(),
        ) != (Value::Bool(false), Value::from(EMPTY), Value::from(0))
        {
            found.push(format!(
                "EXECUTION_COMPLETED guest_trace {}, trace_sha256 {}, guest_line_count {} where P22 gives false, the \
                 empty trace and 0",
                done["guest_trace"], done["trace_sha256"], done["guest_line_count"]
            ));
        }
        let rows = format!("{} rows", facts.traced);
        if !done["unobserved"].as_str().is_some_and(|u| u.contains(&rows)) {
            found.push(format!(
                "EXECUTION_COMPLETED unobserved {} does not name the call stream's {rows}",
                done["unobserved"]
            ));
        }
    }
    // the comparison against Windows (Sprint 214): the reference's contract and reference set, a verdict of conforms
    // (`call_compare.rs` holds the divergences themselves)
    if let (Some(c), Some(r)) = (
        of(ours, "COMPARISON_COMPLETED").first(),
        of(reference, "COMPARISON_COMPLETED").first(),
    ) {
        for k in ["contract_id", "relation"] {
            if c[k] != r[k] {
                found.push(format!(
                    "COMPARISON_COMPLETED {k} {} where the reference has {}",
                    c[k], r[k]
                ));
            }
        }
        // the reference set: from Sprint 375 the rules' set, computed from the stored game runs (the Decision "The
        // reference set's choices"), which from Sprint 376 holds three runs the frozen host's record does not cite;
        // `call_compare`'s tests hold the frozen record's eleven over the store as the frozen host saw it
        let set = facts
            .reference_ref
            .as_ref()
            .map_or(r["reference_ref"].clone(), |s| Value::String(s.clone()));
        if c["reference_ref"] != set {
            found.push(format!(
                "COMPARISON_COMPLETED reference_ref {} where the reference set is {set}",
                c["reference_ref"]
            ));
        }
        // the contract's version the comparator reads, 0.2.0 from Sprint 368, where the reference's record names 0.1.0
        if c["contract_version"] != CONTRACT_VERSION {
            found.push(format!(
                "COMPARISON_COMPLETED contract_version {} where the comparator reads {CONTRACT_VERSION}",
                c["contract_version"]
            ));
        }
        if c["verdict"] != "conforms" {
            found.push(format!(
                "COMPARISON_COMPLETED verdict {}, first divergence {}",
                c["verdict"], c["first_divergence"]
            ));
        }
    }
    found
}

/// The facts from the gates' files: the stop line and the calls traced from the run's stop file, the calls in flight
/// beside it (`in_flight`, under the root), and the exits and instructions: the ledger fixture's when its last row is
/// the request the run stopped at (its op, the fifth column, hex), else the held stop file's exits.
fn facts(root: &Path, stop_file: &str, fixture: &str, held: &str, in_flight: &str) -> Facts {
    let row = |name: &str| {
        stop_file
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name}\t")))
            .unwrap_or("")
            .to_string()
    };
    let stop = row("stop");
    let stop_op = stop
        .strip_prefix("HostRequest op ")
        .and_then(|s| s.split(':').next())
        .and_then(|op| op.parse::<u64>().ok());
    let fixture_op = fixture
        .lines()
        .last()
        .and_then(|l| l.split('\t').nth(5))
        .and_then(|op| u64::from_str_radix(op, 16).ok());
    let (exits, exits_from, executed) = if stop_op.is_some() && stop_op == fixture_op {
        let mut exits = BTreeMap::new();
        let mut executed = 0;
        for line in fixture.lines() {
            let cells: Vec<&str> = line.split('\t').collect();
            *exits.entry(cells[1].to_string()).or_insert(0.0) += 1.0;
            executed = cells[3].parse().unwrap();
        }
        (exits, "the frozen host's run to the same stop", Some(executed))
    } else {
        let exits = held
            .lines()
            .filter(|l| l.starts_with("hvc "))
            .filter_map(|l| l.split_once('\t'))
            .map(|(k, v)| (k.to_string(), v.parse().unwrap()))
            .collect();
        (exits, "the held stop file", None)
    };
    let in_flight = fs::read_to_string(root.join(in_flight))
        .unwrap_or_default()
        .lines()
        .map(|l| {
            let cells: Vec<&str> = l.split('\t').collect();
            format!("{}!{}", cells[3], cells[4])
        })
        .collect();
    Facts {
        stop,
        exits,
        exits_from,
        executed,
        in_flight,
        traced: row("calls traced").parse().unwrap_or(0),
        vcpus: row("vcpus").parse().unwrap_or(1),
        reference_ref: Some(
            call_compare::Windows::load(root)
                .unwrap_or_else(|e| panic!("the reference set: {e}"))
                .reference_ref(),
        ),
    }
}

/// The newest record `build/batch_run/<prefix><ns>`, its name the prefix and digits alone: the one-vCPU run's
/// `record-<ns>` is not taken for the two-vCPU run's `record-2-vcpus-<ns>`, which a name's order puts after it (Sprint
/// 368).
fn newest_record(root: &Path, prefix: &str) -> Option<PathBuf> {
    fs::read_dir(root.join("build/batch_run"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name().is_some_and(|n| {
                    n.to_string_lossy()
                        .strip_prefix(prefix)
                        .is_some_and(|ns| !ns.is_empty() && ns.bytes().all(|b| b.is_ascii_digit()))
                })
        })
        .max()
}

#[test]
fn the_batch_runs_record_is_the_frozen_hosts_in_form_and_its_own_stop_in_count() {
    let root = root();
    // the newest build/batch_run/record-<ns>
    let record = newest_record(&root, "record-");
    let Some(record) = record else {
        let what = "no build/batch_run/record-<ns> (scripts/gates.sh writes it)";
        if std::env::var("W2M_REQUIRE_CASE_RUNS").as_deref() == Ok("1") {
            panic!("{what}, and W2M_REQUIRE_CASE_RUNS=1 requires it");
        }
        eprintln!("{what}: the batch run's record is not held here");
        return;
    };
    // a record of other sources is not judged (Sprint 288): the stop file's stamp stands for its run's record
    if !w2m_vm::built_from::fresh(&root, &root.join("build/batch_run/first-stop.tsv")) {
        return;
    }
    // the run's stop file and the frozen host's fixture, both written by the gates; their absence fails under them
    let (Ok(stop_file), Ok(fixture)) = (
        fs::read_to_string(root.join("build/batch_run/first-stop.tsv")),
        fs::read_to_string(root.join(FIXTURE)),
    ) else {
        panic!("build/batch_run/first-stop.tsv and {FIXTURE} are written beside the record, and one is missing");
    };
    let ours = w2m_events(&record);
    let reference = w2m_events(&root.join(REFERENCE));
    let held = fs::read_to_string(root.join(HELD)).unwrap();
    let facts = facts(
        &root,
        &stop_file,
        &fixture,
        &held,
        "build/batch_run/first-stop.in-flight.tsv",
    );
    let mut found = problems(&ours, &reference, &facts);
    found.extend(rate_problems(&measurements(&ours)));
    found.extend(condition_problems(&record));
    found.extend(compile_problems(&measurements(&ours), &measurements(&reference), true));
    found.extend(compile_time_problems(&measurements(&ours), timed(&record), true));
    assert!(found.is_empty(), "the batch run's record:\n{}", found.join("\n"));
}

/// The batch run's record on two vCPUs (Sprint 368; census G3), which `scripts/gates.sh` writes through
/// `scripts/batch-run-record.sh --vcpus 2` to build/batch_run/record-2-vcpus-<ns>, its stop file
/// build/batch_run/first-stop-2-vcpus.tsv: held as the one-vCPU run's record is, in form to the frozen host's, its end
/// to its stop and its calls in flight, `vcpus` 2, and its comparison's verdict conforms; its exits counted to its own
/// stop file's, since on the wall clock the threads' exits are not the one-vCPU run's, which the fixture and the held
/// file count, and the run writes no exit ledger (`w2m-vm` refuses one above one vCPU).
#[test]
fn the_two_vcpu_batch_runs_record_is_held_as_the_one_vcpu_runs_is() {
    let root = root();
    let Some(record) = newest_record(&root, "record-2-vcpus-") else {
        let what = "no build/batch_run/record-2-vcpus-<ns> (scripts/gates.sh writes it)";
        if std::env::var("W2M_REQUIRE_CASE_RUNS").as_deref() == Ok("1") {
            panic!("{what}, and W2M_REQUIRE_CASE_RUNS=1 requires it");
        }
        eprintln!("{what}: the two-vCPU batch run's record is not held here");
        return;
    };
    let stop = root.join("build/batch_run/first-stop-2-vcpus.tsv");
    // a record of other sources is not judged (Sprint 288): the stop file's stamp stands for its run's record
    if !w2m_vm::built_from::fresh(&root, &stop) {
        return;
    }
    let stop_file = fs::read_to_string(&stop)
        .unwrap_or_else(|e| panic!("build/batch_run/first-stop-2-vcpus.tsv is written beside the record: {e}"));
    let ours = w2m_events(&record);
    let reference = w2m_events(&root.join(REFERENCE));
    let facts = Facts {
        exits_from: "the run's own stop file",
        ..facts(
            &root,
            &stop_file,
            "",
            &stop_file,
            "build/batch_run/first-stop-2-vcpus.in-flight.tsv",
        )
    };
    assert_eq!(facts.vcpus, 2, "the two-vCPU run's stop file:\n{stop_file}");
    let mut found = problems(&ours, &reference, &facts);
    found.extend(rate_problems(&measurements(&ours)));
    found.extend(condition_problems(&record));
    found.extend(compile_problems(&measurements(&ours), &measurements(&reference), true));
    found.extend(compile_time_problems(&measurements(&ours), timed(&record), true));
    assert!(
        found.is_empty(),
        "the two-vCPU batch run's record {}:\n{}",
        record.display(),
        found.join("\n")
    );
}

/// The machine's state at the run's start, in the baseline `scripts/batch-run-record.sh` writes (Sprint 240; reviewer-3's
/// Medium 1 of its review at 240): `load_at_start`, run_frontier.py's three parts as one string ("load averages 5.10
/// 3.65 3.39; busy: …; other w2m: …"), the QoS class and the cores.
fn condition_problems(record: &Path) -> Vec<String> {
    let first = first_line(record);
    let b = &first["payload"]["baseline"];
    let mut found = Vec::new();
    let load = b["load_at_start"].as_str().unwrap_or("");
    let parts: Vec<&str> = load.split("; ").collect();
    let averages = parts.first().and_then(|p| p.strip_prefix("load averages ")).map(|p| {
        p.split(' ')
            .filter(|n| n.parse::<f64>().is_ok_and(|v| v >= 0.0))
            .count()
    });
    if parts.len() != 3
        || averages != Some(3)
        || !parts[1].starts_with("busy: ")
        || !parts[2].starts_with("other w2m: ")
    {
        found.push(format!(
            "load_at_start is {:?}, not \"load averages <1> <5> <15>; busy: …; other w2m: …\"",
            b["load_at_start"]
        ));
    }
    for k in ["qos", "cores"] {
        if !b[k].as_str().is_some_and(|s| !s.is_empty()) {
            found.push(format!("the baseline's {k} is {}", b[k]));
        }
    }
    found
}

/// The metrics the Rust record writes and the reference does not measure, with their unit: the in-VM compiler's time
/// on the critical path (Sprint 247), which the frozen host never timed.
const RUST_ONLY: [(&str, &str); 1] = [("compile_critical_path_ms", "ms")];

/// The record's first line, its RunStarted with the baseline.
fn first_line(record: &Path) -> Value {
    let text = fs::read_dir(record)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("events-"))
        .min()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|t| t.lines().next().map(str::to_string))
        .unwrap_or_default();
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

/// Whether the record's run timed the in-VM compiler: its baseline's `compile_timing`, which
/// `scripts/batch-run-record.sh --time-compile` writes (Sprint 247).
fn timed(record: &Path) -> bool {
    first_line(record)["payload"]["baseline"]["compile_timing"].is_string()
}

/// The start of Sprint 262: every timed record named after it runs with neither the whole-block judge nor the exit
/// ledger, its baseline saying so (reviewer-3's Medium 1 at 261: the ledger's hashing at each exit weighed on the run
/// with more exits, and every timed record before it wrote the ledger).
const LAST_BEFORE_UNLEDGERED: &str = "w2m-vm-game-1793415127000000000";

/// A timed record's baseline that does not say its judge and its ledger were off, when the rule is due.
fn unmeasured_problems(baseline: &Value, timed: bool, due: bool) -> Vec<String> {
    if !timed || !due {
        return Vec::new();
    }
    ["block_judge", "exit_ledger"]
        .iter()
        .filter(|k| !baseline[**k].as_str().is_some_and(|v| v.starts_with("off")))
        .map(|k| format!("a timed record whose baseline's {k} is {}, not off", baseline[*k]))
        .collect()
}

/// The last record made before the compiles by image reached the record (Sprint 248's last); every record named after
/// it holds them (Sprint 249). The names are a run's start in ns, so their order is their age.
const LAST_BEFORE_IMAGES: &str = "w2m-vm-game-1793387174000000000";

/// The timed records made before the probe's frames (Sprint 247's three), which hold the total alone.
const BEFORE_FRAMES: [&str; 3] = [
    "w2m-vm-game-1793381341000000000",
    "w2m-vm-game-1793381446000000000",
    "w2m-vm-game-1793381554000000000",
];

/// The in-VM compiler's time on the critical path (Sprint 247): on a timed run `compile_critical_path_ms` "vm" above
/// zero, and from Sprint 248 the longest compile and the most in a 60 Hz frame beside it, in their order of size,
/// 0 < longest ≤ most in a frame ≤ total; and the most in a frame at most one frame's span or the longest, whichever is
/// more: the compiles run one at a time (the runtime lock), and a frame holds only compiles that start after it opens
/// and end within it, save the one that opens it. On an untimed run, none.
fn compile_time_problems(ours: &[Value], timed: bool, framed: bool) -> Vec<String> {
    let times: BTreeMap<String, f64> = ours
        .iter()
        .filter(|m| m["metric"] == "compile_critical_path_ms")
        .map(|m| {
            (
                m["variant"].as_str().unwrap_or("").to_string(),
                m["value"].as_f64().unwrap_or(f64::NAN),
            )
        })
        .collect();
    let named: Vec<&str> = times.keys().map(String::as_str).collect();
    let due: Vec<&str> = match (timed, framed) {
        (false, _) => vec![],
        (true, false) => vec!["vm"],
        (true, true) => {
            let mut v = vec!["vm", w2m_vm::record::LONGEST, w2m_vm::record::MOST_IN_A_FRAME];
            v.sort_unstable();
            v
        }
    };
    if named != due {
        return vec![format!(
            "compile_critical_path_ms names {named:?} where {due:?} is due (timed {timed}, framed {framed})"
        )];
    }
    let mut found = Vec::new();
    if let Some(total) = times.get("vm")
        && total.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
    {
        found.push(format!(
            "compile_critical_path_ms \"vm\" is {total}, where a time above zero is due"
        ));
    }
    if let (Some(&total), Some(&longest), Some(&most)) = (
        times.get("vm"),
        times.get(w2m_vm::record::LONGEST),
        times.get(w2m_vm::record::MOST_IN_A_FRAME),
    ) {
        if !(0.0 < longest && longest <= most && most <= total) {
            found.push(format!(
                "the longest compile {longest} ms, the most in a frame {most} ms and the total {total} ms are not \
                 0 < longest ≤ most in a frame ≤ total"
            ));
        }
        let frame = 1000.0 / w2m_vm::monitor_code::FRAMES_A_SECOND as f64;
        if most > frame.max(longest) + 1e-6 {
            found.push(format!(
                "the most in a frame is {most} ms, above one frame's {frame} ms and the longest compile's {longest} ms"
            ));
        }
    }
    found
}

/// The records written before the compile counts reached the record (Sprint 240's three), which hold none.
const BEFORE_COMPILE_COUNTS: [&str; 3] = [
    "w2m-vm-game-1793364171000000000",
    "w2m-vm-game-1793364267000000000",
    "w2m-vm-game-1793364362000000000",
];

/// The compiles at run time, step 5's baseline (Sprint 246): a `vm_compile_blocks` row for each of the reference's
/// variants and none other, and the "compiled" count above zero.
fn compile_problems(ours: &[Value], reference: &[Value], by_image_due: bool) -> Vec<String> {
    let variants = |ms: &[Value]| -> BTreeMap<String, f64> {
        ms.iter()
            .filter(|m| m["metric"] == "vm_compile_blocks")
            .map(|m| {
                (
                    m["variant"].as_str().unwrap_or("").to_string(),
                    m["value"].as_f64().unwrap_or(0.0),
                )
            })
            .collect()
    };
    // the compiles by image (Sprint 249), the Rust record's alone: present where due, and adding up to "compiled"
    let by_image = |v: &String| v.starts_with(w2m_vm::record::COMPILED_IN) || v == w2m_vm::record::COMPILED_OUTSIDE;
    let (images, mut have): (BTreeMap<String, f64>, BTreeMap<String, f64>) =
        variants(ours).into_iter().partition(|(v, _)| by_image(v));
    let want = variants(reference);
    let mut found = Vec::new();
    // the bursts on the guest's own clock (Sprint 266), on a run that counted them alone: both rows or neither, the
    // compiles' above zero, and the installs' above zero on a run that installed (Sprint 266's plant 2)
    let (compiled, installed) = (
        w2m_vm::record::MOST_COMPILED_IN_A_FRAME,
        w2m_vm::record::MOST_INSTALLED_IN_A_FRAME,
    );
    let installs = have.get(w2m_vm::record::INSTALLED).copied().unwrap_or(0.0);
    match (have.remove(compiled), have.remove(installed)) {
        (None, None) => {}
        (Some(c), Some(i)) => {
            if c <= 0.0 {
                found.push(format!("vm_compile_blocks {compiled:?} is {c}"));
            }
            if installs > 0.0 && i <= 0.0 {
                found.push(format!(
                    "vm_compile_blocks {installed:?} is {i} beside {installs} installs"
                ));
            }
        }
        _ => found.push(format!(
            "vm_compile_blocks holds one of {compiled:?} and {installed:?}, not both"
        )),
    }
    // the installs from the translation cache (Sprint 257), on a run with one alone: a cache that installs nothing
    // was not in use, and with one in use the miss stub sends every miss in its image to the host, so the in-VM
    // compiler compiles none there (Sprint 257's plant 2: the range test planted to send nothing still left 60 installs,
    // the in-VM compiler's declines)
    if let Some(n) = have.remove(w2m_vm::record::INSTALLED) {
        if n <= 0.0 {
            found.push(format!("vm_compile_blocks {:?} is {n}", w2m_vm::record::INSTALLED));
        }
        let cached = format!("{}{}", w2m_vm::record::COMPILED_IN, w2m_vm::cache_file::CACHED_IMAGE);
        if let Some(n) = images.get(&cached) {
            found.push(format!(
                "vm_compile_blocks {cached:?} is {n} beside the installs: the miss stub kept the image from the host"
            ));
        }
    }
    if by_image_due && !images.contains_key(w2m_vm::record::COMPILED_OUTSIDE) {
        found.push(format!(
            "no vm_compile_blocks {:?}: the compiles by image are due on a record after Sprint 248's",
            w2m_vm::record::COMPILED_OUTSIDE
        ));
    }
    if !images.is_empty() {
        let sum: f64 = images.values().sum();
        let compiled = have.get("compiled").copied().unwrap_or(0.0);
        if sum != compiled {
            found.push(format!(
                "the compiles by image add up to {sum}, where vm_compile_blocks \"compiled\" is {compiled}"
            ));
        }
    }
    let (h, w): (BTreeSet<&String>, BTreeSet<&String>) = (have.keys().collect(), want.keys().collect());
    for missing in w.difference(&h) {
        found.push(format!("no vm_compile_blocks {missing:?}, which the reference counts"));
    }
    for extra in h.difference(&w) {
        found.push(format!(
            "vm_compile_blocks {extra:?}, which the reference does not count"
        ));
    }
    if have.get("compiled").copied().unwrap_or(0.0) <= 0.0 {
        found.push(format!("vm_compile_blocks \"compiled\" is {:?}", have.get("compiled")));
    }
    found
}

fn measurements(events: &[(String, Value)]) -> Vec<Value> {
    events
        .iter()
        .filter(|(k, _)| k == "MEASUREMENT_RECORDED")
        .map(|(_, p)| p.clone())
        .collect()
}

/// Every committed batch-run record of the Rust host (baseline `host` `w2m-vm`, under `store/runs/`; Sprint 240's speed
/// records): its rate is its instructions over its seconds, every measurement cold, and its comparison conforms.
#[test]
fn every_stored_rust_batch_record_holds_its_rate() {
    let root = root();
    let mut held = 0;
    for entry in fs::read_dir(root.join("store/runs")).unwrap() {
        let dir = entry.unwrap().path();
        if !dir.file_name().unwrap().to_string_lossy().starts_with("w2m-vm-game-") {
            continue;
        }
        let ours = w2m_events(&dir);
        let mut found = rate_problems(&measurements(&ours));
        found.extend(condition_problems(&dir));
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        if !BEFORE_COMPILE_COUNTS.contains(&name.as_str()) {
            let reference = measurements(&w2m_events(&root.join(REFERENCE)));
            found.extend(compile_problems(
                &measurements(&ours),
                &reference,
                name.as_str() > LAST_BEFORE_IMAGES,
            ));
        }
        found.extend(compile_time_problems(
            &measurements(&ours),
            timed(&dir),
            !BEFORE_FRAMES.contains(&name.as_str()),
        ));
        found.extend(unmeasured_problems(
            &first_line(&dir)["payload"]["baseline"],
            timed(&dir),
            name.as_str() > LAST_BEFORE_UNLEDGERED,
        ));
        for (k, p) in &ours {
            if k == "COMPARISON_COMPLETED" && p["verdict"] != "conforms" {
                found.push(format!("COMPARISON_COMPLETED verdict {}", p["verdict"]));
            }
        }
        assert!(found.is_empty(), "{}:\n{}", dir.display(), found.join("\n"));
        held += 1;
    }
    assert!(
        held >= 3,
        "{held} records store/runs/w2m-vm-game-<ns>, where Sprint 240 committed three"
    );
}

/// The timed-record check (Sprint 262) names a judge or a ledger a due timed record's baseline does not say is off, and
/// lets an untimed record or one made before the rule pass.
#[test]
fn a_timed_record_with_its_judge_or_ledger_on_is_named() {
    let off = serde_json::json!({"block_judge": "off: …", "exit_ledger": "off: …"});
    assert_eq!(unmeasured_problems(&off, true, true), Vec::<String>::new());
    let ledgered = serde_json::json!({"block_judge": "off: …"});
    assert_eq!(
        unmeasured_problems(&ledgered, true, true),
        ["a timed record whose baseline's exit_ledger is null, not off"]
    );
    assert_eq!(unmeasured_problems(&ledgered, false, true), Vec::<String>::new());
    assert_eq!(unmeasured_problems(&ledgered, true, false), Vec::<String>::new());
}

/// The compile check names a count the reference has and the record lacks, one it does not count, and a "compiled" of 0.
#[test]
fn a_missing_extra_or_empty_compile_count_is_named() {
    let m = |variant: &str, value: f64| serde_json::json!({"metric": "vm_compile_blocks", "variant": variant, "value": value});
    let reference = vec![m("compiled", 275303.0), m("decode", 304.0)];
    assert_eq!(compile_problems(&reference, &reference, false), Vec::<String>::new());
    let ours = vec![m("compiled", 0.0), m("pause", 2.0)];
    assert_eq!(
        compile_problems(&ours, &reference, false),
        [
            "no vm_compile_blocks \"decode\", which the reference counts",
            "vm_compile_blocks \"pause\", which the reference does not count",
            "vm_compile_blocks \"compiled\" is Some(0.0)",
        ]
    );
    // the compiles by image (Sprint 249): allowed beside the reference's, held to "compiled", required where due
    let reference = vec![m("compiled", 300.0)];
    let by_image = vec![
        m("compiled", 300.0),
        m("compiled in UnityPlayer.dll", 200.0),
        m("compiled outside any image", 100.0),
    ];
    assert_eq!(compile_problems(&by_image, &reference, true), Vec::<String>::new());
    assert_eq!(
        compile_problems(&by_image[..2], &reference, false),
        ["the compiles by image add up to 200, where vm_compile_blocks \"compiled\" is 300"]
    );
    assert_eq!(
        compile_problems(&by_image[..1], &reference, true),
        [
            "no vm_compile_blocks \"compiled outside any image\": the compiles by image are due on a record after Sprint 248's"
        ]
    );
    assert_eq!(
        compile_problems(&by_image[..1], &reference, false),
        Vec::<String>::new()
    );
    // the installs from the translation cache (Sprint 257): allowed beside the reference's, and above zero
    let installed = |n: f64| vec![m("compiled", 300.0), m(w2m_vm::record::INSTALLED, n)];
    assert_eq!(
        compile_problems(&installed(9.0), &reference, false),
        Vec::<String>::new()
    );
    assert_eq!(
        compile_problems(&installed(0.0), &reference, false),
        ["vm_compile_blocks \"installed from the translation cache\" is 0"]
    );
    let mut kept = installed(9.0);
    kept.push(m("compiled in UnityPlayer.dll", 300.0));
    assert_eq!(
        compile_problems(&kept, &reference, false),
        [
            "vm_compile_blocks \"compiled in UnityPlayer.dll\" is 300 beside the installs: the miss stub kept the image \
             from the host"
        ]
    );
    // the bursts in a frame of instructions (Sprint 266): allowed beside the reference's, both or neither, the compiles'
    // above zero, the installs' above zero beside installs
    let (most_compiled, most_installed) = (
        w2m_vm::record::MOST_COMPILED_IN_A_FRAME,
        w2m_vm::record::MOST_INSTALLED_IN_A_FRAME,
    );
    let counted = |c: f64, i: f64| {
        let mut ms = installed(9.0);
        ms.extend([m(most_compiled, c), m(most_installed, i)]);
        ms
    };
    assert_eq!(
        compile_problems(&counted(40.0, 3.0), &reference, false),
        Vec::<String>::new()
    );
    assert_eq!(
        compile_problems(&counted(0.0, 3.0), &reference, false),
        [format!("vm_compile_blocks {most_compiled:?} is 0")]
    );
    assert_eq!(
        compile_problems(&counted(40.0, 0.0), &reference, false),
        [format!("vm_compile_blocks {most_installed:?} is 0 beside 9 installs")]
    );
    let mut one = installed(9.0);
    one.push(m(most_compiled, 40.0));
    assert_eq!(
        compile_problems(&one, &reference, false),
        [format!(
            "vm_compile_blocks holds one of {most_compiled:?} and {most_installed:?}, not both"
        )]
    );
}

/// The compile-time check (Sprint 248) names a missing figure, figures out of their order, and a frame holding more
/// than a frame's span when no one compile is that long.
#[test]
fn a_compile_burst_out_of_order_or_past_its_frame_is_named() {
    let m = |variant: &str, value: f64| serde_json::json!({"metric": "compile_critical_path_ms", "variant": variant, "value": value});
    let (longest, frame) = (w2m_vm::record::LONGEST, w2m_vm::record::MOST_IN_A_FRAME);
    let good = vec![m("vm", 1700.0), m(longest, 2.5), m(frame, 12.0)];
    assert_eq!(compile_time_problems(&good, true, true), Vec::<String>::new());
    assert_eq!(compile_time_problems(&good[..1], true, false), Vec::<String>::new());
    assert_eq!(compile_time_problems(&[], false, true), Vec::<String>::new());
    assert!(compile_time_problems(&good[..1], true, true)[0].starts_with("compile_critical_path_ms names [\"vm\"]"));
    assert!(compile_time_problems(&good, false, true)[0].contains("where [] is due"));
    let unstored = vec![m("vm", 1700.0), m(longest, 0.0), m(frame, 12.0)];
    assert!(compile_time_problems(&unstored, true, true)[0].starts_with("the longest compile 0 ms"));
    let unclosed = vec![m("vm", 1700.0), m(longest, 2.5), m(frame, 1700.0)];
    assert_eq!(
        compile_time_problems(&unclosed, true, true),
        ["the most in a frame is 1700 ms, above one frame's 16.666666666666668 ms and the longest compile's 2.5 ms"]
    );
    // one compile longer than a frame opens a frame holding it alone
    let long = vec![m("vm", 1700.0), m(longest, 40.0), m(frame, 40.0)];
    assert_eq!(compile_time_problems(&long, true, true), Vec::<String>::new());
}

/// The rate check names a rate that is not the instructions over the seconds, and a warm measurement.
#[test]
fn a_rate_off_by_a_part_in_a_thousand_is_named() {
    let m = |metric: &str, variant: &str, value: f64| serde_json::json!({"metric": metric, "variant": variant, "value": value, "artifact_state": "cold"});
    let good = vec![
        m("instructions_retired", "process", 3.0e9),
        m("instructions_per_second", "process", 1.0e9),
        m("run_seconds", "vm", 2.5),
        m("run_seconds", "host", 0.5),
        m("load_average", "1 min", 1.5),
        m("load_average", "5 min", 2.0),
        m("load_average", "15 min", 2.5),
    ];
    assert_eq!(rate_problems(&good), Vec::<String>::new());
    let mut off = good.clone();
    off[1]["value"] = 1.001e9.into();
    off[2]["artifact_state"] = "warm".into();
    let found = rate_problems(&off);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].starts_with("instructions_per_second 1001000000 over 3 s"),
        "{found:?}"
    );
    assert!(found[1].contains("artifact_state \"warm\""), "{found:?}");
}

/// The judge names what it finds: a record that agrees, then one with its exits, its start and its stop each moved.
#[test]
fn a_moved_field_is_named() {
    let reference = w2m_events(&root().join(REFERENCE));
    let started = reference
        .iter()
        .find(|(k, _)| k == "EXECUTION_STARTED")
        .unwrap()
        .1
        .clone();
    let measurement = |variant: &str, value: f64| {
        let mut m = reference
            .iter()
            .find(|(k, _)| k == "MEASUREMENT_RECORDED")
            .unwrap()
            .1
            .clone();
        m["metric"] = "vm_exits".into();
        m["unit"] = "exits".into();
        m["variant"] = variant.into();
        m["value"] = value.into();
        ("MEASUREMENT_RECORDED".to_string(), m)
    };
    let facts = Facts {
        stop: "HostRequest op 29: host request 29: not served by the Rust host yet".into(),
        exits: BTreeMap::from([("hvc 8".to_string(), 779.0)]),
        exits_from: "the frozen host's run to the same stop",
        executed: Some(3_541_969),
        in_flight: vec!["KERNEL32.dll!MapViewOfFile".into()],
        traced: 925,
        vcpus: 1,
        reference_ref: None,
    };
    // the reference's comparison, judging this record's run
    let mut comparison = reference
        .iter()
        .find(|(k, _)| k == "COMPARISON_COMPLETED")
        .unwrap()
        .1
        .clone();
    comparison["target_execution_id"] = "frontier-643a6283510c-1".into();
    comparison["contract_version"] = CONTRACT_VERSION.into();
    let record = |exits: f64, started: Value, service: &str, status: &str| {
        vec![
            ("SESSION_INIT".to_string(), Value::Null),
            ("EXECUTION_STARTED".to_string(), started),
            measurement("hvc 8", exits),
            (
                "SERVICE_UNIMPLEMENTED".to_string(),
                serde_json::json!({ "service": service, "instructions_executed": 3_541_969 }),
            ),
            (
                "EXECUTION_COMPLETED".to_string(),
                serde_json::json!({ "execution_id": "frontier-643a6283510c-1", "exit_status": status,
                    "guest_line_count": 0, "guest_trace": false, "trace_sha256": EMPTY,
                    "unobserved": "no guest-plane trace: the Rust host writes the traced images' calls, 925 rows, \
                    sha256 …; the run stopped: …" }),
            ),
            ("COMPARISON_COMPLETED".to_string(), comparison.clone()),
            ("SESSION_COMPLETED".to_string(), Value::Null),
        ]
    };
    let good = record(779.0, started.clone(), "KERNEL32.dll!MapViewOfFile", "killed");
    assert_eq!(problems(&good, &reference, &facts), Vec::<String>::new());
    // the judge's Producer not started: no comparison, the session closed by nothing after the run
    let unjudged: Vec<(String, Value)> = good
        .iter()
        .filter(|(k, _)| k != "COMPARISON_COMPLETED")
        .cloned()
        .collect();
    assert_eq!(
        problems(&unjudged, &reference, &facts),
        [
            "0 COMPARISON_COMPLETED where the reference has one",
            "the record's events end [\"SERVICE_UNIMPLEMENTED\", \"EXECUTION_COMPLETED\", \"SESSION_COMPLETED\"]"
        ]
    );
    let mut moved = started.clone();
    moved.as_object_mut().unwrap().remove("kill_grace_seconds");
    let found = problems(&record(780.0, moved, "host request 29", "faulted"), &reference, &facts);
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(
        found[0].starts_with("EXECUTION_STARTED kill_grace_seconds: nothing where the reference has 60"),
        "{found:?}"
    );
    assert!(found[1].starts_with("vm_exits {\"hvc 8\": 780.0}"), "{found:?}");
    assert!(
        found[2].starts_with("SERVICE_UNIMPLEMENTED \"host request 29\" where the calls in flight"),
        "{found:?}"
    );
    assert!(
        found[3].starts_with("EXECUTION_COMPLETED exit_status \"faulted\""),
        "{found:?}"
    );
    // the stop's kind decides the end: a failure in serving a request is a fault and names no service
    let failed = Facts {
        stop: "HostFailure op 29: a guest write".into(),
        ..facts
    };
    let found = problems(&good, &reference, &failed);
    assert!(
        found
            .iter()
            .any(|f| f.starts_with("a SERVICE_UNIMPLEMENTED where the stop")),
        "{found:?}"
    );
    assert!(found.iter().any(|f| f.contains("says faulted")), "{found:?}");
    // a request unserved with no Windows call in flight names no service (Sprint 211's stop)
    let between_calls = Facts {
        stop: "HostRequest op 30: thread 8's stack grown to 0x1180dce5f0".into(),
        exits: BTreeMap::from([("hvc 8".to_string(), 779.0)]),
        exits_from: "the frozen host's run to the same stop",
        executed: Some(3_541_969),
        in_flight: Vec::new(),
        traced: 925,
        vcpus: 1,
        reference_ref: None,
    };
    let found = problems(&good, &reference, &between_calls);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("a SERVICE_UNIMPLEMENTED where no Windows call is in flight"),
        "{found:?}"
    );
}

/// A record of the batch run on two vCPUs (Sprint 367) carries the count on EXECUTION_STARTED and each measurement, and
/// is otherwise held as a one-vCPU record is: with its stop file's `vcpus` 2 it agrees; one that says nothing, as a
/// one-vCPU record does, is named at each event; and a one-vCPU run's record that says 2 is named.
#[test]
fn a_two_vcpu_record_carries_its_count() {
    let reference = w2m_events(&root().join(REFERENCE));
    let of = |kind: &str| reference.iter().find(|(k, _)| k == kind).unwrap().1.clone();
    let record = |vcpus: Value| {
        let mut started = of("EXECUTION_STARTED");
        started["vcpus"] = vcpus.clone();
        let mut m = of("MEASUREMENT_RECORDED");
        m["metric"] = "vm_exits".into();
        m["unit"] = "exits".into();
        m["variant"] = "hvc 8".into();
        m["value"] = 779.0.into();
        m["measurement_id"] = "frontier-643a6283510c-1-vm_exits-hvc_8".into();
        m["vcpus"] = vcpus;
        let mut comparison = of("COMPARISON_COMPLETED");
        comparison["target_execution_id"] = "frontier-643a6283510c-1".into();
        comparison["contract_version"] = CONTRACT_VERSION.into();
        vec![
            ("SESSION_INIT".to_string(), Value::Null),
            ("EXECUTION_STARTED".to_string(), started),
            ("MEASUREMENT_RECORDED".to_string(), m),
            (
                "EXECUTION_COMPLETED".to_string(),
                serde_json::json!({ "execution_id": "frontier-643a6283510c-1", "exit_status": "killed",
                    "guest_line_count": 0, "guest_trace": false, "trace_sha256": EMPTY,
                    "unobserved": "no guest-plane trace: the Rust host writes the traced images' calls, 925 rows" }),
            ),
            ("COMPARISON_COMPLETED".to_string(), comparison),
            ("SESSION_COMPLETED".to_string(), Value::Null),
        ]
    };
    let facts = |vcpus: u64| Facts {
        stop: "ReferenceEnd: the log holds the reference's 168 lines and the main thread its calls".into(),
        exits: BTreeMap::from([("hvc 8".to_string(), 779.0)]),
        exits_from: "the held stop file",
        executed: None,
        in_flight: Vec::new(),
        traced: 925,
        vcpus,
        reference_ref: None,
    };
    assert_eq!(problems(&record(2.into()), &reference, &facts(2)), Vec::<String>::new());
    assert_eq!(
        problems(&record(Value::Null), &reference, &facts(1)),
        Vec::<String>::new()
    );
    assert_eq!(
        problems(&record(Value::Null), &reference, &facts(2)),
        [
            "EXECUTION_STARTED: vcpus null where the run had 2 vCPUs",
            "MEASUREMENT_RECORDED frontier-643a6283510c-1-vm_exits-hvc_8: vcpus null where the run had 2 vCPUs"
        ]
    );
    assert_eq!(
        problems(&record(2.into()), &reference, &facts(1)),
        [
            "EXECUTION_STARTED: vcpus 2 where the run had 1 vCPUs",
            "MEASUREMENT_RECORDED frontier-643a6283510c-1-vm_exits-hvc_8: vcpus 2 where the run had 1 vCPUs"
        ]
    );
}

/// Card M's measuring runs' split (Sprint 386; `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` 347-361),
/// finer than vocabulary 0.14 carries: by host request class ("word"), by call site ("site"), by the service whose
/// bridge or C took the word ("service": the critical sections', SRW locks' and condition variables' among them), and
/// `GuestLock`'s serves ("lock"), each row prefixed by its record's directory under `store/runs/`. Written by this test
/// from the file `w2m-vm --game --runtime-word` wrote for each run, which `scripts/batch-run-record.sh --runtime-word`
/// keeps in the record's sidecar directory (`SPLIT_SIDECAR`), with `W2M_WRITE_RUNTIME_WORD_SPLIT` naming the records,
/// comma separated; read back otherwise.
const WORD_SPLIT: &str = "store/batch_run/runtime-word-split-2026-11-28.tsv";

/// A measuring record's own split, in its directory's `sidecar/`, which substrate keeps off the bus and out of the
/// record's frames, CRC and replay (substrate `src/substrate/record/sidecar.py`), its first line "# execution <id>".
const SPLIT_SIDECAR: &str = "sidecar/runtime-word.tsv";

/// A record's runtime word metrics, by (metric, holder or "all"), the value as written.
fn word_metrics(record: &Path) -> BTreeMap<(String, String), u64> {
    measurements(&w2m_events(record))
        .iter()
        .filter(|m| m["metric"].as_str().is_some_and(|s| s.starts_with("runtime_word_")))
        .map(|m| {
            let holder = m["holder"].as_str().unwrap_or("all").to_string();
            let value = m["value"].as_f64().unwrap().round() as u64;
            ((m["metric"].as_str().unwrap().to_string(), holder), value)
        })
        .collect()
}

/// Sprint 386 (the card's Emits): the stored split holds, for each of its records, the totals and the holders the
/// record's MEASUREMENT_RECORDED carries, value for value (the "total" and "holder" rows: the takings, and the holds' and
/// the waits' p50 and p99, a holder with no wait behind it carrying no wait on the record), and its class rows' holdings
/// sum to the host requests' holder's, so the finer split cannot drift from the record it was measured with.
#[test]
fn the_stored_runtime_word_split_holds_its_records_totals() {
    let root = root();
    if let Ok(names) = std::env::var("W2M_WRITE_RUNTIME_WORD_SPLIT") {
        let names: Vec<&str> = names.split(',').collect();
        let mut text = format!(
            "# Sprint 386, card M of docs/design-host-requests-off-the-runtime-word-2026-11-26.md: the game's batch run on two \
             vCPUs, timed, by scripts/batch-run-record.sh --vcpus 2 --runtime-word; the records {}; each row its record's \
             directory, then the split w2m-vm --game --runtime-word wrote beside it (crates/w2m_vm/src/bin/w2m-vm.rs \
             write_word_split): word, a host request class; site, a class and the runtime function w2m_host returned \
             into; service, the import whose bridge or C took the word; holder and total, the figures on the record; \
             lock, GuestLock's serves by kind; held to the records by crates/w2m_vm/tests/batch_record.rs\n",
            names.join(" ")
        );
        for name in &names {
            let file = root.join("store/runs").join(name).join(SPLIT_SIDECAR);
            for line in fs::read_to_string(&file).unwrap().lines() {
                if line.starts_with("# measure") {
                    text += &format!("# record\t{}\n", &line[2..]);
                } else if !line.starts_with('#') {
                    text += &format!("{name}\t{line}\n");
                }
            }
        }
        fs::write(root.join(WORD_SPLIT), text).unwrap();
    }
    let text = fs::read_to_string(root.join(WORD_SPLIT)).unwrap();
    let mut rows: BTreeMap<String, Vec<Vec<&str>>> = BTreeMap::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let cells: Vec<&str> = line.split('\t').collect();
        assert_eq!(cells.len(), 12, "{WORD_SPLIT}: a row of {} fields: {line}", cells.len());
        rows.entry(cells[0].to_string()).or_default().push(cells);
    }
    assert!(
        rows.len() >= 3,
        "{WORD_SPLIT} holds {} records, the card's three runs or more",
        rows.len()
    );
    for (name, rows) in &rows {
        // every row the record's own split's, line for line, and that split the record's execution's
        let record = root.join("store/runs").join(name);
        let source = fs::read_to_string(record.join(SPLIT_SIDECAR)).unwrap();
        let execution = w2m_events(&record)
            .iter()
            .find(|(k, _)| k == "EXECUTION_COMPLETED")
            .map(|(_, p)| p["execution_id"].as_str().unwrap().to_string());
        assert_eq!(
            source.lines().next().and_then(|l| l.strip_prefix("# execution ")),
            execution.as_deref(),
            "{name}: its {SPLIT_SIDECAR}'s execution against its record's"
        );
        let theirs: Vec<&str> = source.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(
            theirs.len(),
            rows.len(),
            "{name}: {WORD_SPLIT}'s rows against its {SPLIT_SIDECAR}'s"
        );
        for (k, (ours, theirs)) in rows.iter().zip(&theirs).enumerate() {
            assert_eq!(
                ours[1..].join("\t"),
                *theirs,
                "{name}: {WORD_SPLIT}'s row {k} of the record against its {SPLIT_SIDECAR}'s"
            );
        }
        let on_record = word_metrics(&record);
        let mut from_file = BTreeMap::new();
        let n = |s: &str| s.parse::<u64>().unwrap();
        for r in rows.iter().filter(|r| r[1] == "total" || r[1] == "holder") {
            let holder = if r[1] == "total" { "all" } else { r[2] };
            let mut put = |metric: &str, value: u64| {
                from_file.insert((metric.to_string(), holder.to_string()), value);
            };
            if r[1] == "total" {
                put("runtime_word_takings", n(r[3]));
            }
            put("runtime_word_hold_ns_p50", n(r[6]));
            put("runtime_word_hold_ns_p99", n(r[7]));
            if n(r[8]) > 0 {
                put("runtime_word_wait_ns_p50", n(r[9]));
                put("runtime_word_wait_ns_p99", n(r[10]));
            }
        }
        assert_eq!(
            from_file, on_record,
            "{name}: {WORD_SPLIT}'s totals and holders against its record's"
        );
        let classes: u64 = rows
            .iter()
            .filter(|r| r[1] == "word" && r[2] != "none" && r[2] != "any")
            .map(|r| n(r[3]))
            .sum();
        let requests = rows
            .iter()
            .find(|r| r[1] == "holder" && r[2] == "host_request")
            .map_or(0, |r| n(r[3]));
        assert_eq!(
            classes, requests,
            "{name}: the class rows' holdings against the host requests'"
        );
    }
}
