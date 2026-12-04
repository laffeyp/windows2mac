// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright (C) 2026 Peter Laffey
//! `signal_report NNN [--write] [--backfill YYYY-MM-DD] [--root DIR]`, and `signal_report --check [--root DIR]`
//! (Sprint 127). A sprint's Signal Report from its records, in the kit's template (`sdd-kit-3/templates/
//! SIGNAL_REPORT.md`), as `scripts/signal_report.py` wrote it from Sprint 111: the card's scope, the sprint's commits,
//! the signal trace, and the card's Emits checked tag by tag against what fired. The self-grade and the Rubber Duck
//! observations are the BLACKBOARD tail entry's, which it cites.
//!
//! A record belongs to sprint NNN when its first frame's baseline names, as `w2m_commit`, a commit whose subject
//! begins "Sprint NNN"; or, when its baseline names no commit (`substrate run --file`), when one of those commits added
//! it. Records are read here, frame by frame (`events-*.jsonl`, one JSON object a line), for their first frame and the
//! count of each kind; each single record's prose is `substrate narrate`'s; a frame's integrity is
//! `substrate replay`'s, which the gates run over every record.
//!
//! From Sprint 334 a sprint closes in its work commit, and its report is written before that commit exists: the report
//! leaves that commit out of its list and counts the records it adds, from the working tree while the close is
//! prepared (Sprint 340).
//!
//! `--check` fails when a sprint from 108 on whose card says `status: done` has no report: the reports stopped
//! unnoticed after 048, around 108, and after 122 (hand-author log 2026-10-24). From Sprint 340 it also fails a closed
//! sprint's report that differs from its regeneration (from 334) or shows a declared tag NOT FIRED (from 340).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::Value;

/// Prefixes of records made by the hundred a sprint: counted, not narrated one by one.
const GROUPED: [&str; 2] = ["class-", "family-"];
/// The first sprint whose close owes a report (108 to 110 were written at 111; hand-author log 2026-10-17).
const FIRST_REPORTED_SPRINT: u32 = 108;
/// A narrated line is cut to this many characters, as the Python report cut it.
const NARRATION_WIDTH: usize = 220;

/// Counts in the order each key was first seen, as Python's Counter keeps them.
#[derive(Default)]
struct Counts(Vec<(String, u64)>);

impl Counts {
    fn add(&mut self, key: &str, n: u64) {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some((_, c)) => *c += n,
            None => self.0.push((key.to_string(), n)),
        }
    }

    fn get(&self, key: &str) -> u64 {
        self.0.iter().find(|(k, _)| k == key).map_or(0, |(_, c)| *c)
    }
}

/// One record's frames, in seq order: sealed segments by number, then the open one. A line that is not a JSON object
/// (a torn tail) ends the segment, as substrate's reader stops at it.
fn frames(record: &Path) -> Vec<Value> {
    let mut sealed = Vec::new();
    let mut open = Vec::new();
    for entry in fs::read_dir(record).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("events-") && name.ends_with(".open.jsonl") {
            open.push(entry.path());
        } else if name.starts_with("events-") && name.ends_with(".jsonl") {
            sealed.push(entry.path());
        }
    }
    sealed.sort();
    open.sort();
    let mut out = Vec::new();
    for segment in sealed.into_iter().chain(open) {
        let Ok(text) = fs::read_to_string(&segment) else {
            continue;
        };
        for line in text.split_terminator('\n') {
            match serde_json::from_str::<Value>(line) {
                Ok(v) if v.is_object() => out.push(v),
                _ => break,
            }
        }
    }
    out
}

/// The record's first frame, if it is seq 0. Reads one line of the first segment only: 38,580 records on 2026-10-24.
fn first_frame(record: &Path) -> Option<Value> {
    let mut segments: Vec<PathBuf> = fs::read_dir(record)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("events-") && n.ends_with(".jsonl"))
        })
        .collect();
    // sealed before open: `events-000001.jsonl` sorts after `events-000001.open.jsonl`, so order by sealed-ness first
    segments.sort_by_key(|p| (p.to_string_lossy().ends_with(".open.jsonl"), p.clone()));
    let text = fs::read(segments.first()?).ok()?;
    let end = text.iter().position(|&b| b == b'\n')?;
    let frame: Value = serde_json::from_slice(&text[..end]).ok()?;
    (frame.get("seq").and_then(Value::as_i64) == Some(0)).then_some(frame)
}

fn baseline_commit(record: &Path) -> Option<String> {
    first_frame(record)?
        .pointer("/payload/baseline/w2m_commit")
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// True when `text` at byte `at` is not preceded by a word character and the match of length `len` is not followed by
/// one: Python's `\b` around a name of word characters.
fn whole_word_at(text: &str, at: usize, len: usize) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    !text[..at].chars().next_back().is_some_and(word) && !text[at + len..].chars().next().is_some_and(word)
}

fn names_whole(text: &str, name: &str) -> bool {
    text.match_indices(name)
        .any(|(at, _)| whole_word_at(text, at, name.len()))
}

/// Full sha and subject of every commit whose subject begins "Sprint NNN", in `git log --all` order.
fn sprint_commits(root: &Path, n: u32) -> Result<Vec<(String, String)>, String> {
    let prefix = format!("Sprint {n:03}");
    Ok(git(root, &["log", "--all", "--format=%H%x09%s"])?
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(_, s)| s.starts_with(&prefix) && whole_word_at(s, 0, prefix.len()))
        .map(|(h, s)| (h.to_string(), s.to_string()))
        .collect())
}

/// The record directories under store/runs that any of `commits` added.
fn added_records(root: &Path, commits: &[(String, String)]) -> Result<BTreeSet<String>, String> {
    let mut out = BTreeSet::new();
    for (sha, _) in commits {
        for path in git(
            root,
            &[
                "show",
                "--name-only",
                "--diff-filter=A",
                "--format=",
                sha,
                "--",
                "store/runs",
            ],
        )?
        .lines()
        {
            out.extend(record_name(path));
        }
    }
    Ok(out)
}

/// The record directory a path under store/runs is in, by name.
fn record_name(path: &str) -> Option<String> {
    path.strip_prefix("store/runs/")
        .and_then(|p| p.split('/').next())
        .map(str::to_string)
}

/// The record directories the working tree adds under store/runs over sprint `n`'s base, the previous sprint's close,
/// staged or untracked, as `binaries_unwalked` takes the change: what the commit that will hold sprint `n`'s close
/// adds (Sprint 340). With no previous close there is no base, and none.
fn working_tree_records(root: &Path, n: u32) -> Result<BTreeSet<String>, String> {
    let Some(base) = close_commit(root, n - 1) else {
        return Ok(BTreeSet::new());
    };
    let mut paths = git(
        root,
        &[
            "diff",
            "--name-only",
            "--diff-filter=A",
            "--no-renames",
            &base,
            "--",
            "store/runs",
        ],
    )?;
    paths.push_str(&git(
        root,
        &["ls-files", "--others", "--exclude-standard", "--", "store/runs"],
    )?);
    Ok(paths.lines().filter_map(record_name).collect())
}

/// Every record directory under store/runs with the commit its baseline names, read once: `--check` makes several
/// reports from them (38,706 records on 2026-11-25, about 2 s to read).
struct Runs(Vec<(PathBuf, Option<String>)>);

fn runs(root: &Path) -> Result<Runs, String> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root.join("store/runs"))
        .map_err(|e| format!("store/runs: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    Ok(Runs(
        dirs.into_iter()
            .map(|d| {
                let c = baseline_commit(&d);
                (d, c)
            })
            .collect(),
    ))
}

/// What a sprint's report is made from: the commits it lists, its records, and how many of those only the commit that
/// holds the report adds.
struct Sources {
    commits: Vec<(String, String)>,
    records: Vec<PathBuf>,
    held: usize,
}

/// Sprint `n`'s commits and records. A record is the sprint's when its baseline names one of the commits, or, naming
/// none, when one of them added it. From `FIRST_FOLDED_SPRINT` the report is written in the commit that closes the
/// sprint, its work commit, which cannot name itself (Sprint 340; reviewer-4's eleventh review, High 1): that commit is
/// left out of the list, and the records it adds are the sprint's, read from the commit once it is made and, while the
/// close is prepared on the working tree, from what the working tree adds, so the report reads the same before the
/// commit and after it.
fn sources(root: &Path, n: u32, runs: &Runs) -> Result<Sources, String> {
    let all = sprint_commits(root, n)?;
    let folded = n >= FIRST_FOLDED_SPRINT;
    let close = if folded { close_commit(root, n) } else { None };
    let commits: Vec<(String, String)> = all
        .into_iter()
        .filter(|(h, _)| close.as_deref() != Some(h.as_str()))
        .collect();
    let shas: BTreeSet<&str> = commits.iter().map(|(h, _)| h.as_str()).collect();
    let added = added_records(root, &commits)?;
    let holding = match (folded, &close) {
        (false, _) => BTreeSet::new(),
        (true, Some(c)) => added_records(root, &[(c.clone(), String::new())])?,
        (true, None) => working_tree_records(root, n)?,
    };
    let mut held = 0;
    let mut records = Vec::new();
    for (d, baseline) in &runs.0 {
        let name = d.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let ours = match baseline {
            Some(c) => shas.contains(c.as_str()),
            None if added.contains(name) => true,
            None => {
                let by_close = holding.contains(name);
                held += usize::from(by_close);
                by_close
            }
        };
        if ours {
            records.push(d.clone());
        }
    }
    Ok(Sources { commits, records, held })
}

/// The text under a heading, up to the next `## ` or `### ` heading, trimmed.
fn section(text: &str, heading: &str) -> String {
    let mut lines = text.split('\n');
    if !lines.by_ref().any(|l| l == heading) {
        return String::new();
    }
    let body: Vec<&str> = lines
        .take_while(|l| !(l.starts_with("## ") || l.starts_with("### ")))
        .collect();
    body.join("\n").trim().to_string()
}

