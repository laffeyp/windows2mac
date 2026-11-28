// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright (C) 2026 Peter Laffey
//! `family_known [ROOT [TABLE]]` (Sprint 221): what each runner run of the family index will ask of the Rust host, read from
//! the files before any run (the user's rule of 2026-10-29, "no searching for already knowable answers that you can
//! look up at once"; KIT_DIARY #87).
//!
//! The population is the gate's (plan step 4, "68 of 68 families"): every run `store/runs/family-runs.json` judged,
//! 273 in 68 families, each with the contract id and version its family record's COMPARISON_COMPLETED names, its
//! binary and the DLL beside it from `scripts/family_run.py`'s `Run`, the frozen host's data, stored in
//! `store/frozen_python/family-run-2026-10-29.tsv` when the Python left the tree (Sprint 226). For each
//! run it prints, tab-separated: the family, the run, the binary, the contract and version, the beside DLL as
//! "<name>:<sha256>" (its name alone where the run names no file, "-" where there is none), the imports no runtime
//! service answers (`service_for` is None: `hvc #9` at the call), the family's start options (`vm_inputs`, 2889-2902:
//! a JSON object of their values from Sprint 231, `START_KEYS`, "-" for none), and its row rule (the contract's
//! derivation or "raw", and its excluded rows' count), from Sprint 233 the excluded rows' names and the expected stop
//! (`Family.excluded`, `Family.expected_stop`); lists space-separated or "-". An import is not a call: a run
//! stops on one only if it calls it. `store/family_runs/known-2026-10-29.tsv`
//! holds the output; `tests/family_runs.rs` holds the file to it. From Sprint 369 the families that joined on the Rust
//! host follow the frozen index's 273 runs, from `store/family_runs/joined-2026-11-27.tsv` (`JOINED`), each run's binary
//! and contract named there, since the frozen index and extract hold the frozen host's families alone.
//!
//! From Sprint 378 a frozen family can be held to a contract re-taken on the laptop: a family that
//! `store/family_runs/retaken-2026-11-27.tsv` (`RETAKEN`) names prints every run with the contract version named there,
//! and the row rule that contract states, in place of its record's. `family_known ROOT TABLE` reads the table at TABLE
//! instead, for a test's fixture; the table refuses a row by what it names (`retaken`). From Sprint 383 a row's fourth
//! column, where it has one, is the start options the laptop run's session adds to the family's (the windows family's
//! laptop runs show the foreground held by another window), printed merged into the family's start.
//!
//! The extract was written by this binary's text reader from `family_run.py` at the tag frozen-python-2026-10-29, and the
//! table it gives was held equal to the stored one before the Python went. A column of the imported services whose C body refuses some argument form was tried and
//! dropped: it named `WriteFile` and `GetStdHandle` on all 273 runs, the 14 that conform among them, so it told no run
//! from another; whether a refused form is reached depends on the arguments, which only a run shows.

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    eprintln!("family_known runs on Apple silicon only, where the guest runtime's services are read");
    std::process::exit(2);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn main() {
    if let Err(why) = known::run() {
        eprintln!("family_known: {why}");
        std::process::exit(1);
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod known {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::Value;
    use w2m_vm::guest::service_for;

    /// A run of `family_run.py`: its binary, and the file beside it on the runner.
    struct Run {
        binary: String,
        dll: Option<String>,
    }

    /// The frozen host's families and runs, stored once from `scripts/family_run.py`'s text at the tag
    /// frozen-python-2026-10-29 (Sprint 226): the Python has left the tree, and its data is read here.
    const EXTRACT: &str = "store/frozen_python/family-run-2026-10-29.tsv";

    /// The extract's rows: `family <key> <beside DLL or -> <start options or -> [<excluded rows or -> <expected stop
    /// or ->]` and `run <id> <binary> <DLL or ->`; the last two family columns from Sprint 233, where a family has
    /// either.
    fn families(text: &str) -> Result<Families, String> {
        let dash = |s: &str| (s != "-").then(|| s.to_string());
        let (mut dll_names, mut runs, mut options) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let mut judged = BTreeMap::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            match line.split('\t').collect::<Vec<_>>()[..] {
                ["family", key, dll, start, ref rest @ ..] => {
                    if let Some(dll) = dash(dll) {
                        dll_names.insert(key.to_string(), dll);
                    }
                    if let Some(start) = dash(start) {
                        options.insert(key.to_string(), start_options(key, &start)?);
                    }
                    match rest {
                        [] => {}
                        [excluded, stop] => {
                            let names =
                                dash(excluded).map_or_else(Vec::new, |e| e.split(' ').map(str::to_string).collect());
                            judged.insert(key.to_string(), (names, dash(stop)));
                        }
                        _ => {
                            return Err(format!(
                                "{EXTRACT}: {key}'s row has {} columns, not 4 or 6",
                                4 + rest.len()
                            ));
                        }
                    }
                }
                ["run", id, binary, dll] => {
                    runs.insert(
                        id.to_string(),
                        Run {
                            binary: binary.to_string(),
                            dll: dash(dll),
                        },
                    );
                }
                _ => return Err(format!("{EXTRACT}: a row of neither form: {line:?}")),
            }
        }
        Ok(Families {
            dll_names,
            runs,
            options,
            judged,
        })
    }

    /// The start options `vm_inputs` gives a family's run (`family_run.py` 2889-2902 at the tag), each key the
    /// `Family` field it comes from (Sprint 231): `arguments` after the quoted module path, `environment` the block,
    /// `gui`, `foreground_held`, `instruction_clock`, and `output_file`, the file in the program's directory its rows
    /// are read from. `w2m-vm --start` takes the same object.
    const START_KEYS: [&str; 6] = [
        "arguments",
        "environment",
        "foreground_held",
        "gui",
        "instruction_clock",
        "output_file",
    ];

    /// A family's start options from the extract: a JSON object of `START_KEYS` only.
    fn start_options(family: &str, text: &str) -> Result<Value, String> {
        let options: Value = serde_json::from_str(text).map_err(|e| format!("{EXTRACT}: {family}'s start: {e}"))?;
        let keys = options
            .as_object()
            .ok_or(format!("{EXTRACT}: {family}'s start is not an object"))?;
        match keys.keys().find(|k| !START_KEYS.contains(&k.as_str())) {
            Some(k) => Err(format!(
                "{EXTRACT}: {family}'s start names {k}, which vm_inputs does not give"
            )),
            None => Ok(options),
        }
    }

    /// `family_run.py`'s families as the lookup reads them: each family's beside DLL and start options, every run by id.
    struct Families {
        dll_names: BTreeMap<String, String>,
        runs: BTreeMap<String, Run>,
        options: BTreeMap<String, Value>,
        /// each family's excluded rows (`Family.excluded`'s keys) and expected stop (`Family.expected_stop`)
        judged: BTreeMap<String, (Vec<String>, Option<String>)>,
    }

    /// The row rule a contract states: its derivation's name (`acceptance.derivation`, "scripts/family_run.py <name>:
    /// ...", the frozen host's, or from Sprint 383 "crates/w2m_vm/tests/family_runs.rs <name>: ...", a rule the Rust
    /// host's judge holds for a contract re-taken on the laptop) or "raw". Its excluded rows are the extract's, not the
    /// contract's text, whose reasons hold "; " too (Sprint 233: `windows.file.attributes`' 2 rows were counted 4).
    fn rule(root: &Path, contract: &str) -> Result<String, String> {
        let (id, version) = contract.split_once('@').ok_or(format!("{contract}: no version"))?;
        let path = root.join(format!("contracts/{id}/{version}.json"));
        let c: Value =
            serde_json::from_str(&fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        let derivation = c["acceptance"]["derivation"]
            .as_str()
            .and_then(|d| {
                d.strip_prefix("scripts/family_run.py ")
                    .or_else(|| d.strip_prefix("crates/w2m_vm/tests/family_runs.rs "))
            })
            .and_then(|d| d.split(':').next())
            .unwrap_or("raw");
        Ok(derivation.to_string())
    }

    /// The names (`s`) of the rows a contract's acceptance holds.
    fn rows_named(root: &Path, contract: &str) -> Result<BTreeSet<String>, String> {
        let (id, version) = contract.split_once('@').ok_or(format!("{contract}: no version"))?;
        let path = root.join(format!("contracts/{id}/{version}.json"));
        let c: Value =
            serde_json::from_str(&fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(c["acceptance"]["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r["s"].as_str().map(str::to_string))
            .collect())
    }

    /// The contract id and version a family record's first COMPARISON_COMPLETED names.
    fn contract(root: &Path, record: &str) -> Result<String, String> {
        let dir = root.join(record);
        let mut segments: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("events-"))
            })
            .collect();
        segments.sort();
        for s in segments {
            let text = fs::read_to_string(&s).map_err(|e| format!("{}: {e}", s.display()))?;
            for line in text.lines() {
                let Ok(v) = serde_json::from_str::<Value>(line) else {
                    continue;
                };
                if v["kind"] == "COMPARISON_COMPLETED" {
                    let p = &v["payload"];
                    return Ok(format!(
                        "{}@{}",
                        p["contract_id"].as_str().unwrap_or("?"),
                        p["contract_version"].as_str().unwrap_or("?")
                    ));
                }
            }
        }
        Err(format!("{record}: no COMPARISON_COMPLETED"))
    }

    /// The families that joined the family runs on the Rust host, after the frozen index (Sprint 369): their runs, read
    /// after `store/runs/family-runs.json`'s. The frozen extract and index hold the frozen host's families alone, and a
    /// family judged first here is no frozen host's data. Rows: family, run, binary, contract@version, the beside DLL
    /// as "<name>:<sha256>" or "-", the start options or "-"; no excluded rows and no expected stop.
    const JOINED: &str = "store/family_runs/joined-2026-11-27.tsv";

    /// A joined run as `run` prints it: (family, run, binary, contract, beside, start).
    fn joined(text: &str) -> Result<Vec<[String; 6]>, String> {
        text.lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| match l.split('\t').collect::<Vec<_>>()[..] {
                [f, r, b, c, d, s] => Ok([f, r, b, c, d, s].map(str::to_string)),
                _ => Err(format!("{JOINED}: a row of 6 columns, not {l:?}")),
            })
            .collect()
    }

    /// The frozen families held to a contract re-taken on the laptop (Sprint 378). Rows: family, contract@version, the
    /// laptop run whose rows that contract holds; from Sprint 383 a fourth column where the laptop run's start differs
    /// from the family's, a JSON object of `START_KEYS` the laptop's session sets, added to the family's start options.
    const RETAKEN: &str = "store/family_runs/retaken-2026-11-27.tsv";

    /// A re-taken family's contract and the start options its laptop run adds (an empty object for none).
    struct Retaken {
        contract: String,
        start: serde_json::Map<String, Value>,
    }

    /// The re-taken contract of each family `table` names, checked against the frozen index's families and the
    /// contract each one's record names (`recorded`). A row is refused naming what it names wrongly: a family the index
    /// lacks, a contract file that does not exist, a contract other than the record's, a run that is not a stored
    /// laptop run, a family already named, or (Sprint 383) a start that is no object of `START_KEYS`.
    fn retaken(
        root: &Path,
        table: &Path,
        text: &str,
        recorded: &BTreeMap<String, String>,
    ) -> Result<BTreeMap<String, Retaken>, String> {
        let at = table.display();
        let mut out = BTreeMap::new();
        for l in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let (family, contract, run, start) = match l.split('\t').collect::<Vec<_>>()[..] {
                [family, contract, run] => (family, contract, run, None),
                [family, contract, run, start] => (family, contract, run, Some(start)),
                _ => return Err(format!("{at}: a row of 3 or 4 columns, not {l:?}")),
            };
            let start = match start {
                None => serde_json::Map::new(),
                Some(text) => match serde_json::from_str::<Value>(text) {
                    Ok(Value::Object(keys)) => match keys.keys().find(|k| !START_KEYS.contains(&k.as_str())) {
                        Some(k) => {
                            return Err(format!(
                                "{at}: {family}'s start names {k}, which vm_inputs does not give"
                            ));
                        }
                        None => keys,
                    },
                    _ => return Err(format!("{at}: {family}'s start {text} is not a JSON object")),
                },
            };
            let Some(theirs) = recorded.get(family) else {
                return Err(format!(
                    "{at}: {family} is no family of the frozen index (store/runs/family-runs.json)"
                ));
            };
            let (id, version) = contract
                .split_once('@')
                .ok_or(format!("{at}: {family}'s contract {contract} names no version"))?;
            let file = format!("contracts/{id}/{version}.json");
            if !root.join(&file).is_file() {
                return Err(format!("{at}: {family}'s contract {contract}: {file} does not exist"));
            }
            if theirs.split_once('@').map(|(i, _)| i) != Some(id) {
                return Err(format!(
                    "{at}: {family} re-taken under {id}, where its record names {theirs}"
                ));
            }
            let profile = format!("store/probe-runs/{run}/profile.txt");
            if !fs::read_to_string(root.join(&profile)).is_ok_and(|p| p.starts_with("laptop-")) {
                return Err(format!(
                    "{at}: {family}'s run {run} is no stored laptop run ({profile})"
                ));
            }
            let moved = Retaken {
                contract: contract.to_string(),
                start,
            };
            if out.insert(family.to_string(), moved).is_some() {
                return Err(format!("{at}: {family} named twice"));
            }
        }
        Ok(out)
    }

    /// An image's imports as "dll!name", delay imports included (`pe_image`'s `iat`).
    fn imports(path: &Path) -> Result<BTreeSet<String>, String> {
        let raw = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let pe = pe_image::parse(&raw, false).map_err(|e| format!("{}: {e:?}", path.display()))?;
        Ok(pe.iat.values().cloned().collect())
    }

    pub fn run() -> Result<(), String> {
        let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
        let read = |p: &str| fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"));
        let index: Value = serde_json::from_str(&read("store/runs/family-runs.json")?)
            .map_err(|e| format!("family-runs.json: {e}"))?;
        let Families {
            dll_names,
            runs: all_runs,
            options,
            judged: excluded_and_stops,
        } = families(&read(EXTRACT)?)?;
        let texts = guest_runtime::texts(&root)?;
        let services = guest_runtime::services::services(&texts)?;
        let list = |s: &BTreeSet<String>| {
            if s.is_empty() {
                "-".to_string()
            } else {
                s.iter().cloned().collect::<Vec<_>>().join(" ")
            }
        };
        // the imports no runtime service answers, the beside DLL's own left out
        let unserved_of = |asked: &BTreeSet<String>, beside: Option<&str>| -> BTreeSet<String> {
            asked
                .iter()
                .filter(|import| {
                    let (dll, function) = import.split_once('!').unwrap_or((import, ""));
                    beside != Some(dll.to_lowercase().as_str()) && service_for(&services, dll, function).is_none()
                })
                .cloned()
                .collect()
        };
        let index = index.as_object().ok_or("family-runs.json: not an object")?;
        // each frozen family's contract as its record names it, then as the re-taken table moves it (Sprint 378)
        let mut recorded = BTreeMap::new();
        for (family, entry) in index {
            let record = entry["record"].as_str().ok_or(format!("{family}: no record"))?;
            recorded.insert(family.clone(), contract(&root, record)?);
        }
        let table = std::env::args()
            .nth(2)
            .map_or_else(|| root.join(RETAKEN), PathBuf::from);
        let text = fs::read_to_string(&table).map_err(|e| format!("{}: {e}", table.display()))?;
        let moved = retaken(&root, &table, &text, &recorded)?;
        for (family, entry) in index {
            let contract = moved.get(family).map_or(&recorded[family], |m| &m.contract).clone();
            let (mut excluded, stop) = excluded_and_stops.get(family).cloned().unwrap_or_default();
            // a re-taken contract holds rows the frozen family excluded where the laptop's runs agree on them (Sprint
            // 384: file_attributes' trailing backslash, paths' x\CON), and those are judged: the extract's exclusions
            // stand for the rows it does not hold
            if moved.contains_key(family) {
                let held = rows_named(&root, &contract)?;
                excluded.retain(|x| !held.contains(x));
            }
            let rule = format!("{} excluded {}", rule(&root, &contract)?, excluded.len());
            let excluded = if excluded.is_empty() {
                "-".to_string()
            } else {
                excluded.join(" ")
            };
            let stop = stop.unwrap_or_else(|| "-".to_string());
            // the family's start, and from Sprint 383 what its laptop run's start adds
            let mut start = options.get(family).cloned();
            if let Some(added) = moved.get(family).map(|m| &m.start).filter(|s| !s.is_empty()) {
                let mut keys = match start {
                    Some(Value::Object(keys)) => keys,
                    _ => serde_json::Map::new(),
                };
                keys.extend(added.clone());
                start = Some(Value::Object(keys));
            }
            let start = start.map_or_else(|| "-".to_string(), |s| s.to_string());
            let dll_name = dll_names.get(family);
            let judged = entry["divergence"]
                .as_object()
                .ok_or(format!("{family}: no divergence"))?;
            for run_id in judged.keys() {
                let run = all_runs
                    .get(run_id)
                    .ok_or(format!("{family} run {run_id}: no run in {EXTRACT}"))?;
                let mut asked = imports(&root.join(format!("store/binaries/{}.exe", run.binary)))?;
                if let Some(dll) = &run.dll {
                    asked.extend(imports(&root.join(format!("store/binaries/{dll}.dll")))?);
                }
                let beside = dll_name.map(|n| n.to_lowercase());
                let unserved = unserved_of(&asked, beside.as_deref());
                let beside_file = match (dll_name, &run.dll) {
                    (Some(name), Some(sha)) => format!("{name}:{sha}"),
                    (Some(name), None) => name.clone(),
                    _ => "-".to_string(),
                };
                println!(
                    "{family}\t{run_id}\t{}\t{contract}\t{beside_file}\t{}\t{start}\t{rule}\t{excluded}\t{stop}",
                    run.binary,
                    list(&unserved),
                );
            }
        }
        // the families that joined on the Rust host (Sprint 369), after the frozen index's, in the list's order
        for [family, run_id, binary, contract, beside, start] in joined(&read(JOINED)?)? {
            let mut asked = imports(&root.join(format!("store/binaries/{binary}.exe")))?;
            if let Some((_, sha)) = beside.split_once(':') {
                asked.extend(imports(&root.join(format!("store/binaries/{sha}.dll")))?);
            }
            let name = (beside != "-").then(|| beside.split(':').next().unwrap_or("").to_lowercase());
            let unserved = unserved_of(&asked, name.as_deref());
            let rule = rule(&root, &contract)?;
            println!(
                "{family}\t{run_id}\t{binary}\t{contract}\t{beside}\t{}\t{start}\t{rule} excluded 0\t-\t-",
                list(&unserved),
            );
        }
        Ok(())
    }
}
