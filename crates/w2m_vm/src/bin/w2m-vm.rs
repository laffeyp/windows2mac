// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright (C) 2026 Peter Laffey
//! `w2m-vm`, the Rust host as a program (Sprint 158; step 3 of `docs/rust-port-plan-2026-10-24.md`): it loads a guest,
//! runs it on its vCPUs (one unless `--vcpus` asks more; a child its parent's count) with the host compiling the blocks
//! the VM's C declines (`w2m_vm::run::run_compiling`), writes the
//! guest's standard output to a file, and writes the run's record, `record_translations`' events
//! (`w2m_vm::record`), to its own standard output in substrate's line protocol.
//!
//! Substrate runs it as a Producer (`harness/w2m-vm-sleeper.toml`). Usage, paths relative to the repository root:
//! `w2m-vm <guest.exe> --output <file>`. A run that does not end at ExitProcess fails the Producer, naming its stop;
//! its record then holds no SESSION_COMPLETED.
//!
//! Step 3's measurements (Sprint 163; `run_measurements` runs these as its children):
//! - `w2m-vm <guest.exe> --output <file> --serve-times <json>` also writes each served exit's host time by the exit's
//!   kind, with the run's own exit tally, as JSON: `{"kinds": {"hvc 8": [ns, ...]}, "exits": {"8": n}}`.
//! - `w2m-vm --wfe-probe` runs a guest of 1,000 WFE and then, separately, 1,000 WFI, each ending in `hvc #0`, and
//!   prints `{"wfe": {"exits": n, "ended": bool}, "wfi": ...}`: the WFx traps (ESR EC 0x01, ISS bit 0 1 for WFE) the
//!   framework gave, and whether the run reached its `hvc #0` before a one-second watchdog stopped it (a WFE or WFI that
//!   does not exit and is not woken waits until then).
//!
//! Step 6's figures on a record (Sprint 337; `run_measurements` runs these too):
//! - `w2m-vm <guest.exe> --vcpus <n> --output <file> --vcpu-figures <json>` also writes the run's vCPU count, each
//!   vCPU's count of runs, its locked model steps and each turn's start in ns, as JSON: `{"vcpus": n, "runs_by_vcpu":
//!   [r, ...], "locked_steps": s, "turn_start_ns": [ns, ...]}`.
//! - `w2m-vm --capabilities` prints what `vcpus_allowed` and the run-loop design read of this host, as JSON:
//!   `{"feat_lse2": v, "id_aa64mmfr2_el1": "0x...", "feat_bbm_level": l}`, `v` `hypervisor::feature("FEAT_LSE2")` (null
//!   when the kernel names no such feature) and `l` bits 55:52 of the register as a vCPU reads it.

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    eprintln!("w2m-vm needs Hypervisor.framework on Apple silicon");
    std::process::exit(2);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn main() -> std::process::ExitCode {
    match run::main() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("w2m-vm: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod run {
    use std::collections::BTreeSet;
    use std::fs;
    use std::io::{self, BufRead, Write};
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    use cpu_cases::sha256;
    use guest_runtime::layout::{IPA_BASE, RUNTIME_IMAGE_VA, runtime_defines};
    use hypervisor::{Vcpu, Vm, memory};
    use w2m_vm::compile::HostCompiler;
    use w2m_vm::guest::{Guest, vm_compiler_symbols};
    use w2m_vm::process::Start;
    use w2m_vm::record::translation_lines;
    use w2m_vm::run::{Outcome, Stop, run_compiling};

    /// The run's limit, as `tests/test_timed_waits.py`'s Machine sets it.
    const MAX_STEPS: u64 = 1 << 40;
    /// a guest run's limit, family_run.py `run_in_vm`'s `timeout_ms=60_000` (Sprint 197)
    const GUEST_SECONDS: u64 = 60;
    /// the batch run's limit, `run_frontier.py`'s `--timeout-seconds` default (Sprint 210), and the grace its record
    /// states, `KILL_GRACE_SECONDS` (run_frontier.py 73)
    const GAME_SECONDS: u64 = 10_800;
    const KILL_GRACE_SECONDS: u64 = 60;
    use w2m_vm::cache_file::CACHED_IMAGE;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    fn text(path: &Path) -> Result<String, String> {
        fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The WFx probe's two runs (Sprint 163): each instruction 1,000 times, then `hvc #0`.
    const WFX_COUNT: usize = 1000;
    const WFE: u32 = 0xd503_205f; // clang, 2026-10-27
    const WFI: u32 = 0xd503_207f;
    const HVC_0: u32 = 0xd400_0002;
    /// EC 0x01: a trapped WFI or WFE (Arm ARM, ESR_ELx); ISS bit 0 (TI) 1 for WFE.
    const EC_WFX: u8 = 0x01;

    /// `--wfe-probe`: how many of each WFx the framework traps, and whether each run reached its `hvc #0`.
    fn wfe_probe() -> Result<(), String> {
        use hypervisor::{Exit, GuestMemory, Reg};
        use std::sync::mpsc;
        use std::time::Duration;
        const CODE_IPA: u64 = 0x1_0000;
        const WFI_AT: usize = 0x2000;
        let mut mem = GuestMemory::new(64 * 1024).map_err(|e| e.to_string())?;
        let program = |word: u32| {
            let mut words = vec![word; WFX_COUNT];
            words.push(HVC_0);
            words
        };
        mem.write_words(0, &program(WFE));
        mem.write_words(WFI_AT, &program(WFI));
        let vm = Vm::new(40).map_err(|e| format!("{e:?}"))?;
        vm.map(&mem, CODE_IPA, memory::READ | memory::EXEC)
            .map_err(|e| format!("{e:?}"))?;
        let vcpu = Vcpu::new(&vm).map_err(|e| format!("{e:?}"))?;
        let mut result = serde_json::Map::new();
        for (name, at, is_wfe) in [("wfe", 0usize, true), ("wfi", WFI_AT, false)] {
            vcpu.set_reg(Reg::Pc, CODE_IPA + at as u64)
                .map_err(|e| format!("{e:?}"))?;
            vcpu.set_reg(Reg::Cpsr, 0x3c5).map_err(|e| format!("{e:?}"))?; // EL1h, D A I F masked
            let (done, wait) = mpsc::channel::<()>();
            let handle = vcpu.handle();
            let (mut exits, mut ended) = (0u64, false);
            std::thread::scope(|s| -> Result<(), String> {
                // the watchdog: a WFx that neither exits nor wakes waits until it stops the vCPU
                s.spawn(move || {
                    if wait.recv_timeout(Duration::from_secs(1)).is_err() {
                        let _ = handle.stop();
                    }
                });
                loop {
                    let exit = vcpu.run().map_err(|e| format!("{e:?}"))?;
                    match exit {
                        Exit::VtimerActivated => vcpu.set_vtimer_mask(true).map_err(|e| format!("{e:?}"))?,
                        Exit::Canceled => break,
                        Exit::Exception { syndrome, .. } if exit.exception_class() == Some(EC_WFX) => {
                            if (syndrome & 1 == 1) != is_wfe {
                                return Err(format!("{name}: a trap of the other kind, ESR 0x{syndrome:x}"));
                            }
                            exits += 1;
                            let pc = vcpu.reg(Reg::Pc).map_err(|e| format!("{e:?}"))?;
                            vcpu.set_reg(Reg::Pc, pc + 4).map_err(|e| format!("{e:?}"))?; // the trapped WFx done
                        }
                        _ if exit.hvc_immediate() == Some(0) => {
                            ended = true;
                            break;
                        }
                        other => return Err(format!("{name}: an exit the probe does not expect, {other:?}")),
                    }
                }
                let _ = done.send(());
                Ok(())
            })?;
            let mut entry = serde_json::Map::new();
            entry.insert("exits".into(), exits.into());
            entry.insert("ended".into(), ended.into());
            result.insert(name.into(), entry.into());
        }
        println!("{}", serde_json::Value::Object(result));
        Ok(())
    }

    /// `--capabilities` (Sprint 337): FEAT_LSE2 as `vcpus_allowed` reads it, and the FEAT_BBM level a vCPU reads in
    /// `ID_AA64MMFR2_EL1.BBM`, bits 55:52, as Sprint 303's test reads it (`crates/hypervisor/tests/id_registers.rs`).
    fn capabilities() -> Result<(), String> {
        let vm = Vm::new(40).map_err(|e| format!("{e:?}"))?;
        let vcpu = Vcpu::new(&vm).map_err(|e| format!("{e:?}"))?;
        let mmfr2 = vcpu
            .sys_reg(hypervisor::sys_reg::ID_AA64MMFR2_EL1)
            .map_err(|e| format!("ID_AA64MMFR2_EL1: {e:?}"))?;
        println!(
            "{}",
            serde_json::json!({
                "feat_lse2": hypervisor::feature("FEAT_LSE2"),
                "id_aa64mmfr2_el1": format!("{mmfr2:#018x}"),
                "feat_bbm_level": (mmfr2 >> 52) & 0xF,
            })
        );
        Ok(())
    }

    /// A family's start options into `start`, as `vm_inputs` gives them (`family_run.py` 2889-2902 at the tag; Sprint
    /// 231): the command line `"C:\w2m\app\probe.exe" <arguments>`, the environment block, the GUI start, the
    /// foreground held, the instruction clock. Answers the output file the rows are read from. A key `vm_inputs` does
    /// not give is an error: a run must start as its family starts, or not at all.
    fn family_options(start: &mut Start, options: &serde_json::Value) -> Result<Option<String>, String> {
        let options = options.as_object().ok_or("--start: not a JSON object")?;
        let text = |v: &serde_json::Value, k: &str| {
            v.as_str()
                .map(str::to_string)
                .ok_or(format!("--start: {k} is not a string"))
        };
        let flag = |v: &serde_json::Value, k: &str| v.as_bool().ok_or(format!("--start: {k} is not true or false"));
        let mut output_file = None;
        for (k, v) in options {
            match k.as_str() {
                "arguments" => start.command_line = Some(format!("\"C:\\w2m\\app\\probe.exe\" {}", text(v, k)?)),
                "environment" => {
                    let block = v.as_array().ok_or("--start: environment is not a list")?;
                    start.environment = block.iter().map(|e| text(e, k)).collect::<Result<_, _>>()?;
                }
                "gui" => start.gui = flag(v, k)?,
                "foreground_held" => start.foreground_held = flag(v, k)?,
                "instruction_clock" => {
                    if flag(v, k)? {
                        start.instruction_clock = Some((CLOCK_RATE, REFERENCE_START));
                    }
                }
                "output_file" => output_file = Some(text(v, k)?),
                other => return Err(format!("--start: {other} is not a start option vm_inputs gives")),
            }
        }
        Ok(output_file)
    }

    /// `serve`, each file it is told to write stamped with the sources the run read: an earlier run's files cleared at
    /// the start (`run_outputs::clear`) and the stamp written after the run beside each such file it wrote, so a test
    /// refuses a file of other sources and a file a run did not reach (Sprints 288 and 289; reviewer-3's Lows 1 at 287
    /// and 288). One stamp a run, its `git` call about 40 ms.
    pub fn main() -> Result<(), String> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let written = w2m_vm::run_outputs::written(&root(), &args);
        if written.is_empty() {
            return serve();
        }
        w2m_vm::run_outputs::clear(&root(), &args)?;
        let made = w2m_vm::built_from::run_stamp(&root())?;
        let served = serve();
        let stamped = written
            .iter()
            .filter(|f| f.is_file())
            .try_for_each(|f| w2m_vm::built_from::stamp(f, &made));
        served.and(stamped)
    }

    fn serve() -> Result<(), String> {
        let started = Instant::now();
        let mut args: Vec<String> = std::env::args().skip(1).collect();
        // the QoS class this process runs at, for a measurement's baseline (Sprint 240): what the run that follows
        // from the same shell inherits
        if args.first().is_some_and(|a| a == "--qos-class") {
            println!("{}", w2m_vm::host_state::qos_class());
            return Ok(());
        }
        // a guest on the instruction clock, `family_run.INSTRUCTION_CLOCK` as `run_guest` passes it (Sprint 199); taken
        // wherever it stands, as the other flags are (Sprint 230: read only as the last argument, it was left in the
        // list behind `--max-steps`, and the run stopped at the usage)
        let instruction_clock = match args.iter().position(|a| a == "--instruction-clock") {
            Some(i) => {
                args.remove(i);
                true
            }
            None => false,
        };
        // the in-VM compiler's calls timed by the monitor code (Sprint 247), for a measurement run; the gates' run
        // leaves it off, so its monitor code is the Python's word for word
        let time_compile = match args.iter().position(|a| a == "--time-compile") {
            Some(i) => {
                args.remove(i);
                true
            }
            None => false,
        };
        // the instructions retired at each in-VM compile and install, written by the monitor code (Sprint 266), for
        // card 5's gate; off, the monitor code is the Python's word for word
        let instructions_at_compile = match args.iter().position(|a| a == "--instructions-at-compile") {
            Some(i) => {
                args.remove(i);
                true
            }
            None => false,
        };
        // the game's runtime word timed (Sprint 386, card M of docs/design-host-requests-off-the-runtime-word-2026-11-26.md):
        // its takings drained at exits and split by host request class, and the run's lock timed, written to the JSON
        // file and a table beside it; a scratch run, its image and monitor code the timed ones, never the gates' run. A
        // guest's `--runtime-word` is the measure below, taken in place of `--output`'s others
        let game_word = match (
            args.iter().any(|a| a == "--game"),
            args.iter().position(|a| a == "--runtime-word"),
        ) {
            (true, Some(i)) if args.len() >= i + 2 => Some(args.drain(i..i + 2).nth(1).unwrap()),
            (true, Some(_)) => return Err("--runtime-word <json>".into()),
            _ => None,
        };
        // a family's start (Sprint 231): the JSON object `family_known` prints in the lookup's column 7
        let family_start = match args.iter().position(|a| a == "--start") {
            Some(i) if args.len() >= i + 2 => {
                let text = args.drain(i..i + 2).nth(1).unwrap();
                Some(serde_json::from_str::<serde_json::Value>(&text).map_err(|e| format!("--start {text}: {e}"))?)
            }
            Some(_) => return Err("--start <json>".into()),
            None => None,
        };
        // a file beside probe.exe under its name, as `run_in_vm` writes a family's DLL when `dll_on_disk` (Sprint 204)
        let beside = match args.iter().position(|a| a == "--beside") {
            Some(i) if args.len() >= i + 3 => {
                let file: Vec<String> = args.drain(i..i + 3).skip(1).collect();
                Some((file[0].clone(), file[1].clone()))
            }
            Some(_) => return Err("--beside <name> <file>".into()),
            None => None,
        };
        // the exit ledger (Sprint 206): this process's rows at the path, each child's at the path and ".<pid>"
        let ledger = match args.iter().position(|a| a == "--exit-ledger") {
            Some(i) if args.len() >= i + 2 => Some(args.drain(i..i + 2).nth(1).unwrap()),
            Some(_) => return Err("--exit-ledger <tsv>".into()),
            None => None,
        };
        // the translation cache's file (Sprint 254): UnityPlayer.dll's walked blocks made under the game's setup, into the
        // directory, and the run not started
        let make_cache = match args.iter().position(|a| a == "--make-cache") {
            Some(i) if args.len() >= i + 2 => Some(args.drain(i..i + 2).nth(1).unwrap()),
            Some(_) => return Err("--make-cache <directory>".into()),
            None => None,
        };
        // the translation cache in use (Sprint 257): the file with the game's key read from the directory, the run
        // refused without one
        let cache = match args.iter().position(|a| a == "--cache") {
            Some(i) if args.len() >= i + 2 => Some(args.drain(i..i + 2).nth(1).unwrap()),
            Some(_) => return Err("--cache <directory>".into()),
            None => None,
        };
        // the whole-block judge (Sprint 252): each in-VM compile against the Rust translator's, written to the path
        let judge = match args.iter().position(|a| a == "--judge-blocks") {
            Some(i) if args.len() >= i + 2 => Some(args.drain(i..i + 2).nth(1).unwrap()),
            Some(_) => return Err("--judge-blocks <tsv>".into()),
            None => None,
        };
        // the batch run's end (Sprint 219): the reference log's line count and the Windows main thread's calls
        let log_lines = match args.iter().position(|a| a == "--log-lines") {
            Some(i) if args.len() >= i + 2 => {
                let n = args.drain(i..i + 2).nth(1).unwrap();
                Some(n.parse::<usize>().map_err(|e| format!("--log-lines {n}: {e}"))?)
            }
            Some(_) => return Err("--log-lines <count>".into()),
            None => None,
        };
        let main_calls = match args.iter().position(|a| a == "--main-thread-calls") {
            Some(i) if args.len() >= i + 2 => Some(args.drain(i..i + 2).nth(1).unwrap()),
            Some(_) => return Err("--main-thread-calls <tsv>".into()),
            None => None,
        };
        // the run's vCPUs (Sprint 308), 1 by default, refused above it by name before any VM is made; a child process,
        // started `--child` alone, never has the option: it runs on the count its start line carries, its parent's
        // (Sprint 365)
        let vcpus = match args.iter().position(|a| a == "--vcpus") {
            Some(i) if args.len() >= i + 2 => {
                let n = args.drain(i..i + 2).nth(1).unwrap();
                n.parse::<u32>().map_err(|e| format!("--vcpus {n}: {e}"))?
            }
            Some(_) => return Err("--vcpus <count>".into()),
            None => 1,
        };
        // the diagnostics that read every exit in order; not the batch run's end (`--log-lines`, refused here from Sprint
        // 308 to 366), which reads at an answered request under the run's lock, whichever vCPU answers it (Sprint 367)
        let diagnostics: Vec<&str> = [(ledger.is_some(), "--exit-ledger"), (judge.is_some(), "--judge-blocks")]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect();
        // `--instruction-clock` takes the instruction clock, and the batch run (`--game`) on one vCPU (`game_clock`); a
        // family's start may take it too, checked again once its options are read
        let lse2 = hypervisor::feature("FEAT_LSE2");
        let game_clock = if args.iter().any(|a| a == "--game") {
            game_clock(vcpus, lse2, &diagnostics)?
        } else {
            w2m_vm::run::vcpus_allowed(vcpus, lse2, &diagnostics, instruction_clock)?;
            None
        };
        // a guest run's instruction budget (Sprint 221): the family sweep ends a hang by count
        let max_steps = match args.iter().position(|a| a == "--max-steps") {
            Some(i) if args.len() >= i + 2 => {
                let n = args.drain(i..i + 2).nth(1).unwrap();
                Some(n.parse::<u64>().map_err(|e| format!("--max-steps {n}: {e}"))?)
            }
            Some(_) => return Err("--max-steps <instructions>".into()),
            None => None,
        };
        let end = match (log_lines, main_calls) {
            (Some(lines), Some(file)) => Some((lines, file)),
            (None, None) => None,
            _ => return Err("--log-lines and --main-thread-calls go together".into()),
        };
        if args == ["--wfe-probe"] {
            return wfe_probe();
        }
        if args == ["--capabilities"] {
            return capabilities();
        }
        let usage = "usage: w2m-vm <guest.exe> --output <file> [--serve-times <json> | --runtime-word <json> | \
                     --vcpu-figures <json> | --stop <tsv>] [--vcpus <count>] [--beside <name> <file>] [--exit-ledger \
                     <tsv>] [--instruction-clock] | w2m-vm --game <directory> <program.exe> --output <file> --stop \
                     <tsv> [--vcpus <count>] [--log-lines <count> --main-thread-calls <tsv>] [--time-compile] \
                     [--instructions-at-compile] | w2m-vm --wfe-probe | w2m-vm --capabilities";
        if let [flag, page_fd, memory_fd, slot] = args.as_slice()
            && flag == "--child"
        {
            let n = |s: &String| s.parse::<u64>().map_err(|e| format!("--child {s}: {e}"));
            return child(n(page_fd)? as i32, n(memory_fd)? as i32, n(slot)? as usize);
        }
        if let [flag, directory, program, out_flag, output, stop_flag, stop_file] = args.as_slice()
            && flag == "--game"
            && out_flag == "--output"
            && stop_flag == "--stop"
        {
            return game(
                Path::new(directory),
                program,
                output,
                stop_file,
                GameOptions {
                    vcpus,
                    clock: game_clock,
                    ledger: ledger.as_deref(),
                    end,
                    time_compile,
                    instructions_at_compile,
                    judge: judge.as_deref(),
                    make_cache: make_cache.as_deref(),
                    cache: cache.as_deref(),
                    word: game_word.as_deref(),
                },
            );
        }
        // (guest, output, the measure asked for and its file); every path relative to the repository root
        let (guest_path, output, measure) = match args.as_slice() {
            [guest, flag, output] if flag == "--output" => (guest, output, None),
            [guest, flag, output, which, file]
                if flag == "--output"
                    && (which == "--serve-times"
                        || which == "--runtime-word"
                        || which == "--vcpu-figures"
                        || which == "--stop") =>
            {
                (guest, output, Some((which.as_str(), file)))
            }
            _ => return Err(usage.into()),
        };
        let mut start = Start::console("probe.exe");
        start.time_runtime_word = matches!(measure, Some(("--runtime-word", _)));
        if instruction_clock {
            start.instruction_clock = Some((CLOCK_RATE, REFERENCE_START));
        }
        let output_file = match &family_start {
            Some(options) => family_options(&mut start, options)?,
            None => None,
        };
        // a family's start on the instruction clock runs on the wall clock above one vCPU (Sprint 360): that clock stays
        // on one vCPU (`vcpus_allowed`), as QEMU's icount runs its vCPUs in turn, and the batch run on several vCPUs is on
        // the wall clock too (census G3); `--instruction-clock` asked by name is still refused below
        if vcpus > 1 && !instruction_clock && start.instruction_clock.take().is_some() {
            eprintln!("w2m-vm: the family's instruction clock runs on one vCPU; on {vcpus} vCPUs, the wall clock");
        }
        // a refusal of the start's vCPUs, before any VM, is the run's stop when one is asked for (Sprint 351: the family
        // runs on the instruction clock, refused on two vCPUs and held by name to it in the family test until Sprint 360,
        // which runs them on the wall clock there); the run loop refuses the clock above one vCPU too, for every caller
        // (Sprint 365), the fallback above applied before it
        if let Err(why) = w2m_vm::run::vcpus_allowed(vcpus, lse2, &[], start.instruction_clock.is_some()) {
            if let Some(("--stop", file)) = measure {
                fs::write(root().join(file), format!("{why}\n")).map_err(|e| format!("{file}: {e}"))?;
            }
            return Err(why);
        }
        // the count the run's requests read, and its children's (Sprint 365: `child_start` carries it); the game's start
        // takes it in `game` (Sprint 367)
        start.vcpus = vcpus;
        let root = root();
        start.program_path = Some(root.join(guest_path));
        // the Producer's input arrives as one JSON line; this run takes none, but the line is read so the pipe closes
        let mut input = String::new();
        io::stdin().lock().read_line(&mut input).map_err(|e| e.to_string())?;

        // the guest, as `tests/test_timed_waits.py` `run_guest` loads it: the program's own name probe.exe
        let data = fs::read(root.join(guest_path)).map_err(|e| format!("{guest_path}: {e}"))?;
        // the DLL beside the program is the loader's to map when the program imports it (`run_in_vm`'s supply; Sprint
        // 221: static_tls, loader and threads import their own DLL, and with no supply its exports bound to thunks no
        // service answers, 34 family runs stopping on "import <dll>!<export>")
        let beside_bytes = match &beside {
            Some((_, file)) => Some(fs::read(root.join(file)).map_err(|e| format!("--beside {file}: {e}"))?),
            None => None,
        };
        let supply = |dll: &str| match (&beside, &beside_bytes) {
            (Some((name, _)), Some(bytes)) if name.eq_ignore_ascii_case(dll) => Some(bytes.clone()),
            _ => None,
        };
        let loaded = pe_loader::load(&data, Some(&supply), "probe.exe").map_err(|e| format!("{guest_path}: {e:?}"))?;
        // C:\w2m\app: a fresh directory holding the program as probe.exe, as `run_guest` and `run_in_vm` make it
        // (Sprint 204)
        let app = std::env::temp_dir().join(format!("w2m-app-{}", std::process::id()));
        let _ = fs::remove_dir_all(&app);
        fs::create_dir_all(&app).map_err(|e| format!("{}: {e}", app.display()))?;
        fs::write(app.join("probe.exe"), &data).map_err(|e| format!("{}: {e}", app.display()))?;
        if let Some((name, file)) = &beside {
            fs::copy(root.join(file), app.join(name)).map_err(|e| format!("--beside {file}: {e}"))?;
        }
        start.app_root = Some(app.clone());
        let mut guest = guest_of(&root, &loaded, &start)?;
        guest.served.files = Some(w2m_vm::file_bridge::FileBridge::new(&app, false, None)?);
        guest.limited = true;
        let out = run_on_its_vcpus(
            &mut guest,
            &loaded,
            Some(GUEST_SECONDS),
            max_steps.unwrap_or(MAX_STEPS),
            &mut HostCompiler::default(),
        );
        drop(guest.served.files.take());
        // a family's rows from the file its probe writes in the program's directory, empty if it wrote none
        // (`run_in_vm`, family_run.py 2949-2952 at the tag), read before the directory goes; a file not written is
        // named on stderr, so a held run's cause is not only its missing rows (reviewer-3's Low 1 of its review at 231)
        let rows = match &output_file {
            Some(name) => fs::read(app.join(name)).unwrap_or_else(|_| {
                eprintln!("w2m-vm: the output file {name} was not written; its rows are empty");
                Vec::new()
            }),
            None => guest.served.stdout.clone(),
        };
        let _ = fs::remove_dir_all(&app);
        let out = out?;

        fs::write(root.join(output), &rows).map_err(|e| format!("{output}: {e}"))?;
        if let Some(("--stop", file)) = measure {
            // the guest's stop by name, as the game's is written (Sprint 191; reviewer-2's Medium 4 of its review of
            // 185-189: `gates.sh` had read it from stderr with `sed`)
            fs::write(root.join(file), format!("{}\n", stop_name(&out.stop))).map_err(|e| format!("{file}: {e}"))?;
        } else if let Some((which, file)) = measure {
            let json = if which == "--serve-times" {
                let kinds: serde_json::Map<String, serde_json::Value> = out
                    .serve_by_kind
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone().into()))
                    .collect();
                let exits: serde_json::Map<String, serde_json::Value> =
                    out.exits.iter().map(|(k, v)| (k.to_string(), (*v).into())).collect();
                serde_json::json!({ "kinds": kinds, "exits": exits })
            } else if which == "--vcpu-figures" {
                // step 6's figures (Sprint 337): the count the run was given, each vCPU's runs (a vCPU that never ran
                // shows 0), the locked model steps and each turn's start
                serde_json::json!({
                    "vcpus": vcpus,
                    "runs_by_vcpu": out.runs_by_vcpu,
                    "locked_steps": out.locked_steps,
                    "turn_start_ns": out.turn_start_ns,
                })
            } else {
                // the runtime word's takings (Sprint 164): each as [site, wait start, taken, released, the exit count
                // at each of the three], counter ticks
                let w = &out.runtime_word;
                let takings: Vec<[u64; 7]> = w
                    .takings
                    .iter()
                    .map(|t| {
                        [
                            t.site,
                            t.wait_start,
                            t.taken,
                            t.released,
                            t.exits_at_wait_start,
                            t.exits_at_taken,
                            t.exits_at_released,
                        ]
                    })
                    .collect();
                // each leaf lock's takings (Sprint 358): [wait start, taken, released, the lock word as its holder read
                // it at the entry's write], counter ticks
                let locks: serde_json::Map<String, serde_json::Value> = out
                    .locks
                    .iter()
                    .map(|(lock, t)| {
                        let takings: Vec<[u64; 4]> = t
                            .takings
                            .iter()
                            .map(|e| [e.wait_start, e.taken, e.released, e.held])
                            .collect();
                        (
                            lock.as_str().to_string(),
                            serde_json::json!({ "counted": t.counted, "takings": takings }),
                        )
                    })
                    .collect();
                // the guest's own counts, the words of its `.counts` section when it has one (handle_values,
                // semaphore_units, heap_blocks), read at the stop: the bounds `run_measurements` holds the takings to
                let counts: Vec<u64> = loaded.images[0]
                    .pe
                    .sections
                    .iter()
                    .find(|s| s.name == ".counts")
                    .and_then(|s| {
                        let va = loaded.images[0].base + u64::from(s.virtual_address);
                        let at = guest.offset(va)?;
                        let words = (u64::from(s.virtual_size) / 8).min(64);
                        Some((0..words).map(|i| guest.memory_view().read_u64(at + 8 * i)).collect())
                    })
                    .unwrap_or_default();
                serde_json::json!({
                    "counted": w.counted,
                    "counted_in_c": w.counted_in_c,
                    "takings": takings,
                    "locks": locks,
                    "counts": counts,
                })
            };
            // relative to the repository root, as `--output` is (the review of 2026-10-27 found it relative to the
            // working directory)
            fs::write(root.join(file), json.to_string()).map_err(|e| format!("{file}: {e}"))?;
        }
        if !matches!(out.stop, Stop::ExitProcess { .. }) {
            return Err(format!(
                "{guest_path} stopped at {}, not at ExitProcess",
                stop_name(&out.stop)
            ));
        }
        let blocks: Vec<(u64, u64, u64)> = out.translations.iter().map(|t| (t.start, t.end, t.code)).collect();
        let mut stdout = io::stdout().lock();
        for line in translation_lines(&sha256(&data), loaded.entry, &blocks, started.elapsed()) {
            writeln!(stdout, "{line}").map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// An exit ledger at `path`, its process column hashed with the runtime image's addresses named against the frozen
    /// host's image (Sprint 352, `exit_ledger::Renaming`), as the frozen-host fixture the ledger is compared with holds
    /// them. The frozen image is the one `batch_run.rs` reads; without it the ledger is refused, not hashed raw.
    fn ledger_at(root: &Path, path: &Path) -> Result<w2m_vm::exit_ledger::Ledger, String> {
        use guest_runtime::layout::RUNTIME_IMAGE_SIZE;
        let (_, ours) = guest_runtime::build(root, &runtime_defines(), RUNTIME_IMAGE_VA)
            .map_err(|e| format!("the guest runtime's build: {e:?}"))?;
        let (_, frozen) = guest_runtime::frozen_python_image(root, &runtime_defines(), RUNTIME_IMAGE_VA)
            .map_err(|e| format!("the exit ledger's frozen image: {e:?}"))?;
        let mut ledger = w2m_vm::exit_ledger::Ledger::create(path)?;
        ledger.renaming = Some(w2m_vm::exit_ledger::Renaming::new(
            &ours,
            &frozen,
            RUNTIME_IMAGE_VA,
            RUNTIME_IMAGE_SIZE,
        ));
        Ok(ledger)
    }

    /// The guest for `loaded` and `start`: the runtime image the build makes, its services, the exported modules and
    /// the VM compiler's symbols, as `tests/test_timed_waits.py` builds a VM.
    fn guest_of(root: &Path, loaded: &pe_loader::Loaded, start: &Start) -> Result<Guest, String> {
        // the image with its leaf locks timed when the run times its runtime word (Sprint 358)
        let defines = w2m_vm::guest::runtime_defines_for(start.time_runtime_word);
        let (_, image) = guest_runtime::build(root, &defines, RUNTIME_IMAGE_VA)
            .map_err(|e| format!("the guest runtime's build: {e:?}"))?;
        let services = guest_runtime::services::services(
            &guest_runtime::texts(root).map_err(|e| format!("the guest runtime's sources: {e:?}"))?,
        )
        .map_err(|e| format!("the guest runtime's services: {e:?}"))?;
        let exports: serde_json::Value = serde_json::from_str(&text(&root.join("specs/windows_exports.json"))?)
            .map_err(|e| format!("specs/windows_exports.json: {e}"))?;
        let modules: BTreeSet<String> = exports["modules"]
            .as_object()
            .ok_or("specs/windows_exports.json holds no modules")?
            .keys()
            .cloned()
            .collect();
        let symbols = vm_compiler_symbols(&text(&root.join("tools/vm_compiler/stencil_table.h"))?)
            .map_err(|e| format!("tools/vm_compiler/stencil_table.h: {e:?}"))?;
        Guest::new(loaded, &image, &services, start, &modules, &symbols).map_err(|e| format!("the guest: {e:?}"))
    }

    /// The guest run on its start's vCPUs (`Start::vcpus`: `--vcpus`, or a child's start line; until Sprint 365 this was
    /// `on_one_vcpu`, named for the one count it had before Sprint 308), the host compiling the blocks the VM's C
    /// declines, to its stop, `seconds`, or `max_steps` instructions (`--max-steps`, Sprint 221: a family run that hangs
    /// ends at the same step on every run, not at a wall-clock limit).
    fn run_on_its_vcpus(
        guest: &mut Guest,
        loaded: &pe_loader::Loaded,
        seconds: Option<u64>,
        max_steps: u64,
        host: &mut HostCompiler,
    ) -> Result<Outcome, String> {
        let vm = Vm::new(40).map_err(|e| format!("{e:?}"))?;
        vm.map(&guest.memory, IPA_BASE, memory::READ | memory::WRITE | memory::EXEC)
            .map_err(|e| format!("{e:?}"))?;
        // a guest's run stops at GUEST_SECONDS, as family_run.py's `run_in_vm` stops a probe at 60 s (`timeout_ms`), so
        // a guest that spins fails by name rather than hanging the gates (Sprint 197); the batch run at GAME_SECONDS,
        // the bound its record states (Sprint 210); the run makes its vCPU and the limit's timer (Sprint 326)
        let limit = seconds.map(std::time::Duration::from_secs);
        let out = run_compiling(guest, loaded, &vm, limit, max_steps, host).map_err(|e| format!("{e:?}"))?;
        // the turn's start against an exit's service, the run-loop design's measure of its first form (Sprint 324)
        let at = |ns: &[u64], part: usize| {
            let mut v = ns.to_vec();
            v.sort_unstable();
            v.get((v.len() * part / 100).min(v.len().saturating_sub(1)))
                .copied()
                .unwrap_or(0)
        };
        eprintln!(
            "w2m-vm: the turn's start: median {} ns, 99th percentile {} ns, {} turns; an exit's service: median {} ns",
            at(&out.turn_start_ns, 50),
            at(&out.turn_start_ns, 99),
            out.turn_start_ns.len(),
            at(&out.serve_ns, 50)
        );
        // every run's count of locked model steps, each with every other vCPU stopped (Sprint 331), which a guest's test
        // holds to its known count; the batch run's stop file holds the game's
        eprintln!("w2m-vm: {} model steps of a locked form", out.locked_steps);
        // the process's vCPUs and each one's count of runs (Sprint 365): a child's line beside its parent's on the
        // stderr they share says the child ran on its run's vCPUs, its parent's count
        eprintln!(
            "w2m-vm: process {} on {} vCPUs, runs by vCPU {:?}",
            guest.served.process.process_id,
            guest.start.vcpus.max(1),
            out.runs_by_vcpu
        );
        Ok(out)
    }

    /// A stop by its kind and reason, without host addresses, which move when the runtime image is rebuilt (Sprint
    /// 186): what `store/batch_run/first-stop-2026-10-28.tsv` holds.
    fn stop_name(stop: &Stop) -> String {
        match stop {
            Stop::HostRequest { op, why, .. } => format!("HostRequest op {op}: {why}"),
            Stop::HostFailure { op, why, .. } => format!("HostFailure op {op}: {why}"),
            Stop::Hvc { number, .. } => format!("Hvc {number}"),
            Stop::Handover { why, .. } => format!("Handover: {why}"),
            Stop::Model { rip, why } => format!("Model at 0x{rip:x}: {why}"),
            Stop::TimeLimit => "the run's time limit".into(),
            Stop::StepLimit { count, max, pc } => format!("StepLimit: {count} of {max} steps at pc 0x{pc:x}"),
            Stop::ReferenceEnd(why) => format!("ReferenceEnd: {why}"),
            // the frozen host's `Unimplemented(f"import {name}")` (vm_backend 5263)
            Stop::Import { name, .. } => format!("import {name}"),
            other => format!("{other:?}"),
        }
    }

    /// `USER_ENVIRONMENT` (vm_backend 342-343): the environment the batch run's game starts with, its USERPROFILE the
    /// laptop's profile, C:\Users\w2m (Sprint 381; `store/reference_machine/profile-lap-20261128T042841141Z-4c0653e2.json`
    /// `user.profile`), where vm_backend gave the runners' C:\Users\runneradmin.
    const USER_ENVIRONMENT: [&str; 3] = [
        "TEMP=C:\\Users\\w2m\\AppData\\Local\\Temp",
        "TMP=C:\\Users\\w2m\\AppData\\Local\\Temp",
        "USERPROFILE=C:\\Users\\w2m",
    ];
    /// `BATCH_ARGUMENTS` (scripts/run_frontier.py 64)
    const BATCH_ARGUMENTS: &str = "-batchmode -nographics -logFile \"C:\\w2m\\unity.log\"";
    /// `CLOCK_RATE` and `REFERENCE_START` (scripts/run_frontier.py 68-69): instructions a second, and the reference
    /// run's start as a FILETIME: to Sprint 383 runner game run 38216081440's, 2026-10-12T07:08:12Z
    /// (134_362_624_920_000_000); from Sprint 384 laptop game run lap-20261014T032442034Z-c8814547-01's, its run id's
    /// stamp, 2026-10-14T03:24:42.034Z, the job's start before the game tree's mirror and check: the run's exec.json,
    /// batch.txt, unity.log and trace record no other start (its profile.json's `taken`, 03:25:14.1195047Z, is the
    /// profile's time within the job, before execution 1)
    const CLOCK_RATE: u64 = 1_400_000_000;
    const REFERENCE_START: u64 = 134_364_218_820_340_000;

    /// The clock the batch run's start takes on `vcpus` vCPUs (Sprint 367; the Decision "Step 6's order after G2,
    /// weighed again at Sprint 366"): `run_frontier.py`'s instruction clock on one, as from Sprint 186; the wall clock
    /// (None) above one, as a family's start falls back to it (Sprint 360), the instruction clock staying on one vCPU
    /// (the Decision "The instruction clock on several vCPUs"), and the batch run on several vCPUs on the wall clock
    /// (census G3). The run's vCPUs refused as any run's are, each reason by name (`vcpus_allowed`), before any VM.
    fn game_clock(vcpus: u32, lse2: Option<i32>, diagnostics: &[&str]) -> Result<Option<(u64, u64)>, String> {
        let clock = (vcpus <= 1).then_some((CLOCK_RATE, REFERENCE_START));
        w2m_vm::run::vcpus_allowed(vcpus, lse2, diagnostics, clock.is_some())?;
        Ok(clock)
    }

    /// The batch run on the Rust host (Sprint 186; reviewer-2's High 1 of its review of 182-184): `program` in
    /// `directory`, its DLLs supplied from the directory, started as `scripts/run_frontier.py` 266-273 starts it (a GUI
    /// program, foreground held, `USER_ENVIRONMENT`, `BATCH_ARGUMENTS`, the instruction clock), run on one vCPU to its
    /// stop, or from Sprint 367 on `--vcpus` vCPUs on the wall clock (`game_clock`); the guest's output to `output` and
    /// the stop to `stop_file`, each relative to the repository root.
    /// `w2m-vm --child <turn page fd> <memory fd> <slot>` (Sprint 197): a child process a supervisor `w2m-vm` started
    /// for a PROCESS_CREATE (`spawner`, kernel.py 437-468), its start one JSON line on standard input. Its program is
    /// the command line's first token, quoted or not, found in C:\w2m\app on the host or, for a run with no program
    /// directory, the parent's own program when the name is its name; its DLLs from the program's directory. It runs
    /// in its turns, on one vCPU, and tells the supervisor its end or its stop. A start that carries `request_server`
    /// (Sprint 364; card 4f3) is a several-vCPU run's: the child opens a `Client` of the request page instead, posts its
    /// maps once, and runs at once with no turns, on the run's vCPUs from Sprint 365 (card 4f4), its KERNEL 33 requests
    /// answered by the first process's request server.
    fn child(page_fd: i32, memory_fd: i32, slot: usize) -> Result<(), String> {
        let mut line = String::new();
        io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
        let s: serde_json::Value = serde_json::from_str(&line).map_err(|e| format!("a child's start: {e}"))?;
        let number = |k: &str| s[k].as_u64().ok_or_else(|| format!("a child's start lacks {k}"));
        let pid = number("pid")?;
        if s["request_server"].as_bool() == Some(true) {
            return child_of_the_request_server(&s, page_fd, memory_fd, slot);
        }
        let link = w2m_vm::turns::ChildLink::open(page_fd, slot, pid)?;
        w2m_vm::turns::end_with_parent()?;
        link.first_turn();
        let run = || -> Result<Outcome, String> {
            let (mut guest, loaded) = child_guest(&s, memory_fd)?;
            // the machine's turns are one vCPU's (the design's "What one vCPU keeps unchanged"): a child of a one-vCPU
            // run runs on one (Sprint 365)
            if guest.start.vcpus != 1 {
                return Err(format!(
                    "a child of the machine's turns runs on one vCPU, and its start carries {}",
                    guest.start.vcpus
                ));
            }
            // the link behind `kernel` (Sprint 362), made before the run, no vCPU yet
            std::sync::Arc::get_mut(&mut guest.kernel)
                .ok_or("a child's kernel lock shared before its run")?
                .set_link(w2m_vm::turns::Link::Child(w2m_vm::turns::ChildLink::open(
                    page_fd, slot, pid,
                )?))?;
            // the child starts at the machine's clock, as `VM.steps` catches every process up at its start (Sprint 199;
            // reviewer-2's High 1 of its review of 196-198: tests/test_timed_waits.py 141-152's plant gives "clock behind")
            w2m_vm::threads::catch_up(&mut guest, link.machine(), 2);
            guest.limited = s["limited"].as_bool().unwrap_or(true);
            let seconds = guest.limited.then_some(GUEST_SECONDS);
            run_on_its_vcpus(&mut guest, &loaded, seconds, MAX_STEPS, &mut HostCompiler::default())
        };
        match run() {
            Ok(out) => match out.stop {
                Stop::ExitProcess { code } => link.end(u64::from(code)),
                other => link.stop(&stop_name(&other)),
            },
            Err(why) => link.stop(&why),
        }
        Ok(())
    }

    /// `w2m-vm --child` of a several-vCPU run (Sprint 364; card 4f3 of
    /// `docs/design-a-process-that-starts-another-2026-11-26.md`): the child opens its slot of the request page, ends
    /// with its parent as the turn form's does, builds its guest as `child_guest` builds it, posts its maps once (the
    /// layout is fixed after load), and runs at once on the run's vCPUs (Sprint 365; card 4f4: its start's `vcpus`, its
    /// parent's), on the wall clock, its `Client` behind `kernel` and its parks posting to the server's verdict; its end
    /// or its stop then posted to the server.
    fn child_of_the_request_server(
        s: &serde_json::Value,
        page_fd: i32,
        memory_fd: i32,
        slot: usize,
    ) -> Result<(), String> {
        let told = w2m_vm::cross_process::Client::open(page_fd, slot)?;
        w2m_vm::turns::end_with_parent()?;
        let run = || -> Result<Outcome, String> {
            let (mut guest, loaded) = child_guest(s, memory_fd)?;
            let client = w2m_vm::cross_process::Client::open(page_fd, slot)?;
            client.post_maps(&guest.layout.maps)?;
            std::sync::Arc::get_mut(&mut guest.kernel)
                .ok_or("a child's kernel lock shared before its run")?
                .set_link(w2m_vm::turns::Link::Client(client))?;
            guest
                .sched
                .link(w2m_vm::threads::ParkPost(std::sync::Arc::clone(&guest.kernel)));
            guest.limited = s["limited"].as_bool().unwrap_or(true);
            let seconds = guest.limited.then_some(GUEST_SECONDS);
            run_on_its_vcpus(&mut guest, &loaded, seconds, MAX_STEPS, &mut HostCompiler::default())
        };
        match run() {
            Ok(out) => match out.stop {
                Stop::ExitProcess { code } => told.end(u64::from(code)),
                other => told.stop(&stop_name(&other)),
            },
            Err(why) => told.stop(&why),
        }
        Ok(())
    }

    /// A child's guest from its start line `s` (Sprint 197; one function for both forms from Sprint 364): its program,
    /// the command line's first token, found in C:\w2m\app on the host or, for a run with no program directory, the
    /// parent's own program when the name is its name; its DLLs from the program's directory; its memory the shared file
    /// `memory_fd`; its bridge and exit ledger the parent's.
    fn child_guest(s: &serde_json::Value, memory_fd: i32) -> Result<(Guest, pe_loader::Loaded), String> {
        let text = |k: &str| s[k].as_str().map(str::to_string);
        let number = |k: &str| s[k].as_u64().ok_or_else(|| format!("a child's start lacks {k}"));
        let pid = number("pid")?;
        let command_line = text("command_line").ok_or("a child's start lacks its command line")?;
        let first = if let Some(rest) = command_line.strip_prefix('"') {
            rest.split('"').next().unwrap_or("").to_string()
        } else {
            command_line.split(' ').next().unwrap_or("").to_string()
        };
        let leaf = first.rsplit(['\\', '/']).next().unwrap_or("").to_string();
        let path = match (text("app_root"), text("program_path"), text("parent_image")) {
            (Some(root), _, _) => w2m_vm::modules::host_file(&PathBuf::from(root), &first)?,
            (None, Some(program), Some(parent)) if leaf.eq_ignore_ascii_case(&parent) => Some(PathBuf::from(program)),
            _ => None,
        }
        .ok_or_else(|| {
            format!("CreateProcessW of {first:?}: no such file (ERROR_FILE_NOT_FOUND is not in the rows)")
        })?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let data = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let here = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let supply = |dll: &str| fs::read(here.join(dll)).ok();
        let loaded = pe_loader::load(&data, Some(&supply), &name).map_err(|e| format!("{name}: {e:?}"))?;
        let mut start = Start::console(&name);
        start.gui = loaded.image.as_ref().is_some_and(|i| i.subsystem == 2);
        start.command_line = Some(command_line.clone());
        start.environment = s["environment"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e.as_str().map(str::to_string))
            .collect();
        start.process_id = pid;
        start.tid = number("tid")?;
        start.inherited = Some(
            s["inherited"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| Some((e[0].as_u64()?, e[1].as_u64()?, e[2].as_u64()?)))
                .collect(),
        );
        start.directory = text("directory");
        start.process_group = number("process_group")? as u32;
        start.instruction_clock = s["instruction_clock"]
            .as_array()
            .and_then(|c| Some((c.first()?.as_u64()?, c.get(1)?.as_u64()?)));
        // the run's vCPU count, its parent's (Sprint 365; card 4f4), set before the guest is built (`Guest::new` reads
        // it) and refused as a run's own options are, before any VM: the parent passed the same reasons, so a refusal
        // here names a start this binary did not make
        start.vcpus = u32::try_from(number("vcpus")?).map_err(|e| format!("a child's start's vcpus: {e}"))?;
        let diagnostics: Vec<&str> = text("exit_ledger").map(|_| "--exit-ledger").into_iter().collect();
        w2m_vm::run::vcpus_allowed(
            start.vcpus,
            hypervisor::feature("FEAT_LSE2"),
            &diagnostics,
            start.instruction_clock.is_some(),
        )?;
        start.app_root = text("app_root").map(PathBuf::from);
        start.program_path = Some(path.clone());
        start.memory_fd = Some(memory_fd);
        let root = root();
        let mut guest = guest_of(&root, &loaded, &start)?;
        // a child's bridge: the parent's root, read-only setting and drive (kernel.py 460; Sprint 204)
        if let (Some(app), Some(drive)) = (&start.app_root, text("drive")) {
            let read_only = s["read_only"].as_bool().unwrap_or(false);
            guest.served.files = Some(w2m_vm::file_bridge::FileBridge::new(
                app,
                read_only,
                Some(Path::new(&drive)),
            )?);
        }
        // the parent's exit ledger, this process's rows beside it (Sprint 206)
        if let Some(base) = text("exit_ledger") {
            let path = std::path::PathBuf::from(format!("{base}.{pid}"));
            guest.exit_ledger = Some(ledger_at(&root, &path)?);
        }
        Ok((guest, loaded))
    }

    /// `--make-cache <directory>` (Sprint 254; the translation cache's design, card 3): UnityPlayer.dll's cache file
    /// made with the addresses `guest`'s setup fixed, as `<directory>/<key>.w2mcache`, and its figures printed: the
    /// blocks, the refusals, the code region's use and the file's against its region (card 5, I), the fix-ups, the
    /// blocks whose live flags miss a successor's read, and, when the gates' exit ledger's blocks are at hand, the
    /// run's starts the walk reaches inside a block, by what ends the block before them.
    fn make_cache_file(root: &Path, directory: &Path, guest: &Guest, dir: &str) -> Result<(), String> {
        use guest_runtime::layout::{BRANCH_REACH, CACHE_CODE_SIZE, CACHE_CODE_VA, CACHE_FILE_SIZE};
        use w2m_vm::cache_file;
        let (image, data, exits, key) = cached_image(root, directory, guest)?;
        for (name, target) in [("the dispatcher", exits.exit_va), ("the slice stub", exits.slice_va)] {
            if target - CACHE_CODE_VA >= BRANCH_REACH {
                return Err(format!(
                    "{name} at 0x{target:x} is past a branch's reach of the cache's code"
                ));
            }
        }
        let started = Instant::now();
        let (cache, refused) = cache_file::make(&image.pe, &data, image.base, &exits, key);
        let made_in = started.elapsed().as_secs_f64();
        let uncovered = cache_file::uncovered_reads(&image.pe, &data, &cache);
        // the relocation (Sprint 256): each block moved to an address in the code area and held to its assembly there
        let to = guest_runtime::layout::MONITOR_VA + guest_runtime::layout::CODE_CACHE + 0x10_0000;
        let (moved, unmovable, differ) = cache_file::relocation_census(&image.pe, &data, &cache, &exits, to);
        let bytes = cache_file::to_bytes(&cache);
        let out = root.join(dir);
        fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        let path = out.join(format!("{}.w2mcache", cache.key));
        // the file is mapped whole into the guest at `CACHE_FILE_VA` (Sprint 261; card 5, I)
        if bytes.len() as u64 > CACHE_FILE_SIZE {
            return Err(format!(
                "the cache file's {} bytes exceed its region's {CACHE_FILE_SIZE}",
                bytes.len()
            ));
        }
        fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let code_bytes = 4 * cache.words.len() as u64;
        let mut figures = serde_json::json!({
            "key": cache.key,
            "base": format!("0x{:x}", image.base),
            "blocks": cache.blocks.len(),
            "refused": refused,
            "code_bytes": code_bytes,
            "code_region": CACHE_CODE_SIZE,
            "fixups": cache.fixups.len(),
            "file_region": CACHE_FILE_SIZE,
            "file_bytes": bytes.len(),
            "uncovered_reads": uncovered.len(),
            "relocated_equal": moved,
            "relocation_refused": unmovable,
            "relocated_differing": differ.len(),
            "seconds": (made_in * 10.0).round() / 10.0,
        });
        // the run's starts the walk reaches inside a block (Deferred, Sprint 253), by what ends the block before them
        if let Ok(text) = fs::read_to_string(root.join("build/exit_ledger/rust.tsv.blocks")) {
            let size = u64::from(image.pe.size_of_image);
            let starts: BTreeSet<u32> = text
                .lines()
                .filter_map(|l| l.split('\t').next())
                .filter_map(|s| u64::from_str_radix(s, 16).ok())
                .filter(|s| (image.base..image.base + size).contains(s))
                .map(|s| (s - image.base) as u32)
                .collect();
            let made: BTreeSet<u32> = cache.blocks.iter().map(|b| b.start).collect();
            let ends: std::collections::BTreeMap<u32, u32> = cache.blocks.iter().map(|b| (b.end, b.insns)).collect();
            let inside = |rva: u32| cache.blocks.iter().any(|b| b.start < rva && rva < b.end);
            let mut causes = std::collections::BTreeMap::<&str, u32>::new();
            for s in starts.iter().filter(|s| !made.contains(s) && inside(**s)) {
                let cause = match ends.get(s) {
                    Some(&n) if n as usize == translator::lower::MAX_BLOCK_INSNS => {
                        "after a block at the 64-instruction cap"
                    }
                    Some(_) => "after a block that ends before a refused instruction",
                    None => "inside a cached block, at no block's end",
                };
                *causes.entry(cause).or_default() += 1;
            }
            figures["run_starts_inside_blocks"] = serde_json::json!(causes);
        }
        eprintln!("{}", serde_json::to_string_pretty(&figures).map_err(|e| e.to_string())?);
        println!("{}", path.display());
        Ok(())
    }

    /// The image the translation cache holds, UnityPlayer.dll: the loaded image, its file's bytes, the addresses its
    /// words embed under `guest`'s setup, and the key that names its file (Sprint 254; Sprint 257 shares it with the
    /// load).
    fn cached_image<'g>(
        root: &Path,
        directory: &Path,
        guest: &'g Guest,
    ) -> Result<(&'g pe_loader::Image, Vec<u8>, w2m_vm::cache_file::Exits, String), String> {
        use guest_runtime::layout::{PROCESS_VA, STATE_OFF};
        let image = guest
            .served
            .images
            .iter()
            .find(|i| i.name == CACHED_IMAGE)
            .ok_or("the game loads no UnityPlayer.dll")?;
        let data = fs::read(directory.join(&image.name)).map_err(|e| format!("{}: {e}", image.name))?;
        let exits = w2m_vm::cache_file::Exits {
            exit_va: guest.code.dispatch_va,
            slice_va: guest.slice_va,
            state_va: PROCESS_VA + STATE_OFF,
            runtime: translator::lower::RuntimeCalls::from_symbols(|s| guest.symbols.get(s).copied()),
        };
        let tree = w2m_vm::built_from::tree_of(root, &w2m_vm::cache_file::KEY_INPUTS)?;
        let key = w2m_vm::cache_file::key(&data, image.base, &tree, &exits);
        Ok((image, data, exits, key))
    }

    /// The translation cache's file for `guest`, `<dir>/<key>.w2mcache` (Sprint 257): Err when none has the key, so a
    /// file made under another tree or setup is never used; with its bytes, which the guest maps (Sprint 261).
    fn load_cache_file(
        root: &Path,
        directory: &Path,
        guest: &Guest,
        dir: &str,
    ) -> Result<(w2m_vm::cache_file::CacheFile, Vec<u8>), String> {
        let (_, _, _, key) = cached_image(root, directory, guest)?;
        let path = root.join(dir).join(format!("{key}.w2mcache"));
        let bytes = fs::read(&path).map_err(|e| format!("--cache: {}: {e}", path.display()))?;
        let file = w2m_vm::cache_file::from_bytes(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        if file.key != key {
            return Err(format!("{}: its key is {}", path.display(), file.key));
        }
        Ok((file, bytes))
    }

    /// Card M's measures of a timed game run (Sprint 386; `docs/design-host-requests-off-the-runtime-word-2026-11-26.md`
    /// 347-361), written to `file` as JSON and beside it, `<file>.tsv`, as one row a class: the runtime word's takings
    /// split by the class of the last host request each holding made (`run::request_split`), a class's busy share its
    /// holdings' ticks over the takings' span and its p99 wait over the waits that overlap one of its holdings; and the
    /// run's lock's waits and holds by what it served, a kind's busy share its holds over the run's `seconds`. The same
    /// split by call site too, rows "site", each class with the runtime function `w2m_host` returned into, named from the
    /// image's `symbols`. A run whose takings were not all written (`lost`) or ran backward is written, and named on
    /// stderr.
    fn write_word_split(
        root: &Path,
        file: &str,
        out: &w2m_vm::run::Outcome,
        seconds: f64,
        symbols: &std::collections::BTreeMap<String, u64>,
        thunks: &std::collections::BTreeMap<u64, String>,
        on_record: (&str, &str, std::num::NonZeroU64),
    ) -> Result<Vec<String>, String> {
        use guest_runtime::layout::RUNTIME_IMAGE_VA;
        use w2m_vm::record::quantile;
        use w2m_vm::run::{request_class_name, request_split, request_split_by, service_key, word_class, word_site};
        let w = &out.runtime_word;
        let split = request_split(&w.takings);
        let by_site = request_split_by(&w.takings, |t| word_site(t.request));
        // by the service whose bridge or C took the word (the card's amendment), named by its thunk
        let by_service = request_split_by(&w.takings, service_key);
        let service_named = |tag: u64| match w2m_vm::guest::service_of_tag(tag) {
            None => "no service (switch, compile, exception entry)".to_string(),
            Some(thunk) => thunks
                .get(&thunk)
                .cloned()
                .unwrap_or_else(|| format!("thunk {thunk:#x}")),
        };
        let mut functions: Vec<(u64, &str)> = symbols.iter().map(|(n, a)| (*a, n.as_str())).collect();
        functions.sort_unstable();
        let site_name = |word: u64| {
            let at = RUNTIME_IMAGE_VA + (word >> 16);
            let function = match functions.partition_point(|(a, _)| *a <= at) {
                0 => "?",
                i => functions[i - 1].1,
            };
            format!("{} {function}", request_class_name(word_class(word)))
        };
        let ns_per_tick = 1e9 / w2m_vm::host_state::counter_frequency()? as f64;
        let ns = |ticks: u64| (ticks as f64 * ns_per_tick).round() as u64;
        let quantiles = |values: &[u64]| {
            let mut v = values.to_vec();
            v.sort_unstable();
            if v.is_empty() {
                (0, 0)
            } else {
                (quantile(&v, 0.5), quantile(&v, 0.99))
            }
        };
        if w.lost > 0 || split.backward > 0 {
            eprintln!(
                "w2m-vm: --runtime-word: of {} takings counted, {} not written and {} backward",
                w.counted, w.lost, split.backward
            );
        }
        let mut tsv = String::from(
            "# measure\tclass or kind\tholds\thold_ms\tbusy_pct\thold_p50_ns\thold_p99_ns\twaits\twait_p50_ns\t\
             wait_p99_ns\twait_ms (word: the waits' ticks this class's holdings overlap; lock: every wait's)\n",
        );
        let mut classes = Vec::new();
        let mut sites = Vec::new();
        let mut services = Vec::new();
        let span = split.span.max(1);
        type Naming<'n> = &'n dyn Fn(u64) -> String;
        let class_name = |class: u64| request_class_name(class);
        let site_named = |word: u64| if word == 0 { "none".to_string() } else { site_name(word) };
        let tables: [(&str, &w2m_vm::run::RequestSplit, Naming<'_>); 3] = [
            ("word", &split, &class_name),
            ("site", &by_site, &site_named),
            ("service", &by_service, &service_named),
        ];
        for (measure, split, named) in tables {
            for (class, share) in &split.classes {
                let held: u64 = share.holds.iter().sum();
                let (hold_50, hold_99) = quantiles(&share.holds);
                let (wait_50, wait_99) = quantiles(&share.waits);
                let name = named(*class);
                let busy = 100.0 * held as f64 / span as f64;
                tsv += &format!(
                    "{measure}\t{name}\t{}\t{:.3}\t{busy:.4}\t{}\t{}\t{}\t{}\t{}\t{:.3}\n",
                    share.holds.len(),
                    ns(held) as f64 / 1e6,
                    ns(hold_50),
                    ns(hold_99),
                    share.waits.len(),
                    ns(wait_50),
                    ns(wait_99),
                    ns(share.overlapped) as f64 / 1e6,
                );
                let row = serde_json::json!({
                    "class": name, "number": class, "holdings": share.holds.len(), "hold_ns": ns(held),
                    "busy_pct": busy, "hold_ns_p50": ns(hold_50), "hold_ns_p99": ns(hold_99),
                    "waits": share.waits.len(), "wait_ns_p50": ns(wait_50), "wait_ns_p99": ns(wait_99),
                    "overlapped_ns": ns(share.overlapped),
                });
                match measure {
                    "word" => classes.push(row),
                    "site" => sites.push(row),
                    _ => services.push(row),
                }
            }
        }
        // every taking's wait, whichever holding it overlapped
        let waits: Vec<u64> = w
            .takings
            .iter()
            .filter(|t| t.taken > t.wait_start)
            .map(|t| t.taken - t.wait_start)
            .collect();
        let (all_50, all_99) = quantiles(&waits);
        tsv += &format!(
            "word\tany\t{}\t-\t-\t-\t-\t{}\t{}\t{}\t{:.3}\n",
            w.takings.len(),
            waits.len(),
            ns(all_50),
            ns(all_99),
            ns(split.unoverlapped) as f64 / 1e6
        );
        // on the record (Sprint 386, the card's Emits): the takings, and the holds and the waits behind them, in total
        // and by holder as 0.14 admits (E15: a holder on the four hold and wait metrics alone); the rows "total" and
        // "holder" here hold the same numbers, which `batch_record.rs` holds the stored split to
        use events::Metric;
        let (id, application, vcpus) = on_record;
        let mut lines = Vec::new();
        let mut line = |holder: Option<events::Holder>, metric: Metric, value: u64, unit: &str| {
            let slug = holder.map_or("all", |h| h.as_str());
            let mid = format!("{id}-{}-{slug}", metric.as_str());
            if let Some(l) =
                w2m_vm::record::word_measurement_line(vcpus, holder, &mid, metric, value as f64, unit, application)
            {
                lines.push(l);
            }
        };
        let holds: Vec<u64> = w.takings.iter().map(|t| t.released - t.taken.min(t.released)).collect();
        let (hold_all_50, hold_all_99) = quantiles(&holds);
        line(None, Metric::RuntimeWordTakings, w.counted, "count");
        line(None, Metric::RuntimeWordHoldNsP50, ns(hold_all_50), "ns");
        line(None, Metric::RuntimeWordHoldNsP99, ns(hold_all_99), "ns");
        line(None, Metric::RuntimeWordWaitNsP50, ns(all_50), "ns");
        line(None, Metric::RuntimeWordWaitNsP99, ns(all_99), "ns");
        tsv += &format!(
            "total\tall\t{}\t-\t-\t{}\t{}\t{}\t{}\t{}\t-\n",
            w.counted,
            ns(hold_all_50),
            ns(hold_all_99),
            waits.len(),
            ns(all_50),
            ns(all_99)
        );
        let by_holder = request_split_by(&w.takings, w2m_vm::run::holder_key);
        for (key, share) in &by_holder.classes {
            let Some(holder) = w2m_vm::run::holder_of_key(*key) else {
                continue; // the switch stub's takings, no holder the vocabulary names
            };
            let (hold_50, hold_99) = quantiles(&share.holds);
            let (wait_50, wait_99) = quantiles(&share.waits);
            line(Some(holder), Metric::RuntimeWordHoldNsP50, ns(hold_50), "ns");
            line(Some(holder), Metric::RuntimeWordHoldNsP99, ns(hold_99), "ns");
            if !share.waits.is_empty() {
                line(Some(holder), Metric::RuntimeWordWaitNsP50, ns(wait_50), "ns");
                line(Some(holder), Metric::RuntimeWordWaitNsP99, ns(wait_99), "ns");
            }
            let held: u64 = share.holds.iter().sum();
            tsv += &format!(
                "holder\t{}\t{}\t{:.3}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{:.3}\n",
                holder.as_str(),
                share.holds.len(),
                ns(held) as f64 / 1e6,
                100.0 * held as f64 / span as f64,
                ns(hold_50),
                ns(hold_99),
                share.waits.len(),
                ns(wait_50),
                ns(wait_99),
                ns(share.overlapped) as f64 / 1e6,
            );
        }
        let mut lock = serde_json::Map::new();
        for (kind, times) in &out.guest_lock {
            let (wait_50, wait_99) = quantiles(&times.wait_ns);
            let (hold_50, hold_99) = quantiles(&times.hold_ns);
            let (wait_total, hold_total): (u64, u64) = (times.wait_ns.iter().sum(), times.hold_ns.iter().sum());
            let busy = 100.0 * hold_total as f64 / 1e9 / seconds;
            tsv += &format!(
                "lock\t{kind}\t{}\t{:.3}\t{busy:.4}\t{hold_50}\t{hold_99}\t{}\t{wait_50}\t{wait_99}\t{:.3}\n",
                times.hold_ns.len(),
                hold_total as f64 / 1e6,
                times.wait_ns.len(),
                wait_total as f64 / 1e6,
            );
            lock.insert(
                kind.clone(),
                serde_json::json!({
                    "serves": times.hold_ns.len(), "hold_ns": hold_total, "busy_pct": busy, "hold_ns_p50": hold_50,
                    "hold_ns_p99": hold_99, "wait_ns": wait_total, "wait_ns_p50": wait_50, "wait_ns_p99": wait_99,
                }),
            );
        }
        let under: serde_json::Map<String, serde_json::Value> = out
            .requests_under_word
            .iter()
            .map(|(op, n)| (request_class_name(*op), (*n).into()))
            .collect();
        let json = serde_json::json!({
            "seconds": seconds,
            "counted": w.counted,
            "written": w.takings.len(),
            "lost": w.lost,
            "counted_in_c": w.counted_in_c,
            "backward": split.backward,
            "span_ns": ns(split.span),
            "unoverlapped_ns": ns(split.unoverlapped),
            "request_holdings": split.request_holdings(),
            "hvc_8": out.exits.get(&8).copied().unwrap_or(0),
            "requests_under_word": under,
            "classes": classes,
            "sites": sites,
            "services": services,
            "guest_lock": lock,
        });
        fs::write(root.join(file), json.to_string()).map_err(|e| format!("{file}: {e}"))?;
        let beside = format!("{file}.tsv");
        let tsv = format!("# execution {id}\n{tsv}");
        fs::write(root.join(&beside), tsv).map_err(|e| format!("{beside}: {e}"))?;
        Ok(lines)
    }

    /// How a game run is watched beside its record: the exit ledger (Sprint 206), the batch run's end (Sprint 219),
    /// the in-VM compiler timed (Sprint 247), the whole-block judge (Sprint 252).
    struct GameOptions<'a> {
        /// the run's vCPUs and its start's clock, `game_clock`'s (Sprint 367)
        vcpus: u32,
        clock: Option<(u64, u64)>,
        ledger: Option<&'a str>,
        end: Option<(usize, String)>,
        time_compile: bool,
        instructions_at_compile: bool,
        judge: Option<&'a str>,
        make_cache: Option<&'a str>,
        cache: Option<&'a str>,
        /// the runtime word's timing's file (Sprint 386)
        word: Option<&'a str>,
    }

    fn game(
        directory: &Path,
        program: &str,
        output: &str,
        stop_file: &str,
        options: GameOptions<'_>,
    ) -> Result<(), String> {
        let GameOptions {
            vcpus,
            clock,
            ledger,
            end,
            time_compile,
            instructions_at_compile,
            judge,
            make_cache,
            cache,
            word,
        } = options;
        let root = root();
        let started = Instant::now();
        let data = fs::read(directory.join(program)).map_err(|e| format!("{program}: {e}"))?;
        let supply = |name: &str| fs::read(directory.join(name)).ok();
        let loaded = pe_loader::load(&data, Some(&supply), program).map_err(|e| format!("{program}: {e:?}"))?;
        let mut start = Start::console(program);
        start.gui = true;
        start.foreground_held = true;
        start.environment = USER_ENVIRONMENT.iter().map(|s| s.to_string()).collect();
        start.command_line = Some(format!("\"C:\\w2m\\app\\{program}\" {BATCH_ARGUMENTS}"));
        // the instruction clock on one vCPU, the wall clock above, named on stderr as a family's fallback is (Sprint 367)
        start.instruction_clock = clock;
        start.vcpus = vcpus;
        if clock.is_none() {
            eprintln!("w2m-vm: the batch run's instruction clock runs on one vCPU; on {vcpus} vCPUs, the wall clock");
        }
        // the call trace as `run_frontier.py` 271-272 asks it (Sprint 191): UnityPlayer.dll's and mono's calls, from
        // UnityMain
        start.call_trace = vec!["UnityPlayer.dll".into(), "mono-2.0-bdwgc.dll".into()];
        start.call_trace_from = Some("UnityPlayer.dll!UnityMain".into());
        // the depot is C:\w2m\app, the Python's file bridge root (`host_file`, `in_app_directory`; Sprint 196)
        start.app_root = Some(directory.to_path_buf());
        start.program_path = Some(directory.join(program));
        start.time_compile = time_compile;
        start.instructions_at_compile = instructions_at_compile;
        start.time_runtime_word = word.is_some();
        // the translation cache (Sprint 257): a miss in its image's range goes to the host, which installs from it
        if cache.is_some() {
            let image = loaded
                .images
                .iter()
                .find(|i| i.name == CACHED_IMAGE)
                .ok_or("--cache: the game loads no UnityPlayer.dll")?;
            start.host_range = Some((image.base, image.base + u64::from(image.pe.size_of_image)));
            // installed inside the VM (Sprint 263, card 5), the host's install for what the installer declines
            start.install_in_vm = true;
        }
        // the Producer's input, one JSON line, read so the pipe closes, as a guest run reads it
        let mut input = String::new();
        io::stdin().lock().read_line(&mut input).map_err(|e| e.to_string())?;
        let mut guest = guest_of(&root, &loaded, &start)?;
        if let Some(dir) = make_cache {
            return make_cache_file(&root, directory, &guest, dir);
        }
        // the depot mounted read-only, as `run_frontier.py` 268 makes it (Sprint 204)
        guest.served.files = Some(w2m_vm::file_bridge::FileBridge::new(directory, true, None)?);
        // the game's takings outnumber the timing area's entries: drained at exits (Sprint 386)
        guest.drain_runtime_word = word.is_some();
        if let Some(path) = ledger {
            guest.exit_ledger = Some(ledger_at(&root, &root.join(path))?);
        }
        if let Some(path) = judge {
            guest.block_judge = Some(w2m_vm::block_judge::BlockJudge::create(&root.join(path))?);
        }
        // the game's log, C:\w2m\unity.log on the bridge's drive (`run_frontier.py` 288, `files.drive / "w2m" /
        // "unity.log"`); the run ends where its reference did (Sprint 219)
        let log = guest
            .served
            .files
            .as_ref()
            .map(|f| f.drive.join("w2m").join("unity.log"));
        if let (Some((lines, file)), Some(log)) = (&end, &log) {
            let calls = w2m_vm::batch_stop::read_calls(&text(&root.join(file))?)?;
            guest.batch_stop = Some(w2m_vm::batch_stop::BatchStop::new(log.clone(), *lines, calls));
        }
        let mut host = HostCompiler::default();
        if let Some(dir) = cache {
            let (file, bytes) = load_cache_file(&root, directory, &guest, dir)?;
            guest.place_cache_file(&bytes)?;
            host.use_cache(&mut guest, file)?;
        }
        let out = run_on_its_vcpus(&mut guest, &loaded, Some(GAME_SECONDS), MAX_STEPS, &mut host)?;
        // the log beside the stop file, which `batch_run.rs` holds to the reference's, line for line (Sprint 219)
        if let Some(log) = &log {
            let beside = w2m_vm::run_outputs::companion(stop_file, ".unity.log");
            fs::write(root.join(&beside), fs::read(log).unwrap_or_default()).map_err(|e| format!("{beside}: {e}"))?;
        }
        fs::write(root.join(output), &guest.served.stdout).map_err(|e| format!("{output}: {e}"))?;
        let mut tsv = format!(
            "stop\t{}\nseconds\t{:.1}\n",
            stop_name(&out.stop),
            started.elapsed().as_secs_f64()
        );
        // the run's vCPUs above one (Sprint 367), which `batch_record.rs` holds the record's to; on one, no row, the
        // file as before
        if vcpus > 1 {
            tsv += &format!("vcpus\t{vcpus}\n");
        }
        if let Stop::HostRequest { op, .. } = out.stop {
            // the request's arguments on the transport page (vm_backend 3808-3812), the stopping vCPU's own (Sprint 387;
            // the vCPU served last for a stop no vCPU made, as `Guest::called_service` reads); HOST_MODULE's name is
            // UTF-16 at a0, a1 characters (3892-3893)
            let transport = out.stopped_on.unwrap_or(guest.served.vcpu).transport;
            let mem = guest.memory.as_slice();
            let word = |k: u64| {
                let at = (transport + 8 * k) as usize;
                u64::from_le_bytes(mem[at..at + 8].try_into().unwrap())
            };
            let (a0, a1, a2) = (word(1), word(2), word(3));
            tsv += &format!("arguments\t0x{a0:x} 0x{a1:x} 0x{a2:x}\n");
            if op == 15
                && let Some(at) = guest.offset(a0)
            {
                let units: Vec<u16> = mem[at as usize..at as usize + 2 * a1 as usize]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .collect();
                tsv += &format!(
                    "module asked for\t{} (loading {a2})\n",
                    String::from_utf16_lossy(&units)
                );
            }
        }
        tsv += &format!(
            "images\t{}\n",
            loaded
                .images
                .iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        );
        for (number, n) in &out.exits {
            tsv += &format!("hvc {number}\t{n}\n");
        }
        // judge 3 (Sprint 386, card M of docs/design-host-requests-off-the-runtime-word-2026-11-26.md): the host requests
        // made with the runtime word held by the requesting vCPU, by op, which `batch_run.rs` holds to the `hvc 8` exits
        // while every request is made under the word
        for (op, n) in &out.requests_under_word {
            tsv += &format!(
                "requests under the word, {}\t{n}\n",
                w2m_vm::run::request_class_name(*op)
            );
        }
        // the model steps of a locked form, each with every other vCPU stopped (Sprint 331; precondition 8)
        tsv += &format!("model steps of a locked form\t{}\n", out.locked_steps);
        for (name, n) in &out.counts {
            tsv += &format!("{name}\t{n}\n");
        }
        tsv += &format!("blocks the host compiled\t{}\n", out.translations.len());
        if let Some(c) = &host.cache {
            tsv += &format!("blocks the host installed\t{}\n", c.installs);
            if let Some(address) = c.stopped_at {
                tsv += &format!("the cache stopped by a write at\t0x{address:x}\n");
            }
        }
        // the call stream at the stop, in `scripts/call_compare.py` `write_tsv`'s form, beside the stop file (Sprint 191)
        let w2m_vm::guest::Traced {
            calls,
            in_flight,
            dropped,
            strings,
        } = guest.traced()?;
        let calls_file = w2m_vm::run_outputs::companion(stop_file, ".calls.tsv");
        fs::write(root.join(&calls_file), &calls).map_err(|e| format!("{calls_file}: {e}"))?;
        // the calls' string arguments beside them, as run_frontier.py writes `<run>.strings.tsv` (Sprint 214): the
        // comparison against Windows names the game's threads by them
        let strings_file = w2m_vm::run_outputs::companion(stop_file, ".calls.strings.tsv");
        fs::write(root.join(&strings_file), strings).map_err(|e| format!("{strings_file}: {e}"))?;
        // the calls not yet returned at the stop (Sprint 194), without their return and error
        let in_flight_file = w2m_vm::run_outputs::companion(stop_file, ".in-flight.tsv");
        fs::write(root.join(&in_flight_file), &in_flight).map_err(|e| format!("{in_flight_file}: {e}"))?;
        tsv += &format!(
            "calls traced\t{}\ncalls in flight\t{}\ncalls dropped\t{dropped}\n",
            calls.lines().count(),
            in_flight.lines().count()
        );
        fs::write(root.join(stop_file), &tsv).map_err(|e| format!("{stop_file}: {e}"))?;
        // the run's execution record on standard output (Sprint 210), as `run_frontier.py` writes the batch run's
        let subject = sha256(&data);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let id = format!("frontier-{}-{nanos}", &subject[..12]);
        // the stopping thread's calls in flight at the stop, "DLL!Function" (`write_tsv`'s columns 2, 4 and 5): another
        // thread's call of the same function does not vouch for the word on this thread's stack (reviewer-3's Medium 1
        // of its review of Sprint 211); the thread and the call the stopping vCPU's, not the vCPU served last, which on
        // several vCPUs may run another thread (Sprint 368)
        let (stopping_tid, stopping_call) = guest.stopping_thread(&out);
        let stopped = stopping_tid.to_string();
        let flying: Vec<String> = in_flight
            .lines()
            .filter_map(|l| {
                let cells: Vec<&str> = l.split('\t').collect();
                (*cells.get(1)? == stopped).then(|| format!("{}!{}", cells[3], cells[4]))
            })
            .collect();
        // a service the runtime reported unimplemented names itself (HOST_UNIMPLEMENTED, Sprint 219), whatever image
        // called it; any other unserved request is named from the call the trace has in flight
        let end = match guest.served.unimplemented.clone() {
            Some((service, return_address)) => w2m_vm::record::RunEnd::Unimplemented {
                service,
                return_address,
            },
            None => w2m_vm::record::RunEnd::of(&out.stop.kind(), stopping_call, &flying),
        };
        let stem = Path::new(program)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let stop = stop_name(&out.stop);
        // card M's measures (Sprint 386): the split beside the run, its totals and holders on the record
        let word_lines = match word {
            Some(file) => {
                let seconds = started.elapsed().as_secs_f64();
                let application = w2m_vm::record::application_profile(&stem, &subject);
                let on = std::num::NonZeroU64::new(u64::from(vcpus)).ok_or("--vcpus 0")?;
                write_word_split(
                    &root,
                    file,
                    &out,
                    seconds,
                    &guest.symbols,
                    &guest.served.thunks,
                    (&id, &application, on),
                )?
            }
            None => Vec::new(),
        };
        // the in-VM compiler's time (Sprint 247) and how it bunches (Sprint 248), when the monitor code timed its calls:
        // ticks over the counter's frequency; a timed run that compiled blocks and summed no tick is named, not
        // recorded as no time
        let compile_ms = if time_compile {
            let compiled = out.counts.get("compiled").copied().unwrap_or(0);
            if out.compile_ticks.total == 0 && compiled > 0 {
                return Err(format!(
                    "--time-compile: {compiled} blocks compiled in the VM and no tick summed"
                ));
            }
            let frequency = w2m_vm::host_state::counter_frequency()?;
            let ms = |ticks: u64| ticks as f64 * 1000.0 / frequency as f64;
            Some(w2m_vm::record::CompileMs {
                total: ms(out.compile_ticks.total),
                longest: ms(out.compile_ticks.longest),
                most_in_a_frame: ms(out.compile_ticks.most_in_a_frame),
            })
        } else {
            None
        };
        // the bursts on the guest's own clock (Sprint 266): a counted run whose calls logged blocks and wrote no count
        // is named, not recorded as no burst
        let most_in_a_frame_of_instructions = if instructions_at_compile {
            let at = &out.instructions_at;
            for (what, counts) in [("compiled", &at.compiles), ("installed", &at.installs)] {
                if counts.len() > 1 && counts.iter().all(|&c| c == 0) {
                    return Err(format!(
                        "--instructions-at-compile: {} blocks {what} in the VM and no count written",
                        counts.len()
                    ));
                }
            }
            let most = |counts: &[u64]| w2m_vm::record::most_in_window(counts, w2m_vm::record::FRAME_INSTRUCTIONS);
            Some((most(&at.compiles), most(&at.installs)))
        } else {
            None
        };
        // the compiles by where their code lies (Sprint 249); a count that misses a compile is named, not recorded
        let images: Vec<(&str, u64, u64)> = guest
            .served
            .images
            .iter()
            .map(|i| (i.name.as_str(), i.base, u64::from(i.pe.size_of_image)))
            .collect();
        let compiles_by_image = w2m_vm::record::compiles_by_image(&images, out.vm_compile_starts.iter().copied())?;
        // the whole-block judge's totals, last in its file (Sprint 252)
        if let Some(j) = guest.block_judge.as_mut() {
            j.finish()?;
            eprintln!(
                "w2m-vm: the block judge: {} judged, {} equal, {} differing",
                j.judged, j.equal, j.differing
            );
        }
        let by_image: u64 = compiles_by_image.iter().map(|(_, n)| n).sum();
        let compiled = out.counts.get("compiled").copied().unwrap_or(0);
        if by_image != compiled {
            return Err(format!(
                "the compiles by image add up to {by_image}, where the in-VM compiler counted {compiled}"
            ));
        }
        let record = w2m_vm::record::execution_lines(&w2m_vm::record::Execution {
            id: &id,
            subject_sha256: &subject,
            program_stem: &stem,
            timeout_seconds: GAME_SECONDS,
            kill_grace_seconds: KILL_GRACE_SECONDS,
            executed: out.executed,
            run_seconds: out.run_ns.iter().sum::<u64>() as f64 / 1e9,
            host_seconds: out.serve_ns.iter().sum::<u64>() as f64 / 1e9,
            host_by_kind: out
                .serve_by_kind
                .iter()
                .map(|(k, ns)| (k.clone(), ns.iter().sum::<u64>() as f64 / 1e9))
                .collect(),
            compile_counts: w2m_vm::guest::VMC_COUNT_NAMES
                .iter()
                .map(|n| (*n, out.counts.get(n).copied().unwrap_or(0)))
                .collect(),
            compiles_by_image,
            installs: host.cache.as_ref().map(|c| c.installs),
            compile_ms,
            most_in_a_frame_of_instructions,
            exits: out.exits.iter().map(|(k, n)| (*k, *n)).collect(),
            end,
            calls: (&sha256(calls.as_bytes()), calls.lines().count() as u64),
            stop: &stop,
            elapsed: started.elapsed(),
            load_at_end: w2m_vm::host_state::load_average(),
            // the count on the record above one vCPU, absent on one as before (Sprint 367)
            vcpus: std::num::NonZeroU64::new(u64::from(vcpus)).filter(|n| n.get() > 1),
        });
        // the runtime word's lines before the execution's completion, which closes the record's measurements (Sprint 386)
        let mut record = record;
        let completed = record.pop();
        record.extend(word_lines);
        record.extend(completed);
        let mut stdout = io::stdout().lock();
        for line in record {
            writeln!(stdout, "{line}").map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::{CLOCK_RATE, REFERENCE_START, game_clock};

        /// The batch run's start by its vCPUs (Sprint 367): the instruction clock on one, a diagnostic allowed there; on
        /// two the wall clock, allowed with FEAT_LSE2 and no diagnostic, where the instruction clock was refused by name
        /// from Sprint 315; a diagnostic or a host without FEAT_LSE2 still refused by name.
        #[test]
        fn the_batch_run_on_two_vcpus_takes_the_wall_clock() {
            assert_eq!(
                game_clock(1, None, &["--exit-ledger"]),
                Ok(Some((CLOCK_RATE, REFERENCE_START))),
                "one vCPU: the instruction clock"
            );
            assert_eq!(game_clock(2, Some(1), &[]), Ok(None), "two vCPUs: the wall clock");
            assert_eq!(
                game_clock(2, Some(1), &["--exit-ledger"]),
                Err("2 vCPUs refused: --exit-ledger reads every exit in order".to_string())
            );
            assert_eq!(
                game_clock(2, None, &[]),
                Err("2 vCPUs refused: FEAT_LSE2 not reported (None)".to_string())
            );
        }
    }
}