fn vocabulary_tags(root: &Path) -> Result<BTreeSet<String>, String> {
    let read = |p: PathBuf| -> Result<Value, String> {
        serde_json::from_str(&fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?)
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let version = read(root.join("signals/rust-current.json"))?["version"]
        .as_str()
        .ok_or("signals/rust-current.json: no version")?
        .to_string();
    let vocab = read(root.join(format!("signals/{version}.json")))?;
    Ok(vocab["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .collect())
}

/// `1234567` -> `1,234,567`.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn emits_check(emits: &str, fired: &Counts, tags: &BTreeSet<String>) -> Vec<String> {
    let named: Vec<&String> = tags.iter().filter(|t| names_whole(emits, t)).collect();
    let mut lines: Vec<String> = named
        .iter()
        .map(|t| match fired.get(t) {
            0 => format!("- `{t}`: NOT FIRED"),
            n => format!("- `{t}`: fired {} time{}", thousands(n), if n > 1 { "s" } else { "" }),
        })
        .collect();
    let mut unnamed: Vec<&(String, u64)> = fired.0.iter().filter(|(t, _)| !named.contains(&t)).collect();
    unnamed.sort();
    if !unnamed.is_empty() {
        let list: Vec<String> = unnamed.iter().map(|(t, n)| format!("`{t}` ({n})")).collect();
        lines.push(format!("- fired, not named in Emits: {}", list.join(", ")));
    }
    if named.is_empty() && !fired.0.is_empty() {
        lines.push("- the card's Emits names no tag, and the sprint's records fired the ones above".to_string());
    }
    if named.is_empty() && fired.0.is_empty() {
        lines.push("- the card's Emits names no tag, and the sprint made no record".to_string());
    }
    lines
}

/// `substrate narrate` of one record: (seq, text) per beat, a beat's continuation lines joined back to it.
fn narrate(root: &Path, record: &Path) -> Result<Vec<(i64, String)>, String> {
    let out = Command::new("uv")
        .current_dir(root)
        .args(["run", "--quiet", "substrate", "narrate"])
        .arg(record)
        .output()
        .map_err(|e| format!("substrate narrate: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "substrate narrate {}: {}",
            record.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let mut beats: Vec<(i64, String)> = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).split_terminator('\n') {
        let parsed = line.strip_prefix("seq ").and_then(|rest| {
            let (seq, text) = rest.trim_start().split_once("  ")?;
            Some((seq.parse::<i64>().ok()?, text.to_string()))
        });
        match (parsed, beats.last_mut()) {
            (Some(beat), _) => beats.push(beat),
            (None, Some((_, text))) => {
                text.push('\n');
                text.push_str(line);
            }
            (None, None) => {
                return Err(format!(
                    "substrate narrate {}: unexpected line {line:?}",
                    record.display()
                ));
            }
        }
    }
    Ok(beats)
}

fn trace(root: &Path, records: &[PathBuf]) -> Result<(Vec<String>, Counts), String> {
    let mut lines = Vec::new();
    let mut fired = Counts::default();
    let mut groups: Vec<(String, Vec<&PathBuf>)> = Vec::new();
    for r in records {
        let name = r.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let key = GROUPED
            .iter()
            .find(|p| name.starts_with(**p))
            .map_or(name, |p| *p)
            .to_string();
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, rs)) => rs.push(r),
            None => groups.push((key, vec![r])),
        }
    }
    for (name, rs) in &groups {
        let grouped = GROUPED.contains(&name.as_str());
        let mut events = Counts::default();
        let (mut failed, mut unfinished) = (0, 0);
        let mut first_frames = Vec::new();
        for (i, r) in rs.iter().enumerate() {
            let fs = frames(r);
            let mut finalised = false;
            for f in &fs {
                match f["kind"].as_str().unwrap_or_default() {
                    "substrate.ProducerFailed" => failed += 1,
                    "substrate.RunFinalised" => finalised = true,
                    k if !k.starts_with("substrate.") => events.add(k, 1),
                    _ => {}
                }
            }
            unfinished += u64::from(!finalised);
            if i == 0 {
                first_frames = fs;
            }
        }
        for (k, n) in &events.0 {
            fired.add(k, *n);
        }
        let counted: Vec<String> = events.0.iter().map(|(k, v)| format!("{k} {v}")).collect();
        let head = if grouped {
            format!("{name}* {} records", rs.len())
        } else {
            name.clone()
        };
        lines.push(format!(
            "{head}: {}; producers failed {failed}; not finalised {unfinished}",
            counted.join(", ")
        ));
        if grouped {
            continue;
        }
        let time_of = |seq: i64| -> Option<f64> {
            first_frames
                .iter()
                .find(|f| f["seq"].as_i64() == Some(seq))
                .and_then(|f| f["t"].as_f64())
        };
        let kind_of = |seq: i64| -> &str {
            first_frames
                .iter()
                .find(|f| f["seq"].as_i64() == Some(seq))
                .and_then(|f| f["kind"].as_str())
                .unwrap_or_default()
        };
        let t0 = time_of(0).unwrap_or(0.0);
        let mut repeated = Counts::default();
        for (seq, text) in narrate(root, rs[0])? {
            let kind = kind_of(seq);
            if kind.starts_with("substrate.") {
                continue;
            }
            repeated.add(kind, 1);
            if repeated.get(kind) > 3 {
                continue;
            }
            let t = time_of(seq).ok_or_else(|| format!("{}: seq {seq} has no time", rs[0].display()))?;
            let cut: String = text.chars().take(NARRATION_WIDTH).collect();
            lines.push(format!("  t={:9.3}  {cut}", t - t0));
        }
        for (kind, n) in &repeated.0 {
            if *n > 3 {
                lines.push(format!("  ... {kind} {} more", n - 3));
            }
        }
    }
    Ok((lines, fired))
}

fn card_path(root: &Path, n: u32) -> Result<PathBuf, String> {
    let prefix = format!("sprint-{n:03}-");
    let mut cards: Vec<PathBuf> = fs::read_dir(root.join("sprints"))
        .map_err(|e| format!("sprints: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|f| f.to_str())
                .is_some_and(|f| f.starts_with(&prefix) && f.ends_with(".md"))
        })
        .collect();
    cards.sort();
    cards
        .into_iter()
        .next()
        .ok_or_else(|| format!("no card sprints/{prefix}*.md"))
}

fn quoted(text: &str) -> String {
    format!("> {}", text.replace('\n', "\n> "))
}

fn report(root: &Path, n: u32, backfill: Option<&str>, runs: &Runs) -> Result<String, String> {
    let card = fs::read_to_string(card_path(root, n)?).map_err(|e| e.to_string())?;
    let Sources { commits, records, held } = sources(root, n, runs)?;
    let (lines, fired) = trace(root, &records)?;
    let emits = section(&card, "### Emits");
    let title = card
        .lines()
        .next()
        .unwrap_or_default()
        .trim_start_matches(['#', ' '])
        .trim();
    let scope_section = section(&card, "## scope");
    let scope = scope_section.split("\n\n").next().unwrap_or_default();
    let when = match backfill {
        Some(date) => format!(" on {date}, after the sprint's close (hand-author log 2026-10-24),"),
        None => String::new(),
    };
    // the commit holding the report is named only when it adds a record, so a report whose close adds none reads as
    // before Sprint 340
    let adders = if held > 0 {
        "those commits or the commit that holds this report"
    } else {
        "those commits"
    };
    let mut out = vec![
        format!("# SIGNAL_REPORT — {title}"),
        String::new(),
        format!(
            "Made by `signal_report {n}`{when} from {} records under store/runs/ whose baseline names one of the sprint's {} \
             commits, or which {adders} added. The self-grade and the Rubber Duck observations are the BLACKBOARD tail \
             entry's for Sprint {n:03}.",
            records.len(),
            commits.len()
        ),
        String::new(),
        "## 1. Observed".to_string(),
        String::new(),
        "### scope_confirmation".to_string(),
        String::new(),
        quoted(scope),
        String::new(),
        "### work_performed".to_string(),
        String::new(),
    ];
    out.extend(
        commits
            .iter()
            .map(|(sha, subject)| format!("- {} {subject}", &sha[..9])),
    );
    out.extend([
        String::new(),
        "### signal_trace".to_string(),
        String::new(),
        "```".to_string(),
    ]);
    if lines.is_empty() {
        out.push("(no record)".to_string());
    }
    out.extend(lines);
    out.extend([
        "```".to_string(),
        String::new(),
        "### signal_trace_tags".to_string(),
        String::new(),
    ]);
    let mut tags: Vec<&String> = fired.0.iter().map(|(t, _)| t).collect();
    tags.sort();
    out.extend(tags.iter().map(|t| format!("- `{t}`")));
    out.extend([String::new(), "## 2. Expected".to_string(), String::new()]);
    out.push(quoted(if emits.is_empty() {
        "(the card has no Emits)"
    } else {
        &emits
    }));
    out.extend([
        String::new(),
        "## 3. Delta".to_string(),
        String::new(),
        "### emits_check".to_string(),
        String::new(),
    ]);
    out.extend(emits_check(&emits, &fired, &vocabulary_tags(root)?));
    out.extend([
        String::new(),
        "## 4. Hypothesis".to_string(),
        String::new(),
        format!("See the BLACKBOARD tail entry for Sprint {n:03}: its Rubber Duck Pass and close."),
        String::new(),
    ]);
    Ok(out.join("\n"))
}

/// Every sprint from 108 on whose card says `status: done` and has no report.
fn missing_reports(root: &Path) -> Result<Vec<u32>, String> {
    let mut missing = Vec::new();
    for entry in fs::read_dir(root.join("sprints"))
        .map_err(|e| format!("sprints: {e}"))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(n) = name
            .strip_prefix("sprint-")
            .and_then(|r| r.get(..3))
            .and_then(|d| d.parse::<u32>().ok())
        else {
            continue;
        };
        if n < FIRST_REPORTED_SPRINT || !name.ends_with(".md") {
            continue;
        }
        let card = fs::read_to_string(entry.path()).map_err(|e| e.to_string())?;
        let done = card.lines().any(|l| l.trim() == "status: done");
        if done && !root.join(format!("signal-reports/sprint-{n:03}-report.md")).exists() {
            missing.push(n);
        }
    }
    missing.sort_unstable();
    missing.dedup();
    Ok(missing)
}

/// The first sprint whose committed report `--check` regenerates and compares (Sprint 340; reviewer-4's eleventh
/// review, High 1): the first that closes in its work commit, where the fault began. Of the 232 reports from 108 to
/// 339, regenerated on 2026-11-25 with this generator, 227 differed: 208 only by a commit made after the report (its
/// close commit "Sprint N closed:", which it could not name), 15 (108-122) by the wording of `scripts/signal_report.py`,
/// 150's by a record Sprint 152 removed, 205's and 222's by annotations written into the report, and 337's by the
/// record its close added; from 334 on, 337's alone, which Sprint 340 regenerated.
const FIRST_REGENERATED_SPRINT: u32 = 334;

/// The first sprint whose report may show no tag its card's Emits names NOT FIRED (Sprint 340): of the reports from
/// 171 to 339, eleven showed 30 such lines (171, 210, 211, 214, 217, 218, 219, 223, 336, 337, 339), their records
/// made under a temporary root or `build/` or not at all, or the tag named in prose; 337's was the fault, regenerated;
/// 336's stands, its card's Emits annotated why its samples record is not kept; 339's is true, its record not made
/// (closed-partial).
const FIRST_FIRED_SPRINT: u32 = 340;

/// The sprints from `from` on whose card says `status: done` or `status: closed-partial`, by number.
fn closed_sprints(root: &Path, from: u32) -> Result<Vec<u32>, String> {
    let mut closed = Vec::new();
    for entry in fs::read_dir(root.join("sprints"))
        .map_err(|e| format!("sprints: {e}"))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(n) = name
            .strip_prefix("sprint-")
            .and_then(|r| r.get(..3))
            .and_then(|d| d.parse::<u32>().ok())
        else {
            continue;
        };
        if n < from || !name.ends_with(".md") {
            continue;
        }
        let card = fs::read_to_string(entry.path()).map_err(|e| e.to_string())?;
        if card
            .lines()
            .any(|l| matches!(l.trim(), "status: done" | "status: closed-partial"))
        {
            closed.push(n);
        }
    }
    closed.sort_unstable();
    closed.dedup();
    Ok(closed)
}

/// Each tag a closed sprint's report from `FIRST_FIRED_SPRINT` shows NOT FIRED, named: `emits_check` writes NOT
/// FIRED only for a tag the card's Emits names, and `AGENTS.md`'s signal contract has every such tag fire (Sprint 340).
fn not_fired(root: &Path) -> Result<Vec<String>, String> {
    let mut wrong = Vec::new();
    for n in closed_sprints(root, FIRST_FIRED_SPRINT)? {
        let path = format!("signal-reports/sprint-{n:03}-report.md");
        let Ok(text) = fs::read_to_string(root.join(&path)) else {
            continue;
        };
        for line in text.lines() {
            if let Some(tag) = line.strip_prefix("- `").and_then(|l| l.strip_suffix("`: NOT FIRED")) {
                wrong.push(format!(
                    "sprint {n:03}: its card's Emits names {tag}, and {path} shows it NOT FIRED"
                ));
            }
        }
    }
    Ok(wrong)
}

/// Each closed sprint's report from `FIRST_REGENERATED_SPRINT` that differs from `signal_report N` made now from the
/// tree, named with its first differing line (Sprint 340: 337's report as committed read "from 0 records" and its four
/// declared tags NOT FIRED, made before the commit that added its record). A missing report is `missing_reports`'.
fn stale_reports(root: &Path) -> Result<Vec<String>, String> {
    let sprints = closed_sprints(root, FIRST_REGENERATED_SPRINT)?;
    let mut wrong = Vec::new();
    let mut read: Option<Runs> = None;
    for n in sprints {
        let path = format!("signal-reports/sprint-{n:03}-report.md");
        let Ok(kept) = fs::read_to_string(root.join(&path)) else {
            continue;
        };
        let runs = match &read {
            Some(r) => r,
            None => read.insert(runs(root)?),
        };
        let made = report(root, n, None, runs)?;
        if made != kept {
            let (a, b): (Vec<&str>, Vec<&str>) = (kept.split('\n').collect(), made.split('\n').collect());
            let line = a
                .iter()
                .zip(&b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()))
                + 1;
            wrong.push(format!(
                "sprint {n:03}: {path} differs from its regeneration, `signal_report {n}`, first at line {line}"
            ));
        }
    }
    Ok(wrong)
}

/// The first sprint whose closed tail entry must name a passing run `scripts/gates.sh` kept (Sprint 179).
const FIRST_GATES_HELD_SPRINT: u32 = 179;

/// The first sprint whose closed tail entry must name a kept run of its own sprint, `gates.sh`'s fourth column (Sprint
/// 184; reviewer-2's Medium 3 of its review of 178-181: a seconds count alone can match another sprint's run).
const FIRST_GATES_BOUND_SPRINT: u32 = 184;

/// The first sprint whose closed entry's gates run must have tested its work commit's trees (Sprint 187).
const FIRST_TREE_BOUND_SPRINT: u32 = 187;

/// The passing gates runs `scripts/gates.sh` keeps, tracked from Sprint 187 (until then `build/gates-passes.txt`).
const PASSES: &str = "store/gates/passes.tsv";

/// The first sprint whose named plants must show their judge's failure in its result (Sprint 171).
const FIRST_QUOTED_PLANT_SPRINT: u32 = 171;

/// Sprints from 171 marked done whose card's observation contract names a planted fault and whose result section has
/// no line that names a plant and quotes, in double quotes, what its judge printed (Sprint 171; reviewer-2's Medium 4 of
/// 2026-10-28: plants recorded without reaching their judge, after KIT_DIARY's H5 said a lesson needs a check).
fn unquoted_plants(root: &Path) -> Result<Vec<u32>, String> {
    let mut unquoted = Vec::new();
    for entry in fs::read_dir(root.join("sprints"))
        .map_err(|e| format!("sprints: {e}"))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(n) = name
            .strip_prefix("sprint-")
            .and_then(|r| r.get(..3))
            .and_then(|d| d.parse::<u32>().ok())
        else {
            continue;
        };
        if n < FIRST_QUOTED_PLANT_SPRINT || !name.ends_with(".md") {
            continue;
        }
        let card = fs::read_to_string(entry.path()).map_err(|e| e.to_string())?;
        if !card.lines().any(|l| l.trim() == "status: done") {
            continue;
        }
        let contract = section(&card, "## observation contract").to_lowercase();
        if !contract.contains("planted fault") {
            continue;
        }
        // a card that numbers its plants needs a quoted judge line for each number (Sprint 176); one that does not,
        // a quoted line for any plant (Sprint 171)
        if !numbered_plants(&section(&card, "## observation contract")).is_empty() {
            if !unquoted_numbers(&card).is_empty() {
                unquoted.push(n);
            }
            continue;
        }
        let result = section(&card, "## result");
        let quoted = result.lines().any(|l| {
            let lower = l.to_lowercase();
            lower.contains("plant") && l.split('"').nth(1).is_some_and(|q| q.trim().len() >= 3)
        });
        if !quoted {
            unquoted.push(n);
        }
    }
    unquoted.sort_unstable();
    unquoted.dedup();
    Ok(unquoted)
}

/// The plants a card's observation contract numbers: "(1)", "(2)" in its "Planted faults" bullet (Sprint 176;
/// reviewer-2's Medium 3 of 2026-10-28: the rule passed a card whose one plant of two was quoted). Plants count from
/// 1; a "(0)" is a value the text names, as card 247's "the frequency slot unwritten (0)".
fn numbered_plants(contract: &str) -> BTreeSet<u32> {
    let Some(at) = contract.find("Planted faults") else {
        return BTreeSet::new();
    };
    let bullet = contract[at..].split("\n- ").next().unwrap_or("");
    bullet
        .split('(')
        .skip(1)
        .filter_map(|p| p.split_once(')').and_then(|(n, _)| n.parse::<u32>().ok()))
        .filter(|n| *n >= 1)
        .collect()
}

/// Text in double quotes of 3 or more characters: a judge's line quoted.
fn quotes(text: &str) -> bool {
    text.split('"').skip(1).step_by(2).any(|q| q.trim().len() >= 3)
}

/// The numbered plants whose result bullet ("- **Plant k**") is missing or quotes no judge. A bullet that says its plant
/// reached no judge counts only if a quote follows that phrase: the replacement plant's failure (Sprint 173's plant 2).
fn unquoted_numbers(card: &str) -> Vec<u32> {
    let numbers = numbered_plants(&section(card, "## observation contract"));
    let result = section(card, "## result");
    let bullets: Vec<&str> = result.split("\n- ").collect();
    numbers
        .into_iter()
        .filter(|k| {
            let head = format!("**plant {k}");
            let Some(b) = bullets
                .iter()
                .find(|b| b.trim_start_matches("- ").to_lowercase().starts_with(&head))
            else {
                return true;
            };
            match b.to_lowercase().find("reached no judge") {
                Some(i) => !quotes(&b[i..]),
                None => !quotes(b),
            }
        })
        .collect()
}

/// BLACKBOARD tail entries headed "### Sprint NNN (<date>, closed)" whose card is not `status: done`, or which hold an
/// unfilled GATES-LINE or CI-LINE (Sprint 176; reviewer-2's Medium 6 of 2026-10-28: Sprints 174 and 175 headed their
/// entries closed before their gates exited). An entry headed "closed-partial" needs its card `status: closed-partial`,
/// and a Deferred entry tagged "(Sprint N, partial)" needs card N so (Sprint 184; reviewer-2's Medium 2 of its review of
/// 178-181: Sprint 178 closed partial under a "closed" status). Without the tracked passes file the gates rule fails,
/// on CI too (Sprint 187: the file is committed and CI fetches the whole history), and from Sprint 187 a closed entry's
/// run must have tested its work commit's trees.
fn closed_too_early(root: &Path) -> Result<Vec<String>, String> {
    let board = fs::read_to_string(root.join("BLACKBOARD.md")).map_err(|e| format!("BLACKBOARD.md: {e}"))?;
    let tail = board
        .split("\n## Sprint tail\n")
        .nth(1)
        .ok_or("BLACKBOARD.md: no ## Sprint tail")?;
    let cards: Vec<(String, PathBuf)> = fs::read_dir(root.join("sprints"))
        .map_err(|e| format!("sprints: {e}"))?
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
        .collect();
    let mut wrong = Vec::new();
    // the passing gates runs `scripts/gates.sh` keeps (Sprint 179), tracked from Sprint 187, so CI and a fresh clone
    // read them (reviewer-2's Medium 2 of its review of 182-184)
    let passes = fs::read_to_string(root.join(PASSES)).ok();
    let ci = fs::read_to_string(root.join(CI_RUNS)).ok();
    let mut gates_unread = false;
    let card_status = |n: u32| -> Result<Option<String>, String> {
        let prefix = format!("sprint-{n:03}-");
        match cards.iter().find(|(name, _)| name.starts_with(&prefix)) {
            Some((_, path)) => Ok(fs::read_to_string(path)
                .map_err(|e| e.to_string())?
                .lines()
                .find_map(|l| l.trim().strip_prefix("status: ").map(str::to_string))),
            None => Ok(None),
        }
    };
    let card_done = |n: u32| -> Result<bool, String> { Ok(card_status(n)?.as_deref() == Some("done")) };
    for entry in tail.split("\n### Sprint ").skip(1) {
        let (head, body) = entry.split_once('\n').unwrap_or((entry, ""));
        let Some(n) = head.get(..3).and_then(|d| d.parse::<u32>().ok()) else {
            continue;
        };
        let partial = head.ends_with(", closed-partial)");
        if partial && card_status(n)?.as_deref() != Some("closed-partial") {
            wrong.push(format!(
                "sprint {n:03}: its tail entry is headed closed-partial and its card is not closed-partial"
            ));
        }
        if !head.ends_with(", closed)") && !partial {
            // a card marked done before its tail entry is headed closed (Sprint 179; reviewer-2's Medium 3)
            if card_done(n)? {
                wrong.push(format!(
                    "sprint {n:03}: its card is done and its tail entry is not headed closed"
                ));
            }
            continue;
        }
        let body = body.split("\n\n").next().unwrap_or("");
        // a closed entry's gates line names a run `gates.sh` kept (from Sprint 179), of its own sprint (from 184)
        if n >= FIRST_GATES_HELD_SPRINT {
            match &passes {
                None => gates_unread = true,
                Some(passes) => {
                    let named = body.find("exit 0 in ").and_then(|i| {
                        let rest = &body[i + "exit 0 in ".len()..];
                        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                        (!digits.is_empty() && rest[digits.len()..].starts_with(" s"))
                            .then(|| format!("exit 0 in {digits} s"))
                    });
                    let sprint = format!("sprint {n:03}");
                    let kept = |run: &str| {
                        passes.lines().find(|l| {
                            let cols: Vec<&str> = l.split('\t').collect();
                            cols.first() == Some(&run)
                                && (n < FIRST_GATES_BOUND_SPRINT || cols.get(3) == Some(&sprint.as_str()))
                        })
                    };
                    match named {
                        Some(run) if kept(&run).is_some() => {
                            // from Sprint 187 the run's trees are the work commit's (column 7)
                            if n >= FIRST_TREE_BOUND_SPRINT
                                && let Some(w) = trees_moved(root, n, kept(&run).unwrap())?
                            {
                                wrong.push(w);
                            }
                            // from Sprint 273 the run selected its gates from the sprint's change: its base is the
                            // previous sprint's close
                            if n >= FIRST_BASED_SPRINT
                                && let Some(w) =
                                    base_problem(n, kept(&run).unwrap(), close_commit(root, n - 1).as_deref())
                            {
                                wrong.push(w);
                            }
                            // from Sprint 192 its close commit changes bookkeeping only, and its claim of the
                            // multi-vCPU stage is the stage's record
                            if n >= FIRST_CLOSE_BOUND_SPRINT {
                                wrong.extend(close_moved(root, n)?);
                                if n >= FIRST_STAGED_SPRINT {
                                    wrong.extend(multi_vcpu_staged(root, n, body, kept(&run).unwrap()));
                                } else if n >= FIRST_WALKED_SPRINT {
                                    wrong.extend(multi_vcpu_count(root, n, body, kept(&run).unwrap()));
                                } else {
                                    wrong.extend(multi_vcpu_claim(root, n, body));
                                }
                            }
                            // from Sprint 195 every commit between its card and the next card is its card, its work
                            // or its close
                            if n >= FIRST_WALKED_SPRINT {
                                wrong.extend(commits_walked(root, n)?);
                            }
                        }
                        Some(run) if n >= FIRST_GATES_BOUND_SPRINT && kept_any(passes, &run) => wrong.push(format!(
                            "sprint {n:03}: its tail entry names \"{run}\", which {PASSES} holds for another sprint"
                        )),
                        Some(run) => wrong.push(format!(
                            "sprint {n:03}: its tail entry names \"{run}\", which {PASSES} does not hold"
                        )),
                        None => wrong.push(format!(
                            "sprint {n:03}: its tail entry names no gates run (\"exit 0 in N s\")"
                        )),
                    }
                }
            }
        }
        // from Sprint 254 a binary the sprint adds comes with its walk fixture entry (Sprint 333)
        if n >= FIRST_WALK_FIXTURE_SPRINT {
            wrong.extend(binaries_unwalked(root, n)?);
        }
        // from Sprint 199 the entry's quoted `sed` commands are held to what they do (Sprint 200)
        if n >= FIRST_QUOTED_EDIT_SPRINT {
            wrong.extend(quoted_edits(n, body));
        }
        // from Sprint 199 the run a later entry cites for this sprint's close concluded success, or this entry names
        // it failed (Sprint 212)
        if n >= FIRST_CI_HELD_SPRINT {
            let close = close_commit(root, n);
            let holds_close = |head: &str| -> Option<bool> {
                let close = close.as_deref()?;
                std::process::Command::new("git")
                    .args(["merge-base", "--is-ancestor", close, head])
                    .current_dir(root)
                    .status()
                    .ok()
                    .map(|s| s.success())
            };
            wrong.extend(ci_held(n, body, tail, ci.as_deref(), &holds_close));
        }
        for token in ["GATES-LINE", "CI-LINE"] {
            if body.contains(token) {
                wrong.push(format!(
                    "sprint {n:03}: its tail entry is headed closed and holds {token}"
                ));
            }
        }
        if !partial && !card_done(n)? {
            wrong.push(format!(
                "sprint {n:03}: its tail entry is headed closed and its card is not done"
            ));
        }
    }
    if gates_unread {
        wrong.push(format!(
            "{PASSES} does not exist: no closed entry's gates run can be read"
        ));
    }
    // a Deferred entry tagged "(Sprint N, partial)" names a partial close (Sprint 184)
    let deferred = section(&board, "## Deferred");
    for piece in deferred.split("(Sprint ").skip(1) {
        let Some(n) = piece.split_once(", partial)").and_then(|(d, _)| d.parse::<u32>().ok()) else {
            continue;
        };
        if card_status(n)?.as_deref() != Some("closed-partial") {
            wrong.push(format!(
                "sprint {n:03}: a Deferred entry names it partial and its card is not closed-partial"
            ));
        }
    }
    Ok(wrong)
}

/// The counts of every image under `store/binaries/`, which `crates/image_walk/tests/fixtures.rs` compares with what
/// it walks there, an image with no entry failing the count.
const WALK_FIXTURE: &str = "store/translation-cache/walk-fixtures-2026-10-30.json";

/// The first sprint whose change is held to `WALK_FIXTURE`: Sprint 254 made it, and of the sprints since only 331
/// added a binary, its entry after its first gates run failed on the count (Sprint 333; reviewer-4's Low 1 at its
/// fifth review, Sprint 331).
const FIRST_WALK_FIXTURE_SPRINT: u32 = 254;

/// Each file sprint `n`'s change adds under `store/binaries/` while `WALK_FIXTURE` is unchanged, named. The change runs
/// from the previous sprint's close to this one's, or, while this close is not yet committed, to the working tree and
/// its new files, as `scripts/gates.sh` takes it; with no previous close there is nothing to take it from, and
/// `base_problem` names that from Sprint 273.
fn binaries_unwalked(root: &Path, n: u32) -> Result<Vec<String>, String> {
    let Some(base) = close_commit(root, n - 1) else {
        return Ok(Vec::new());
    };
    let changed = match close_commit(root, n) {
        Some(close) => git(root, &["diff", "--name-status", "--no-renames", &base, &close])?,
        None => {
            let mut changed = git(root, &["diff", "--name-status", "--no-renames", &base])?;
            for path in git(root, &["ls-files", "--others", "--exclude-standard"])?.lines() {
                changed.push_str(&format!("A\t{path}\n"));
            }
            changed
        }
    };
    let rows: Vec<(&str, &str)> = changed.lines().filter_map(|l| l.split_once('\t')).collect();
    if rows.iter().any(|(_, path)| *path == WALK_FIXTURE) {
        return Ok(Vec::new());
    }
    Ok(rows
        .iter()
        .filter(|(status, path)| *status == "A" && path.starts_with("store/binaries/"))
        .map(|(_, path)| {
            format!(
                "sprint {n:03}: its change adds {path} and leaves {WALK_FIXTURE} unchanged, so image_walk's count fails"
            )
        })
        .collect())
}

/// The CI runs read with `gh run view` (run id, head, conclusion, time read), tracked from Sprint 212.
const CI_RUNS: &str = "store/gates/ci.tsv";
/// The first sprint whose close is held to its CI run's conclusion (Sprint 212; reviewer-3's High 2 of its review of
/// Sprint 211: Sprint 210 stood closed on a failed run, read once from a watch's trailing `echo`).
const FIRST_CI_HELD_SPRINT: u32 = 199;

/// Sprint `n`'s close against its CI run: the run a later tail entry cites as "Sprint N's CI run <id>" (or "(<id>")
/// must be in `ci`, a run of the `ci` workflow whose head holds the sprint's close (`holds_close`: Some(false) when it
/// does not; Sprint 216, reviewer-3's Medium 3 of its review of 212-214; None when no close commit is found, named
/// from Sprint 232), and conclude success, or the clause of
/// `body`, the sprint's own entry, that names the run says "failed". No later entry citing a run: the close's CI is
/// pending, and nothing is held yet. WORKING_AGREEMENT's "CI on the closing commit".
fn ci_held(
    n: u32,
    body: &str,
    tail: &str,
    ci: Option<&str>,
    holds_close: &dyn Fn(&str) -> Option<bool>,
) -> Vec<String> {
    let cited = format!("Sprint {n}'s CI run ");
    let Some(at) = tail.find(&cited) else {
        return Vec::new();
    };
    let digits: String = tail[at + cited.len()..]
        .trim_start_matches('(')
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    if digits.is_empty() {
        return vec![format!(
            "sprint {n:03}: a later entry cites its CI run without the run's id"
        )];
    }
    let Some(ci) = ci else {
        return vec![format!(
            "{CI_RUNS} does not exist: sprint {n:03}'s CI run {digits} cannot be read"
        )];
    };
    let Some(cols) = ci
        .lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .find(|c| c[0] == digits)
    else {
        return vec![format!(
            "sprint {n:03}: its CI run {digits} is not in {CI_RUNS} (`gh run view {digits} --json conclusion`)"
        )];
    };
    let mut wrong = Vec::new();
    if cols.get(4) != Some(&"ci") {
        wrong.push(format!(
            "sprint {n:03}: its CI run {digits} is of the workflow {:?}, not ci",
            cols.get(4).unwrap_or(&"")
        ));
    }
    let head = cols.get(1).copied().unwrap_or("");
    match holds_close(head) {
        Some(true) => {}
        Some(false) => wrong.push(format!(
            "sprint {n:03}: its CI run {digits} ran on {head}, which does not hold the sprint's close"
        )),
        // no close commit to hold the run to: named, not passed (Sprint 232; reviewer-3's Low 3 of its review of
        // 212-214)
        None => wrong.push(format!(
            "sprint {n:03}: its CI run {digits} is cited, and no commit \"Sprint {n} closed:\", or \"Sprint {n}: \" with \
             its card done, is found to hold it to"
        )),
    }
    // the waiver: the clause that names the run's id says it failed (clauses end at ";", ". " or ")")
    let waived = body
        .split([';', ')'])
        .flat_map(|c| c.split(". "))
        .any(|clause| clause.contains(&digits) && clause.contains("failed"));
    if cols.get(2) != Some(&"success") && !waived {
        wrong.push(format!(
            "sprint {n:03}: its tail entry is headed closed and its CI run {digits} concluded {}, which the entry does not \
             name",
            cols.get(2).unwrap_or(&"nothing")
        ));
    }
    wrong
}

/// Sprint `n`'s close commit, "Sprint N closed:" or "Sprint N closed-partial:", by `git log`; from
/// `FIRST_FOLDED_SPRINT`, when it has none, the newest "Sprint N: " commit whose tree holds card N done or
/// closed-partial, the work commit its close folds into (Sprint 333); None before it is made.
fn close_commit(root: &Path, n: u32) -> Option<String> {
    let log = git(root, &["log", "--format=%H%x09%s"]).ok()?;
    let commits: Vec<(&str, &str)> = log.lines().filter_map(|l| l.split_once('\t')).collect();
    if let Some((h, _)) = commits.iter().find(|(_, s)| is_close(s, n)) {
        return Some(h.to_string());
    }
    let work = format!("Sprint {n}: ");
    (n >= FIRST_FOLDED_SPRINT)
        .then(|| {
            commits
                .iter()
                .filter(|(_, s)| s.starts_with(&work))
                .find(|(h, _)| card_closed_in(root, h, n))
                .map(|(h, _)| h.to_string())
        })
        .flatten()
}

/// The first sprint that closes in its work commit, one commit "Sprint N: ..." holding the work, the card done, the
/// report, the tail entry and the gates' row (Sprint 333; the Decision "A sprint's close folds into its sprint's
/// commit", 2026-11-24, after the user's cut of 2026-10-16). Sprints through 333 closed in a commit of their own,
/// pushed and not rewritten; from this one a close apart from its work is named.
const FIRST_FOLDED_SPRINT: u32 = 334;

/// Whether `commit`'s tree holds sprint `n`'s card with `status: done` or `status: closed-partial`.
fn card_closed_in(root: &Path, commit: &str, n: u32) -> bool {
    let prefix = format!("sprints/sprint-{n:03}-");
    let Ok(names) = git(root, &["ls-tree", "--name-only", commit, "sprints/"]) else {
        return false;
    };
    names
        .lines()
        .filter(|p| p.starts_with(&prefix) && p.ends_with(".md"))
        .any(|p| {
            git(root, &["show", &format!("{commit}:{p}")]).is_ok_and(|card| {
                card.lines()
                    .any(|l| matches!(l.trim(), "status: done" | "status: closed-partial"))
            })
        })
}

/// The first sprint whose gates run must name the base it selected from, the previous sprint's close (Sprint 273;
/// reviewer-3's High 1 at 272, KIT_DIARY #111: the passes of 267 to 272 selected from the uncommitted bookkeeping, the
/// merge base with origin/main being the pushed work commit).
const FIRST_BASED_SPRINT: u32 = 273;

/// Why sprint `n`'s gates run, its row of `store/gates/passes.tsv`, does not name `previous_close` as its base (the
/// ninth column, `base=<commit>`), or None when it does.
fn base_problem(n: u32, pass: &str, previous_close: Option<&str>) -> Option<String> {
    let Some(close) = previous_close else {
        return Some(format!(
            "sprint {n:03}: sprint {} has no close commit to base its gates on",
            n - 1
        ));
    };
    match pass.split('\t').nth(8).and_then(|c| c.strip_prefix("base=")) {
        Some(base) if base == close => None,
        Some(base) => Some(format!(
            "sprint {n:03}: its gates run selected from the change since {}, not since sprint {}'s close {}",
            &base[..base.len().min(9)],
            n - 1,
            &close[..close.len().min(9)]
        )),
        None => Some(format!(
            "sprint {n:03}: its gates run names no base (column 9), so what it selected from is not on the record"
        )),
    }
}

/// The first sprint whose close commit is held to bookkeeping paths and whose multi-vCPU claim to the stage's record
/// (Sprint 192; reviewer-2's Medium 3 and Low 2 of its review of 185-189).
const FIRST_CLOSE_BOUND_SPRINT: u32 = 192;

/// The multi-vCPU stage's results, tracked from Sprint 192 (date, outcome, "sprint NNN", test).
const MULTI_VCPU: &str = "store/gates/multi-vcpu.tsv";

/// Whether `subject` is sprint `n`'s close: "Sprint N closed:", or "Sprint N closed-partial:" for a sprint closed
/// partial (Sprint 206: Sprint 205's partial close failed the commit walk on CI, which knew only the first).
fn is_close(subject: &str, n: u32) -> bool {
    subject.starts_with(&format!("Sprint {n} closed:")) || subject.starts_with(&format!("Sprint {n} closed-partial:"))
}

/// A path of sprint `n`'s close commit ("Sprint N closed: ...") outside `BOOKKEEPING`, named; None when it changes
/// bookkeeping only, or has not been made yet (a tail entry is headed closed in the close commit itself).
fn close_moved(root: &Path, n: u32) -> Result<Option<String>, String> {
    let log = git(root, &["log", "--format=%H%x09%s"])?;
    let Some(commit) = log
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(|(_, s)| is_close(s, n))
        .map(|(h, _)| h.to_string())
    else {
        return Ok(None);
    };
    // a named close (BETWEEN_SPRINTS) holds its sprint's work, as a work commit does
    if named_between_sprints(&commit) {
        return Ok(None);
    }
    let changed = git(root, &["diff-tree", "--no-commit-id", "--name-only", "-r", &commit])?;
    Ok(changed
        .lines()
        .find(|p| !is_bookkeeping(p, n) && !named_design_change(&commit, p))
        .map(|p| {
            format!(
                "sprint {n:03}: its close commit {} changes {p}, outside the bookkeeping paths",
                &commit[..9]
            )
        }))
}

/// A closed entry that says the multi-vCPU tests passed, held to the stage's last three lines for its sprint.
fn multi_vcpu_claim(root: &Path, n: u32, body: &str) -> Option<String> {
    if !body.contains("multi-vCPU tests passed") {
        return None;
    }
    let text = fs::read_to_string(root.join(MULTI_VCPU)).unwrap_or_default();
    let sprint = format!("sprint {n:03}");
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| l.split('\t').nth(2) == Some(sprint.as_str()))
        .collect();
    let last = &lines[lines.len().saturating_sub(3)..];
    if last.len() == 3 && last.iter().all(|l| l.split('\t').nth(1) == Some("passed")) {
        return None;
    }
    Some(format!(
        "sprint {n:03}: its tail entry says the multi-vCPU tests passed, and {MULTI_VCPU} holds {} of 3 passed",
        last.iter().filter(|l| l.split('\t').nth(1) == Some("passed")).count()
    ))
}

/// The first sprint whose commits are walked from its card to the next card's, whose multi-vCPU claim is a stated
/// count, and whose gated tree keeps the documents `design_check` reads (Sprint 195; reviewer-2's Medium 4 and Low 4 of
/// its review of 190-192).
const FIRST_WALKED_SPRINT: u32 = 195;

/// The documents under `docs/` that `design_check` reads (its `is_checked`: a name beginning `design-`, `solution-`,
/// `recentering-` or `architecture-`, or holding `plan-`); from Sprint 195 they are gated, not bookkeeping, as git
/// pathspecs.
const DESIGN_DOCUMENTS: [&str; 5] = [
    "docs/design-*",
    "docs/solution-*",
    "docs/recentering-*",
    "docs/architecture-*",
    "docs/*plan-*",
];

/// Whether `path` is one sprint `n`'s close commit may change: under `BOOKKEEPING`, and from Sprint 195 not one of
/// `DESIGN_DOCUMENTS`.
fn is_bookkeeping(path: &str, n: u32) -> bool {
    let under = BOOKKEEPING
        .iter()
        .any(|b| path == *b || path.starts_with(&format!("{b}/")));
    let design = path.strip_prefix("docs/").is_some_and(|name| {
        !name.contains('/')
            && (["design-", "solution-", "recentering-", "architecture-"]
                .iter()
                .any(|p| name.starts_with(p))
                || name.contains("plan-"))
    });
    under && !(n >= FIRST_WALKED_SPRINT && design)
}

/// Seconds since 1970 of a "YYYY-MM-DDTHH:MM:SSZ" time, by the civil-from-days formula (Howard Hinnant, "chrono-
/// Compatible Low-Level Date Algorithms", `days_from_civil`).
fn epoch_seconds(time: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| time.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13)?, n(14..16)?, n(17..19)?);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// From Sprint 195 a closed entry states "multi-vCPU: k of 3 passed", and k is the count of the stage's rows for its
/// sprint, passed, timed inside the cited gates run (the pass line's end less its seconds, to its end); a missing
/// statement or another count is named (reviewer-2's Medium 4 of its review of 190-192: the phrase's absence passed).
fn multi_vcpu_count(root: &Path, n: u32, body: &str, pass: &str) -> Option<String> {
    let stated = body
        .split("multi-vCPU: ")
        .nth(1)
        .and_then(|rest| rest.split_once(" of 3 passed"))
        .and_then(|(k, _)| k.parse::<usize>().ok());
    let Some(stated) = stated else {
        return Some(format!(
            "sprint {n:03}: its tail entry states no \"multi-vCPU: k of 3 passed\""
        ));
    };
    let cols: Vec<&str> = pass.split('\t').collect();
    let seconds: i64 = cols[0]
        .strip_prefix("exit 0 in ")
        .and_then(|s| s.strip_suffix(" s"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let end = cols.get(2).and_then(|t| epoch_seconds(t)).unwrap_or(0);
    let text = fs::read_to_string(root.join(MULTI_VCPU)).unwrap_or_default();
    let sprint = format!("sprint {n:03}");
    let passed = text
        .lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|c| c.get(2) == Some(&sprint.as_str()) && c.get(1) == Some(&"passed"))
        .filter(|c| {
            c.first()
                .and_then(|t| epoch_seconds(t))
                .is_some_and(|t| end - seconds <= t && t <= end)
        })
        .count();
    (passed != stated).then(|| {
        format!(
            "sprint {n:03}: its tail entry states multi-vCPU {stated} of 3 passed, and {MULTI_VCPU} holds {passed} \
             passed in its gates run"
        )
    })
}

/// The first sprint whose pass line records the stages run (column 8) and whose multi-vCPU claim is held to them
/// (Sprint 198; reviewer-2's Medium 2 of its review of 193-196: "0 of 3 passed" passed alike for a stage skipped and for
/// three failures).
const FIRST_STAGED_SPRINT: u32 = 198;

/// The first sprint whose tail entry quotes every `sed` it ran (Sprint 200; reviewer-2's Medium 4 of its review of
/// 196-198: the rule that a multi-line edit goes through the Edit tool rested on each sprint's own account).
const FIRST_QUOTED_EDIT_SPRINT: u32 = 199;
/// What an entry says of a quoted command `edit_guard` refuses, when it owns the breach.
const OWNED_BREACH: &str = "multi-line edit outside the Edit tool";

/// Each quoted `sed -i` command of `body` (start, end, the command as the shell ran it): a backticked span, or a span in
/// double quotes whose inner `\"` and `\\` are the shell's (Sprint 212; reviewer-3's Medium 5 of its review of Sprint
/// 211: Sprints 210's and 211's multi-line commands were quoted in double quotes, which the backtick scan never read).
fn quoted_commands(body: &str) -> Vec<(usize, usize, String)> {
    let mut found = Vec::new();
    let mut at = 0;
    for (i, span) in body.split('`').enumerate() {
        if i % 2 == 1 && span.starts_with("sed -i") {
            found.push((at, at + span.len(), span.to_string()));
        }
        at += span.len() + 1;
    }
    let bytes = body.as_bytes();
    let mut from = 0;
    while let Some(i) = body[from..].find("\"sed -i") {
        let start = from + i + 1;
        let mut end = start;
        while end < bytes.len() && !(bytes[end] == b'"' && bytes[end - 1] != b'\\') {
            end += 1;
        }
        // a double-quoted `"sed -i` inside a backticked command is part of it
        if !found.iter().any(|(s, e, _)| *s <= start && start <= *e) {
            found.push((start, end, body[start..end].replace("\\\"", "\"").replace("\\\\", "\\")));
        }
        from = end.max(start);
    }
    found.sort();
    found
}

/// Each quoted `sed -i` command `edit_guard::refusal` refuses, named, unless the clause that quotes it owns it: the text
/// from the command to the next quoted command holds "a multi-line edit outside the Edit tool" (Sprint 212: before,
/// one owning phrase anywhere in the entry passed every command in it). The classifier the hook would run judges the
/// record of what ran.
fn quoted_edits(n: u32, body: &str) -> Vec<String> {
    let commands = quoted_commands(body);
    commands
        .iter()
        .enumerate()
        .filter_map(|(i, (_, end, command))| {
            let why = edit_guard::refusal(command)?;
            let next = commands.get(i + 1).map_or(body.len(), |c| c.0);
            let clause = body.get(*end..next).unwrap_or("");
            (!clause.contains(OWNED_BREACH)).then(|| {
                format!(
                    "sprint {n:03}: its tail entry quotes `{command}`, a multi-line edit ({why}), and owns no breach"
                )
            })
        })
        .collect()
}

/// From Sprint 198: with `python=0` in the pass line's stages, "multi-vCPU: not run (Python gates not run)" and no
/// stage row in the run's window; with `python=1`, "multi-vCPU: k of 3 passed", exactly three rows in the window, k of
/// them passed. Any other pairing is named.
fn multi_vcpu_staged(root: &Path, n: u32, body: &str, pass: &str) -> Option<String> {
    let cols: Vec<&str> = pass.split('\t').collect();
    let Some(python) = cols
        .get(7)
        .and_then(|stages| stages.split(' ').find_map(|s| s.strip_prefix("python=")))
    else {
        return Some(format!("sprint {n:03}: its gates run names no stages (column 8)"));
    };
    let seconds: i64 = cols[0]
        .strip_prefix("exit 0 in ")
        .and_then(|s| s.strip_suffix(" s"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let end = cols.get(2).and_then(|t| epoch_seconds(t)).unwrap_or(0);
    let text = fs::read_to_string(root.join(MULTI_VCPU)).unwrap_or_default();
    let sprint = format!("sprint {n:03}");
    let rows: Vec<Vec<&str>> = text
        .lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|c| c.get(2) == Some(&sprint.as_str()))
        .filter(|c| {
            c.first()
                .and_then(|t| epoch_seconds(t))
                .is_some_and(|t| end - seconds <= t && t <= end)
        })
        .collect();
    let passed = rows.iter().filter(|c| c.get(1) == Some(&"passed")).count();
    if python == "0" {
        if !body.contains("multi-vCPU: not run (Python gates not run)") {
            return Some(format!(
                "sprint {n:03}: its gates run did not run the Python gates, and its tail entry does not state \
                 \"multi-vCPU: not run (Python gates not run)\""
            ));
        }
        return (!rows.is_empty()).then(|| {
            format!(
                "sprint {n:03}: its gates run did not run the Python gates, and {MULTI_VCPU} holds {} rows in it",
                rows.len()
            )
        });
    }
    // "k of N passed": N is the stage's size in that run, 3 until Sprint 222 added a fourth test to it, so the entry
    // states it and the stage's rows hold it, not a constant
    let stated = body
        .split("multi-vCPU: ")
        .nth(1)
        .and_then(|rest| rest.split_once(" passed"))
        .and_then(|(claim, _)| claim.split_once(" of "))
        .and_then(|(k, size)| Some((k.parse::<usize>().ok()?, size.parse::<usize>().ok()?)));
    match stated {
        None => Some(format!(
            "sprint {n:03}: its gates run ran the multi-vCPU stage, and its tail entry states no \
             \"multi-vCPU: k of N passed\""
        )),
        Some((_, size)) if rows.len() != size => Some(format!(
            "sprint {n:03}: its gates run ran the multi-vCPU stage, and {MULTI_VCPU} holds {} rows in it, not {size}",
            rows.len()
        )),
        Some((k, size)) if k != passed => Some(format!(
            "sprint {n:03}: its tail entry states multi-vCPU {k} of {size} passed, and {MULTI_VCPU} holds {passed} \
             passed in its gates run"
        )),
        Some(_) => None,
    }
}

/// The close commits that changed a design under `docs/`, each by its hash and the one path, with why, which
/// `close_moved` lets pass; pushed history is not rewritten. From Sprint 255 `signal_report --check` runs after the
/// close commit and before the push (WORKING_AGREEMENT), so a close is judged before CI judges it.
const CLOSE_DESIGN_CHANGES: [(&str, &str, &str); 1] = [(
    "8d18ece8a",
    "docs/design-translation-cache-2026-10-30.md",
    "Sprint 254's close amended choice D to the key as built; a design changes in a work commit from Sprint 195 (Sprint 255)",
)];

/// Whether `path` in the close commit `commit` is a named design change.
fn named_design_change(commit: &str, path: &str) -> bool {
    CLOSE_DESIGN_CHANGES
        .iter()
        .any(|(h, p, _)| commit.starts_with(h) && path == *p)
}

/// The commits made between one sprint's close and the next card, each named with why, which `commits_walked` lets
/// pass; history on `main` is pushed and not rewritten, so a lapse stands here by name rather than by a looser rule.
/// From Sprint 247 a review's dispositions between sprints go in the next sprint's card commit (WORKING_AGREEMENT).
/// Sprint 347's card amendment, 003a0c1a9, stood here from Sprint 347 until Sprint 349's rule, `is_card_amendment`,
/// covered it (it changes `probes/tls_expansion_first/` alone): a commit a rule admits is not a lapse.
/// From Sprint 367 a card amendment that changes paths outside its card and `probes/` passes when named here too, as any
/// other commit does (reviewer-4's thirty-eighth review's follow-up, Low 1: the amendment branch had never read this
/// list). Sprint 376's two amendments stand here as history; from Sprint 377 `LAPTOP_PATHS` admits such a commit by
/// rule, its card naming a `windows_machine` job.
const BETWEEN_SPRINTS: [(&str, &str); 7] = [
    (
        "c2fe0bbc8",
        "reviewer-3's review at 246, its dispositions, committed after 246's close and before card 247 (Sprint 247)",
    ),
    (
        "b358c5588",
        "reviewer-4's thirty-eighth review, High 1: Sprint 366's design corrected after its close, carried in Sprint \
         367's card amendment",
    ),
    (
        "24284d8f1",
        "Sprint 376's card amendment: the Steam client's stop and the store's Steam check, committed before the laptop game \
         job, which runs only what HEAD holds (`run_game_inner`, `git archive HEAD`)",
    ),
    (
        "33b6423b3",
        "Sprint 376's second card amendment: the game's TEMP the user's own and the store's TEMP check, committed before \
         the second laptop game job for the same reason",
    ),
    (
        "3b17c1b78",
        "Sprint 379's close, its work and its close in one commit as from Sprint 334, under the subject \
         \"Sprint 379 closed-partial:\" where \"Sprint 379: \" was due; pushed, so named here (Sprint 380's card)",
    ),
    (
        "6ccc41fd2",
        "the reorganizing-files guide applied to docs/ (five dead rounds into docs/superseded/, docs/README.md and \
         sprints/README.md), committed after Sprint 387's close and before card 388 (Sprint 388's card)",
    ),
    (
        "e0559f596",
        "RUNBOOK-2026-12-03-w2m-r1.md, the first runbook, committed after Sprint 387's close and before card 388 \
         (Sprint 388's card)",
    ),
];

/// Whether `hash` is a commit `BETWEEN_SPRINTS` names.
fn named_between_sprints(hash: &str) -> bool {
    BETWEEN_SPRINTS.iter().any(|(h, _)| hash.starts_with(h))
}

/// The faults of sprint `n`'s card amendment `hash`, `subject`, whose paths outside what it may change are `outside`
/// (card N and `probes/`, and for a laptop card the laptop's paths, `laptop`): none when `BETWEEN_SPRINTS` names it
/// (Sprint 367), else one for each such path (Sprint 349).
fn amendment_faults(n: u32, hash: &str, subject: &str, outside: &[String], laptop: bool) -> Vec<String> {
    if named_between_sprints(hash) {
        return Vec::new();
    }
    let may = if laptop {
        format!("card {n}, probes/ and the laptop's paths ({})", LAPTOP_PATHS.join(", "))
    } else {
        format!("card {n} and probes/")
    };
    outside
        .iter()
        .map(|path| {
            format!(
                "sprint {n:03}: commit {} \"{subject}\" amends its card and changes {path}, outside {may}",
                &hash[..9]
            )
        })
        .collect()
}

/// The paths a laptop card's amendment may change besides its card and `probes/` (Sprint 377): the executor the
/// laptop runs and the program that sends it, and a game's declared state, each of which a laptop job reads only from
/// HEAD (`git archive HEAD`, `git show HEAD:`), so the card commits it before its job. Sprint 376's two amendments,
/// 24284d8f1 and 33b6423b3, changed these alone and stand in `BETWEEN_SPRINTS` as history.
const LAPTOP_PATHS: [&str; 3] = [
    "tools/windows_machine/",
    "crates/windows_machine/",
    "games/<game>/state.json",
];

/// Whether `path` is one of `LAPTOP_PATHS`: under the first two folders, or `games/<game>/state.json` for one game.
fn laptop_path(path: &str) -> bool {
    path.starts_with(LAPTOP_PATHS[0])
        || path.starts_with(LAPTOP_PATHS[1])
        || path
            .strip_prefix("games/")
            .and_then(|rest| rest.split_once('/'))
            .is_some_and(|(game, file)| !game.is_empty() && file == "state.json")
}

/// The kinds of job `target/release/windows_machine` sends to the laptop.
const LAPTOP_JOBS: [&str; 4] = ["probe", "binary", "batch", "game"];

/// Whether card N as `commit` holds it is a laptop card: a line of its `### Command exit codes` names a job of
/// `target/release/windows_machine` (Sprint 377).
fn laptop_card(root: &Path, n: u32, commit: &str) -> Result<bool, String> {
    let prefix = format!("sprints/sprint-{n:03}-");
    let listed = git(root, &["ls-tree", "-r", "--name-only", commit, "--", "sprints/"])?;
    let Some(card) = listed.lines().find(|p| {
        p.strip_prefix(&prefix)
            .is_some_and(|rest| !rest.contains('/') && rest.ends_with(".md"))
    }) else {
        return Ok(false);
    };
    let text = git(root, &["show", &format!("{commit}:{card}")])?;
    let codes = text
        .split_once("### Command exit codes")
        .map(|(_, after)| {
            after
                .lines()
                .skip(1)
                .take_while(|l| !l.starts_with("## ") && !l.starts_with("### "))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(codes.iter().any(|l| {
        LAPTOP_JOBS
            .iter()
            .any(|kind| l.contains(&format!("target/release/windows_machine {kind}")))
    }))
}

/// Whether `subject` is sprint `n`'s card amendment, "Sprint N card amendment: ...": a commit inside sprint N that
/// changes card N or a probe the Windows runner must build partway through the sprint, the runner building only pushed
/// commits (Sprint 349; reviewer-4's eighteenth review, Low 1: Sprint 347's 003a0c1a9). Its subject opens neither
/// "Sprint N: " nor "Sprint N closed", so `close_commit`, `trees_moved`, `close_moved` and `scripts/gates-base.sh` never
/// take it for the work or the close.
fn is_card_amendment(subject: &str, n: u32) -> bool {
    subject.starts_with(&format!("Sprint {n} card amendment:"))
}

/// Each path sprint `n`'s card amendment `commit` changes against its parent that is neither card N
/// (`sprints/sprint-NNN-*.md`) nor under `probes/` (Sprint 349), nor, when `laptop`, one of `LAPTOP_PATHS` (Sprint 377).
fn amendment_outside(root: &Path, n: u32, commit: &str, laptop: bool) -> Result<Vec<String>, String> {
    let card = format!("sprints/sprint-{n:03}-");
    Ok(git(
        root,
        &[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "--no-renames",
            "-r",
            commit,
        ],
    )?
    .lines()
    .filter(|p| {
        let is_card = p
            .strip_prefix(&card)
            .is_some_and(|rest| !rest.contains('/') && rest.ends_with(".md"));
        !(is_card || p.starts_with("probes/") || (laptop && laptop_path(p)))
    })
    .map(str::to_string)
    .collect())
}

/// Sprint `n`'s commits from its card's to the next card's (or HEAD), each named that is not its work ("Sprint N: "),
/// its close ("Sprint N closed:", bookkeeping only, held by `close_moved`) or the card itself (Sprint 195; reviewer-2's
/// Medium 4 of its review of 190-192: a commit under another subject between a pass and a close went unchecked). From
/// `FIRST_FOLDED_SPRINT` the close is the work commit, and a "Sprint N closed:" commit is named too (Sprint 333). A card
/// amendment of sprint N passes when it changes card N and `probes/` alone, or, its card naming a `windows_machine` job,
/// those and `LAPTOP_PATHS` (Sprint 377), and each other path it changes is named (Sprint 349); one of another sprint is
/// named as any other subject.
fn commits_walked(root: &Path, n: u32) -> Result<Vec<String>, String> {
    let is_card =
        |s: &str, k: u32| s.starts_with(&format!("Sprint {k} card:")) || s.starts_with(&format!("Sprint {k}'s card:"));
    let log = git(root, &["log", "--reverse", "--format=%H%x09%s"])?;
    let commits: Vec<(&str, &str)> = log.lines().filter_map(|l| l.split_once('\t')).collect();
    let Some(start) = commits.iter().position(|(_, s)| is_card(s, n)) else {
        return Ok(vec![format!(
            "sprint {n:03}: no card commit (\"Sprint {n} card: ...\")"
        )]);
    };
    let work = format!("Sprint {n}: ");
    let mut wrong = Vec::new();
    for (hash, subject) in &commits[start + 1..] {
        if is_card(subject, n + 1) {
            break;
        }
        let named = named_between_sprints(hash);
        // from Sprint 334 the close folds into the work commit (Sprint 333): a close of its own is named
        if n >= FIRST_FOLDED_SPRINT && is_close(subject, n) && !named {
            wrong.push(format!(
                "sprint {n:03}: commit {} \"{subject}\" closes it apart from its work, and from Sprint \
                 {FIRST_FOLDED_SPRINT} a sprint closes in its work commit",
                &hash[..9]
            ));
            continue;
        }
        // from Sprint 349 a card amendment is a kind of commit inside its sprint, held to card N and probes/ unless
        // named (Sprint 367); a laptop card's, to those and the laptop's paths (Sprint 377)
        if is_card_amendment(subject, n) {
            let laptop = laptop_card(root, n, hash)?;
            let outside = amendment_outside(root, n, hash, laptop)?;
            wrong.extend(amendment_faults(n, hash, subject, &outside, laptop));
            continue;
        }
        if !(subject.starts_with(&work) || is_close(subject, n) || named) {
            wrong.push(format!(
                "sprint {n:03}: commit {} \"{subject}\" stands between its card and the next card, and is neither its \
                 work nor its close",
                &hash[..9]
            ));
        }
    }
    Ok(wrong)
}

/// Whether the passes file holds a run of these seconds for any sprint.
fn kept_any(passes: &str, run: &str) -> bool {
    passes.lines().any(|l| l.split('\t').next() == Some(run))
}

/// The paths a close commit may change and the gates' tree leaves out (Sprint 192): the board, the diary, the agreement,
/// the cards, the reports, the docs and the passes themselves.
const BOOKKEEPING: [&str; 7] = [
    "BLACKBOARD.md",
    "KIT_DIARY.md",
    "WORKING_AGREEMENT.md",
    "sprints",
    "signal-reports",
    "docs",
    "store/gates",
];

/// The first tree a gates run tested that sprint `n`'s work commit (the newest commit, in `git log`'s order, whose
/// subject begins "Sprint NNN: ") does not hold, or None when every one matches (Sprint 187; reviewer-2's Medium 2 of
/// its review of 182-184: a pass line's HEAD and diff were written and never read). The pass line's seventh column is
/// `gates.sh`'s list: from Sprint 192 "root=tree", the whole work tree less `BOOKKEEPING` (reviewer-2's Medium 3 of its
/// review of 185-189), before it "dir=tree" for six directories; the commit's trees are taken the same way, from a
/// temporary index, and a root that differs is named by its first differing top-level path. From `FIRST_FOLDED_SPRINT`
/// the work commit is the close (Sprint 333), and before it is made the working tree is taken in its place, staged as
/// `scripts/gated-tree.sh` stages it, so the close's checks on the tree and on the commit judge the same thing.
fn trees_moved(root: &Path, n: u32, line: &str) -> Result<Option<String>, String> {
    let Some(trees) = line.split('\t').nth(6).filter(|t| !t.is_empty()) else {
        return Ok(Some(format!(
            "sprint {n:03}: its gates run in {PASSES} names no trees (column 7)"
        )));
    };
    let subject = format!("Sprint {n}: ");
    // from Sprint 334 the close folds into the work commit (Sprint 333): until that commit is made, the close is being
    // prepared on the working tree, which is what the commit will hold, and the gates' tree is held to it
    let prepared = n >= FIRST_FOLDED_SPRINT && close_commit(root, n).is_none();
    let log = git(root, &["log", "--format=%H%x09%s"])?;
    let commit = log
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(|(h, s)| s.starts_with(&subject) || (is_close(s, n) && named_between_sprints(h)))
        .map(|(h, _)| h.to_string());
    let (commit, holder) = match commit {
        _ if prepared => (None, "the working tree, its close not yet committed,".to_string()),
        Some(c) => {
            let holder = format!("its work commit {}", &c[..9]);
            (Some(c), holder)
        }
        None => {
            return Ok(Some(format!(
                "sprint {n:03}: no commit \"{subject}...\" to compare its gates run's trees with"
            )));
        }
    };
    let index = std::env::temp_dir().join(format!("signal-report-index-{}-{n}", std::process::id()));
    let _ = fs::remove_file(&index);
    let with_index = |args: &[&str]| -> Result<String, String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .env("GIT_INDEX_FILE", &index)
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    match &commit {
        Some(c) => with_index(&["read-tree", c])?,
        // the work tree staged as `scripts/gated-tree.sh` stages it, less the session's own .claude/
        None => with_index(&["add", "-A", "--", ".", ":!.claude"])?,
    };
    let mut remove = vec!["rm", "-r", "-q", "-f", "--cached", "--ignore-unmatch", "--"];
    remove.extend(BOOKKEEPING);
    // from Sprint 195 the documents design_check reads stay in the gated tree, as `scripts/gated-tree.sh` keeps them
    let kept: Vec<String> = DESIGN_DOCUMENTS.iter().map(|d| format!(":(exclude){d}")).collect();
    if n >= FIRST_WALKED_SPRINT {
        remove.extend(kept.iter().map(String::as_str));
    }
    with_index(&remove)?;
    let mut moved = None;
    for pair in trees.split(' ') {
        let Some((dir, ran)) = pair.split_once('=') else {
            continue;
        };
        if dir == "root" {
            let held = with_index(&["write-tree"])?;
            if held != ran {
                let first = git(root, &["diff-tree", "--name-only", ran, &held])
                    .ok()
                    .and_then(|d| d.lines().next().map(str::to_string))
                    .unwrap_or_else(|| "a path".into());
                moved = Some(format!(
                    "sprint {n:03}: its gates ran on a tree whose {first} {holder} does not hold"
                ));
                break;
            }
            continue;
        }
        let held = with_index(&["write-tree", &format!("--prefix={dir}/")])?;
        if held != ran {
            moved = Some(format!(
                "sprint {n:03}: its gates ran on {dir}/ {ran}, and {holder} holds {held}"
            ));
            break;
        }
    }
    let _ = fs::remove_file(&index);
    Ok(moved)
}

fn run() -> Result<bool, String> {
    let mut args = std::env::args().skip(1);
    let (mut root, mut sprint, mut write, mut check, mut backfill) = (PathBuf::from("."), None, false, false, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => root = args.next().map(PathBuf::from).ok_or("--root needs a directory")?,
            "--write" => write = true,
            "--check" => check = true,
            "--backfill" => {
                backfill = Some(
                    args.next()
                        .ok_or("--backfill needs the date it is written, YYYY-MM-DD")?,
                )
            }
            n => sprint = Some(n.parse::<u32>().map_err(|_| format!("unknown argument {n}"))?),
        }
    }
    if check {
        let missing = missing_reports(&root)?;
        for n in &missing {
            eprintln!("sprint {n:03}: its card says done and signal-reports/sprint-{n:03}-report.md does not exist");
        }
        if missing.is_empty() {
            println!("every sprint from {FIRST_REPORTED_SPRINT:03} marked done has a Signal Report");
        }
        let unquoted = unquoted_plants(&root)?;
        for n in &unquoted {
            eprintln!(
                "sprint {n:03}: its observation contract names a planted fault and its result quotes no judge's \
                 failure for a plant"
            );
        }
        if unquoted.is_empty() {
            println!(
                "every sprint from {FIRST_QUOTED_PLANT_SPRINT:03} marked done that names a plant quotes its judge's \
                 failure"
            );
        }
        let early = closed_too_early(&root)?;
        for w in &early {
            eprintln!("{w}");
        }
        if early.is_empty() {
            println!("every tail entry headed closed has its card done and no unfilled line");
        }
        let blackboard = fs::read_to_string(root.join("BLACKBOARD.md")).map_err(|e| format!("BLACKBOARD.md: {e}"))?;
        let split = decisions_split(&blackboard);
        for w in &split {
            eprintln!("{w}");
        }
        if split.is_empty() {
            println!(
                "every agent-resolved Decision from {FIRST_CLAUSED_DECISION} holds one decision and one revisit clause"
            );
        }
        let archive = fs::read_to_string(root.join(TAIL_ARCHIVE)).map_err(|e| format!("{TAIL_ARCHIVE}: {e}"))?;
        // the Built archive exists once a roll has made it
        let built_archive = fs::read_to_string(root.join(BUILT_ARCHIVE)).unwrap_or_default();
        let unbuilt = unbuilt(&blackboard, &archive, &built_archive);
        for n in &unbuilt {
            eprintln!(
                "sprint {n:03}: its entry has left the tail for {TAIL_ARCHIVE}, and ## Built has no paragraph for it"
            );
        }
        if unbuilt.is_empty() {
            println!("every sprint from {FIRST_BUILT_SPRINT:03} rolled out of the tail has its paragraph in ## Built");
        }
        let unfired = not_fired(&root)?;
        for w in &unfired {
            eprintln!("{w}");
        }
        if unfired.is_empty() {
            println!("every closed sprint from {FIRST_FIRED_SPRINT:03} fired each tag its card's Emits names");
        }
        let stale = stale_reports(&root)?;
        for w in &stale {
            eprintln!("{w}");
        }
        if stale.is_empty() {
            println!("every closed sprint's report from {FIRST_REGENERATED_SPRINT:03} is its regeneration");
        }
        return Ok(missing.is_empty()
            && unquoted.is_empty()
            && early.is_empty()
            && split.is_empty()
            && unbuilt.is_empty()
            && unfired.is_empty()
            && stale.is_empty());
    }
    let n = sprint.ok_or("usage: signal_report NNN [--write] [--backfill YYYY-MM-DD] | --check")?;
    let text = report(&root, n, backfill.as_deref(), &runs(&root)?)?;
    if write {
        let out = format!("signal-reports/sprint-{n:03}-report.md");
        fs::write(root.join(&out), text).map_err(|e| format!("{out}: {e}"))?;
        println!("{out}");
    } else {
        print!("{text}");
    }
    Ok(true)
}

/// Where a tail entry goes, verbatim, when it leaves the tail.
const TAIL_ARCHIVE: &str = "docs/sprint-tail-archive-2026-10-08.md";

/// The first sprint whose rolled tail entry must stand in `## Built` as a compressed paragraph (Sprint 232: 183-221
/// had rolled with none, against the kit's `templates/BLACKBOARD.md` 58).
const FIRST_BUILT_SPRINT: u32 = 183;

/// Where `## Built`'s paragraphs of closed plan steps go, verbatim, when they leave the record (Sprint 269,
/// `blackboard_roll --built`).
const BUILT_ARCHIVE: &str = "docs/built-archive-2026-10-30.md";

/// The sprints from `FIRST_BUILT_SPRINT` whose entry is in the tail archive and which neither `## Built` nor the
/// Built archive (`built_archive`, Sprint 269) has a paragraph for: none of their lines holds "— Sprint N (" (Sprint
/// 232).
fn unbuilt(blackboard: &str, archive: &str, built_archive: &str) -> Vec<u32> {
    let built = section(blackboard, "## Built");
    let mut missing: Vec<u32> = archive
        .lines()
        .filter_map(|l| l.strip_prefix("### Sprint "))
        .filter_map(|l| l.split(' ').next()?.parse::<u32>().ok())
        .filter(|n| *n >= FIRST_BUILT_SPRINT)
        .filter(|n| {
            let paragraph = format!("— Sprint {n} (");
            !built
                .lines()
                .chain(built_archive.lines())
                .any(|l| l.contains(&paragraph))
        })
        .collect();
    missing.sort_unstable();
    missing.dedup();
    missing
}

/// The first date whose agent-resolved Decisions carry a decision clause and a revisit clause each (most before it
/// carry no decision clause).
const FIRST_CLAUSED_DECISION: &str = "2026-10-25";

/// Each "- **YYYY-MM-DD agent-resolved**" entry from `FIRST_CLAUSED_DECISION` holding other than one "Decision:" and
/// one "Revisit if:", named (Sprint 209; reviewer-2's Medium 4 of its review of 206-209: an insert split one Decision,
/// leaving its clauses trailing the next).
fn decisions_split(blackboard: &str) -> Vec<String> {
    blackboard
        .lines()
        .filter_map(|l| {
            let date = l.strip_prefix("- **")?.split(' ').next()?;
            (l.contains(" agent-resolved**") && date >= FIRST_CLAUSED_DECISION).then_some((date, l))
        })
        .filter_map(|(date, l)| {
            let (d, r) = (l.matches("Decision:").count(), l.matches("Revisit if:").count());
            (d != 1 || r != 1).then(|| {
                let title: String = l.split(" — ").nth(1).unwrap_or(l).chars().take(60).collect();
                format!("the Decision of {date} \"{title}\" holds {d} decision clauses and {r} revisit clauses, not one each")
            })
        })
        .collect()
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("signal_report: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card amendment `BETWEEN_SPRINTS` names passes whatever it changes, and an unnamed one that changes a source
    /// file is named by that path (Sprint 367; reviewer-4's thirty-eighth review's follow-up, Low 1): b358c5588 changed
    /// BLACKBOARD.md, a design and store/gates/ beside card 367.
    #[test]
    fn a_named_card_amendment_passes_and_an_unnamed_one_is_named() {
        let named = "b358c5588f91e2681c88ebd0ec9d0fcbca08c1fd";
        let subject = "Sprint 367 card amendment: every C2 card built";
        let outside = [
            "BLACKBOARD.md".to_string(),
            "docs/design-host-requests-off-the-runtime-word-2026-11-26.md".to_string(),
        ];
        assert_eq!(
            amendment_faults(367, named, subject, &outside, false),
            Vec::<String>::new()
        );
        let other = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            amendment_faults(367, other, subject, &["crates/a/src/lib.rs".to_string()], false),
            [
                "sprint 367: commit 012345678 \"Sprint 367 card amendment: every C2 card built\" amends its card and \
                 changes crates/a/src/lib.rs, outside card 367 and probes/"
            ]
        );
        assert_eq!(amendment_faults(367, other, subject, &[], false), Vec::<String>::new());
    }

    /// Sprint 377: the laptop's paths are the executor's and the sender's folders and one game's declared state; a
    /// game's other files, another crate and a state file deeper down are not.
    #[test]
    fn the_laptop_paths_are_the_executor_the_sender_and_a_games_state() {
        for ok in [
            "tools/windows_machine/run-job.ps1",
            "tools/windows_machine/profile.ps1",
            "crates/windows_machine/src/lib.rs",
            "crates/windows_machine/tests/windows_machine.rs",
            "games/hail-to-the-rainbow/state.json",
        ] {
            assert!(laptop_path(ok), "{ok}");
        }
        for refused in [
            "crates/w2m_vm/src/bin/w2m-vm.rs",
            "tools/jit_capture/jit_capture.c",
            "games/hail-to-the-rainbow/files.json",
            "games/hail-to-the-rainbow/inputs/state.json",
            "games//state.json",
            "crates/windows_machine_extra/src/lib.rs",
            "tools/windows_machineX/a.ps1",
            "store/game-runs/x/state.json",
        ] {
            assert!(!laptop_path(refused), "{refused}");
        }
    }

    #[test]
    fn thousands_are_separated_as_python_formats_them() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(1054), "1,054");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn a_tag_inside_a_longer_name_is_not_named() {
        assert!(names_whole("SESSION_INIT (purpose)", "SESSION_INIT"));
        assert!(!names_whole("XSESSION_INIT", "SESSION_INIT"));
        assert!(!names_whole("SESSION_INITIAL", "SESSION_INIT"));
    }

    #[test]
    fn a_section_ends_at_the_next_heading_of_level_two_or_three() {
        let card =
            "# T\n\n## scope\n\nfirst\n\nsecond\n\n### Emits\n\n- SESSION_INIT\n\n#### deeper\n\nstill\n## next\n";
        assert_eq!(section(card, "### Emits"), "- SESSION_INIT\n\n#### deeper\n\nstill");
        assert_eq!(section(card, "## scope"), "first\n\nsecond");
        assert_eq!(section(card, "## absent"), "");
    }

    const CARD: &str = "## observation contract\n\n- **Planted faults:** (1) one; (2) two (Sprint 173).\n\n\
                        ## result\n\n- **Plant 1** (one): the judge failed, \"88 RCR CF: case 206\".\n\
                        - **Plant 2** (two) reached no judge. Replaced: the judge failed, \"91 ADD_LOCK fault rip\".\n";

    /// Sprint 209: a Decision split by an insert is named; one before 2026-10-25 is not held.
    #[test]
    fn a_decision_holds_one_decision_and_one_revisit_clause() {
        let whole = "- **2026-10-28 agent-resolved** — A (x). Decision: do it. Revisit if: it fails.";
        assert!(decisions_split(whole).is_empty());
        let split = "- **2026-10-28 agent-resolved** — A (x). The opening only.\n\
                     - **2026-10-28 agent-resolved** — B. Decision: b. Revisit if: b. Decision: a. Revisit if: a.";
        let named = decisions_split(split);
        assert_eq!(named.len(), 2, "{named:?}");
        assert!(
            named[0].contains("holds 0 decision clauses and 0 revisit clauses"),
            "{named:?}"
        );
        let old = "- **2026-10-09 agent-resolved** — Old. Revisit if: never.";
        assert!(decisions_split(old).is_empty());
    }

    /// Sprint 212 (reviewer-3's Medium 5 of its review of Sprint 211): a command quoted in double quotes is read as the
    /// shell ran it and classed; Sprint 211's owned breach, quoted so, is found and passes; an unowned one is named,
    /// and an owning phrase in another command's clause does not pass it.
    #[test]
    fn every_quoted_sed_is_classed_and_owned_where_it_is_quoted() {
        let breach = "on batch_record.rs, \"sed -i '' 's/^        executed: 3_541_969,$/        exits_from: \\\"the frozen \
                      host'\\\"'\\\"'s run to the same stop\\\",\\\\n        executed: Some(3_541_969),/' \
                      crates/w2m_vm/tests/batch_record.rs\", which made each of two lines two: a multi-line edit \
                      outside the Edit tool";
        let commands = quoted_commands(breach);
        assert_eq!(commands.len(), 1, "{commands:?}");
        assert!(
            commands[0].2.contains("exits_from: \"the frozen host'\"'\"'s run"),
            "{:?}",
            commands[0].2
        );
        assert!(
            edit_guard::refusal(&commands[0].2).is_some(),
            "the command makes one line two"
        );
        assert!(quoted_edits(211, breach).is_empty());
        // unowned, in double quotes
        let unowned = "\"sed -i '' '5a\\\\ x' f.rs\", one line added";
        assert_eq!(quoted_edits(212, unowned).len(), 1, "{:?}", quoted_edits(212, unowned));
        // owned in the first command's clause only: the second breach is named
        let two = "`sed -i '' '5a\\ x' f.rs`, a multi-line edit outside the Edit tool; then `sed -i '' '9a\\ y' g.rs`";
        let named = quoted_edits(212, two);
        assert_eq!(named.len(), 1, "{named:?}");
        assert!(named[0].contains("9a"), "{named:?}");
        // a one-line substitution passes unowned
        assert!(quoted_edits(212, "\"sed -i '' 's/a/b/' f.rs\"").is_empty());
    }

    /// Sprint 273: a gates run's base is the previous sprint's close; another base, or none, is named (plant 2 makes
    /// every base pass).
    #[test]
    fn a_gates_run_is_held_to_the_previous_close_as_its_base() {
        let row = |base: &str| {
            format!("exit 0 in 9 s\tdefault\tt\tsprint 273\th\td\troot=r\trust=all python=0 samples=0{base}")
        };
        let close = "eaf8723b8d121dfdb9ee717d91c3d068871bc937";
        assert_eq!(base_problem(273, &row(&format!("\tbase={close}")), Some(close)), None);
        let other = base_problem(
            273,
            &row("\tbase=05ae6da859e3422572ad7977e85067d8183f3c5c"),
            Some(close),
        )
        .unwrap();
        assert!(
            other.contains("since 05ae6da85, not since sprint 272's close eaf8723b8"),
            "{other}"
        );
        assert!(
            base_problem(273, &row(""), Some(close))
                .unwrap()
                .contains("names no base")
        );
        assert!(
            base_problem(273, &row(&format!("\tbase={close}")), None)
                .unwrap()
                .contains("no close commit")
        );
    }

    /// Sprint 273: `scripts/gates-base.sh` in a scratch repository finds the newest close, a partial close among them,
    /// and not a later work commit, which a push before the gates leaves at origin/main (plant 1 takes the merge base).
    #[test]
    fn the_gates_base_is_the_newest_close_whatever_was_pushed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let script = root.join("scripts/gates-base.sh");
        let dir = std::env::temp_dir().join(format!("w2m-gates-base-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["config", "user.name", "t"]);
        let commit = |subject: &str| {
            git(&["commit", "-q", "--allow-empty", "-m", subject]);
            git(&["rev-parse", "HEAD"])
        };
        let base = || {
            let out = std::process::Command::new("sh")
                .arg(&script)
                .current_dir(&dir)
                .output()
                .unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        commit("Sprint 271 closed: its Signal Report");
        let partial = commit("Sprint 272 closed-partial: its Signal Report");
        commit("Sprint 273 card: the gates");
        let work = commit("Sprint 273: the gates' base");
        // origin/main at the work commit, as a push before the gates leaves it
        git(&["update-ref", "refs/remotes/origin/main", &work]);
        assert_eq!(base(), partial, "the newest close, not the pushed work commit");
        let close = commit("Sprint 273 closed: its Signal Report");
        commit("Sprint 274 card: two vCPUs");
        assert_eq!(base(), close);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Sprint 232: a sprint from 183 whose entry is in the tail archive needs its paragraph in ## Built; one before 183,
    /// or one still in the tail, does not.
    #[test]
    fn a_rolled_sprint_has_its_built_paragraph() {
        let blackboard =
            "## Built\n- **d** — Sprint 183 (a). x\n- **d** — Sprint 1840 (b). y\n\n## Deferred\n- Sprint 184 (c)\n";
        let archive = "# a\n### Sprint 182 (d, closed)\n### Sprint 183 (d, closed)\n### Sprint 184 (d, closed)\n";
        assert_eq!(
            unbuilt(blackboard, archive, ""),
            [184],
            "Deferred's line and Sprint 1840 do not stand for 184"
        );
        // Sprint 269: a paragraph rolled to the Built archive still stands for its sprint (plant 2 reads ## Built alone)
        assert_eq!(
            unbuilt(blackboard, archive, "# Built: archive\n\n- **d** — Sprint 184 (c). z\n"),
            Vec::<u32>::new()
        );
    }

    /// Sprint 212 (reviewer-3's High 2 of its review of Sprint 211): the run a later entry cites for a close must have
    /// concluded success, or the close's own entry names it failed; a run not on file is named; no citation, pending.
    #[test]
    fn a_close_is_held_to_the_conclusion_of_its_ci_run() {
        let ci = "# header\n11\taaa\tsuccess\tt\tci\n22\tbbb\tfailure\tt\tci\n44\tddd\tsuccess\tt\twindows-probe\n";
        let tail = "### Sprint 211\n- **Closed:** Sprint 210's CI run 11 (head aaa) passed.\n\
                    ### Sprint 212\n- **Closed:** Sprint 211's CI run (22, head bbb) failed.\n\
                    ### Sprint 213\n- **Closed:** Sprint 212's CI run 44 passed.\n";
        let holds = |_: &str| Some(true);
        assert!(ci_held(210, "an entry", tail, Some(ci), &holds).is_empty());
        let named = ci_held(211, "an entry", tail, Some(ci), &holds);
        assert_eq!(named.len(), 1, "{named:?}");
        assert!(named[0].contains("its CI run 22 concluded failure"), "{named:?}");
        assert!(ci_held(211, "its run 22 failed, repaired later", tail, Some(ci), &holds).is_empty());
        let unread = ci_held(210, "an entry", "Sprint 210's CI run 33 passed", Some(ci), &holds);
        assert!(unread[0].contains("33 is not in"), "{unread:?}");
        assert!(
            ci_held(214, "an entry", tail, Some(ci), &holds).is_empty(),
            "no later entry cites 214's run: pending"
        );
        // Sprint 216: the run of another workflow, a head that does not hold the close, and a waiver in another clause
        let other = ci_held(212, "an entry", tail, Some(ci), &holds);
        assert!(
            other[0].contains("of the workflow \"windows-probe\", not ci"),
            "{other:?}"
        );
        let before = ci_held(210, "an entry", tail, Some(ci), &|_: &str| Some(false));
        assert!(
            before[0].contains("ran on aaa, which does not hold the sprint's close"),
            "{before:?}"
        );
        // Sprint 232: a cited run with no close commit to hold it to is named
        let unclosed = ci_held(210, "an entry", tail, Some(ci), &|_: &str| None);
        assert!(
            unclosed[0].contains("no commit \"Sprint 210 closed:\", or \"Sprint 210: \" with its card done, is found"),
            "{unclosed:?}"
        );
        let elsewhere = ci_held(211, "its run 22 passed; the gates failed once", tail, Some(ci), &holds);
        assert_eq!(
            elsewhere.len(),
            1,
            "\"failed\" in another clause waives nothing: {elsewhere:?}"
        );
    }

    /// A partial close is a close (Sprint 206: Sprint 205's "closed-partial:" commit failed the walk on CI).
    #[test]
    fn a_close_is_closed_or_closed_partial() {
        assert!(is_close(
            "Sprint 205 closed-partial: its Signal Report; BLACKBOARD",
            205
        ));
        assert!(is_close("Sprint 204 closed: its Signal Report; BLACKBOARD", 204));
        assert!(!is_close("Sprint 205 closed partial: its Signal Report", 205));
        assert!(!is_close("Sprint 2050 closed: x", 205));
    }

    /// Sprint 255: the one design change a close made stands by its commit and its path; another design path in that
    /// commit, or that path in another commit, is still outside the bookkeeping paths.
    #[test]
    fn a_named_design_change_passes_that_path_in_that_commit_alone() {
        let commit = "8d18ece8aae5d283afb2be52739017c8d5d6a357";
        let design = "docs/design-translation-cache-2026-10-30.md";
        assert!(named_design_change(commit, design));
        assert!(!named_design_change(commit, "docs/design-rust-host-2026-10-24.md"));
        assert!(!named_design_change("223ae62f0eb749c339b867fbfba8387886f982f1", design));
        assert!(!is_bookkeeping(design, 254), "a design is not bookkeeping for a close");
    }

    #[test]
    fn each_numbered_plant_needs_its_own_quote() {
        assert_eq!(
            numbered_plants(&section(CARD, "## observation contract")),
            [1, 2].into()
        );
        assert!(unquoted_numbers(CARD).is_empty());
        // a value in parentheses is not a plant's number
        assert!(numbered_plants("- **Planted faults:**\n  2. The slot unwritten (0): named").is_empty());
        // plant 1's quote removed: the card fails on 1 though plant 2 is quoted
        let one_unquoted = CARD.replace("\"88 RCR CF: case 206\"", "88 RCR CF");
        assert_eq!(unquoted_numbers(&one_unquoted), [1]);
        // a plant that reached no judge, with no replacement quoted after it
        let no_replacement = CARD.replace("Replaced: the judge failed, \"91 ADD_LOCK fault rip\".", "");
        assert_eq!(unquoted_numbers(&no_replacement), [2]);
    }

    #[test]
    fn a_tag_named_and_not_fired_is_reported_not_fired() {
        let tags: BTreeSet<String> = ["SESSION_INIT", "SESSION_COMPLETED"].map(String::from).into();
        let mut fired = Counts::default();
        fired.add("SESSION_INIT", 1);
        fired.add("OTHER_EVENT", 2);
        assert_eq!(
            emits_check("SESSION_INIT and SESSION_COMPLETED", &fired, &tags),
            [
                "- `SESSION_COMPLETED`: NOT FIRED",
                "- `SESSION_INIT`: fired 1 time",
                "- fired, not named in Emits: `OTHER_EVENT` (2)"
            ]
        );
    }
}
