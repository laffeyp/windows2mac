// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright (C) 2026 Peter Laffey
//! One vCPU running one thread of a `Guest` (Sprint 142): `VM.steps` (`src/w2m/vm_backend.py` 4916-5127) for that
//! case, driven through `hypervisor` with no monitor process between. It serves the dispatch misses a bridge answers and
//! stops at the first miss that needs the host's compiler, which the translator's sprints bring. Each function cites
//! the lines it carries.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use guest_runtime::layout::{
    CODE_CACHE, CODE_CACHE_SIZE, DISPATCH_TABLE, MONITOR_DATA, MONITOR_SIZE, MONITOR_VA, PROCESS_VA, RUN_ENTRY,
    RUN_TABLE, RUNTIME_IMAGE, RUNTIME_IMAGE_SIZE, SLICE_UNTIL, TEB_OFF, VM_COMPILER, VMC_LOG, VMC_LOG_ENTRY,
};
use hypervisor::{Exit, HvError, Reg, Vcpu, Vm};
use pe_loader::Loaded;

use crate::CPSR_EL1H;
use crate::compile::HostCompiler;
use crate::concurrent_memory::ConcurrentGuestMemory;
use crate::guest::{
    Guest, HVC_SCHEDULE, RT_IN_VM, STATE_SCHEDULE, VMC_COUNT_NAMES, VMC_COUNTS, VMC_ENABLED, VcpuPages,
};
use crate::host_request::{HOST_THREAD, THREAD_END, THREAD_EXIT_CODE, THREAD_EXIT_STUB};
use crate::monitor::set_system_registers;
use crate::monitor_code::{
    EMPTY_TARGET, HVC_CODE_WRITE, HVC_FAULT_GIVE_BACK, HVC_TLB_FLUSHED, LOCK_ENTRIES, LOCK_ENTRY, LOCK_EXITS,
    LOCK_TAKINGS, LOCK_TAKINGS_COUNT, LOCK_TIMING, REG_BUDGET, VMC_LOG_EXECUTED, dispatch_slot,
};
use crate::threads::{STILL_ACTIVE, Switch, Thread, add_thread, slice_until};

pub use guest_runtime::layout::FCW_OFF;
pub use guest_runtime::layout::LOCK_OWNER;
/// MONITOR_DATA + these (vm_backend 96, 107, 113, 119).
pub use guest_runtime::layout::MXCSR_OFF;
pub use guest_runtime::layout::RUN_END;
/// x24 holds the flags not yet defined (vm_backend 359); at entry every one.
pub const REG_UNDEFINED_FLAGS: u8 = translator::lower::REG_UNDEFINED_FLAGS as u8;

/// The blocks' instructions in the code cache (vm_backend `tail_hosts`, `tail_left`, 2466-2467): each instruction's
/// first host address, in the order the cache grows, and the instructions after it in its block.
#[derive(Debug, Default, Clone)]
pub struct Tails {
    hosts: Vec<u64>,
    left: Vec<u64>,
}

impl Tails {
    /// `_note_tails` (4644-4647): a new block's instruction marks.
    pub fn note(&mut self, marks: &[u64]) {
        self.hosts.extend(marks);
        self.left.extend((0..marks.len() as u64).rev());
    }

    /// `flush_translations` (2789-2790).
    pub fn clear(&mut self) {
        self.hosts.clear();
        self.left.clear();
    }

    /// `_unrun_after` (4652-4659): the instructions after the one whose code holds host address `pc` in its block.
    pub fn unrun_after(&self, pc: u64) -> u64 {
        if !in_code_cache(pc) {
            return 0;
        }
        let i = self.hosts.partition_point(|h| *h <= pc);
        if i > 0 { self.left[i - 1] } else { 0 }
    }
}

/// `_in_code_cache` (4649-4650).
pub fn in_code_cache(pc: u64) -> bool {
    (MONITOR_VA + CODE_CACHE..MONITOR_VA + CODE_CACHE + CODE_CACHE_SIZE).contains(&pc)
}

/// What an exit gives back to the budget (vm_backend 5202-5206).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiveBack {
    None,
    /// `hvc #14` (`HVC_FAULT_GIVE_BACK`): x2 the faulting host address; the faulting instruction and those after it
    Fault,
    /// `hvc #10` or `#11`, a model step at host address `pc`: the block's instructions after the step
    Model {
        pc: u64,
    },
}

/// An exit outside the runtime (5198-5208): the budget left in x23, with the exit's give-back, then the count (limit -
/// left) written to the vCPU's monitor data page at `md` (Sprint 313).
pub fn exit_count(
    vcpu: &Vcpu<'_>,
    mem: ConcurrentGuestMemory<'_>,
    md: u64,
    tails: &Tails,
    give_back: GiveBack,
) -> Result<(), HvError> {
    let limit = mem.read_u64(md + 8);
    let mut left = vcpu.reg(Reg::X(REG_BUDGET as u8))?;
    match give_back {
        GiveBack::None => {}
        GiveBack::Model { pc } => {
            left = left.wrapping_add(tails.unrun_after(pc - 4)); // the block's instructions after the step
            vcpu.set_reg(Reg::X(REG_BUDGET as u8), left)?;
        }
        GiveBack::Fault => {
            let x2 = vcpu.reg(Reg::X(2))?;
            if in_code_cache(x2) {
                left = left.wrapping_add(tails.unrun_after(x2) + 1); // the faulting instruction and those after it
            }
            vcpu.set_reg(Reg::X(REG_BUDGET as u8), left)?;
        }
    }
    mem.write_u64(md, limit.wrapping_sub(left));
    Ok(())
}
/// VM_COMPILER + this: the log's entry count (vm_backend 197).
pub use crate::monitor_code::VMC_LOG_COUNT;

/// `fpcr_for` (vm_backend 1138-1143): FPCR for an MXCSR: AH always; FIZ = DAZ; FZ = FTZ; RMode from RC.
pub fn fpcr_for(mxcsr: u32) -> u64 {
    let rmode = [0, 2, 1, 3][(mxcsr >> 13 & 3) as usize];
    1 << 1 | u64::from(mxcsr >> 6 & 1) | u64::from(mxcsr >> 15 & 1) << 24 | rmode << 22
}

/// Why the run stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// a dispatch miss at `target` that is neither a bridge nor a block: the host's compiler's work
    Declined { target: u64 },
    /// a miss at a target whose bridge was inserted and missed again
    Repeated { target: u64 },
    /// an `hvc` this run does not serve, at `pc`
    Hvc { number: u16, pc: u64 },
    /// a host request (`hvc #8`) this run does not serve: the transport page's op (Sprint 155), and why: the host's
    /// refusal, naming the request (Sprint 156)
    HostRequest { op: u64, pc: u64, why: String },
    /// a host request the host serves that failed in the serving: guest memory or the framework refused (Sprint 210;
    /// reviewer-3's High 2 of its review of Sprint 210: such a failure had been recorded as a service not implemented)
    HostFailure { op: u64, pc: u64, why: String },
    /// the guest ended its process (HOST_EXIT) with `code`
    ExitProcess { code: u32 },
    /// a block the host could not compile (Sprint 155): an instruction the Rust rules do not lift, a CompileError
    Untranslated { target: u64, why: String },
    /// an `hvc #12` hand-over the host could not serve (Sprint 157), and why
    Handover { pc: u64, why: String },
    /// a model exit (hvc 10 or 11) the model could not step: an operation it does not run, or a flag read while
    /// undefined (Sprint 181), at guest `rip`
    Model { rip: u64, why: String },
    /// the run's time limit, `hv_vcpus_exit` from w2m-vm's GUEST_SECONDS or GAME_SECONDS (Sprint 197)
    TimeLimit,
    /// the VM's step budget spent, `count` of `max` steps, at host `pc` (Sprint 218; reviewer-3's Low 1 of its review of
    /// Sprint 218: it had been an `Exit` read back from its text)
    StepLimit { count: u64, max: u64, pc: u64 },
    /// the batch run's end by its reference's rule (`batch_stop`, Sprint 219), and which part of it held
    ReferenceEnd(String),
    /// a call to an import no service answers (`hvc #9`), named "DLL!Function" by its thunk, at the hvc's `pc`
    /// (Sprint 221)
    Import { name: String, pc: u64 },
    /// any other exit
    Exit(String),
}

impl Stop {
    /// The kind a record's end is read from (`record::RunEnd::of`): a request not served, a failure in serving one
    /// (Other), ExitProcess, the time limit, the step budget.
    pub fn kind(&self) -> crate::record::StopKind {
        use crate::record::StopKind;
        match self {
            Stop::ExitProcess { code } => StopKind::ExitProcess(*code),
            Stop::TimeLimit => StopKind::TimeLimit,
            Stop::StepLimit { .. } => StopKind::StepLimit,
            Stop::ReferenceEnd(_) => StopKind::ReferenceEnd,
            Stop::Import { .. } => StopKind::Unserved,
            Stop::HostRequest { .. } => StopKind::Unserved,
            _ => StopKind::Other,
        }
    }
}

/// `x86_address_at` (vm_backend 4861-4863): the guest address of the host code at `pc`, from the reconstruction table
/// (the entry with the largest host address at or below `pc`, as `bisect_right` over the sorted marks finds it); 0
/// when none is (Sprint 181). The count is the guest's to write, so a count past the table's `RECON_ENTRIES` or the
/// memory is an error, not a slice past the end (Sprint 188; reviewer-2's Low 4 of its review of 182-184).
pub fn x86_address_at(mem: ConcurrentGuestMemory<'_>, pc: u64) -> Result<u64, String> {
    use guest_runtime::layout::{RECON_COUNT, RECON_ENTRIES, RECON_TABLE, RUN_TABLE};
    // the count Acquire, then the entries below it (Sprint 282; the design's table): another vCPU appends an entry and
    // then the count, and on the host's Arm ordering a plain count read could let an entry read pass it
    let count = mem
        .atomic_u64(RUN_TABLE + RECON_COUNT)
        .load(std::sync::atomic::Ordering::Acquire);
    recon_lookup(mem, RECON_TABLE, count, RECON_ENTRIES, pc)
}

/// `bisect_right(pc_map, (pc, M64)) - 1` over the first `n` (host, x86) entries at `table`, kept sorted as the code
/// cache grows (vm_backend 4626-4628): the x86 address of the last entry whose host address is at or below `pc`, 0
/// below the first (Sprint 184).
/// Read through the view (Sprint 276): on several vCPUs the host looks an address up while others run.
fn recon_lookup(mem: ConcurrentGuestMemory<'_>, table: u64, n: u64, capacity: u64, pc: u64) -> Result<u64, String> {
    let end = table
        .checked_add(n.saturating_mul(16))
        .filter(|e| *e <= mem.len() as u64);
    let (Some(_), true) = (end, n <= capacity) else {
        return Err(format!(
            "the reconstruction table's count {n} is past its {capacity} entries or the memory"
        ));
    };
    let entry = |i: u64| (mem.read_u64(table + 16 * i), mem.read_u64(table + 16 * i + 8));
    // the first entry whose host address is past `pc`, by bisection
    let (mut low, mut high) = (0, n);
    while low < high {
        let mid = low + (high - low) / 2;
        if entry(mid) <= (pc, u64::MAX) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    Ok(match low {
        0 => 0,
        i => entry(i - 1).1,
    })
}

/// The instruction bytes at guest `rip` for the model's lifter: up to 15 bytes of mapped memory, then 16 zeros, as
/// `lift(code + bytes(16), ...)` pads them (Sprint 181).
fn code_at(guest: &Guest, rip: u64) -> Vec<u8> {
    let mem = guest.memory_view();
    let mut code: Vec<u8> = (0..15u64)
        .map_while(|i| {
            guest.offset(rip + i).map(|o| {
                let mut b = [0u8];
                mem.read(o, &mut b);
                b[0]
            })
        })
        .collect();
    code.extend([0u8; 16]);
    code
}

/// One taking of the runtime word as the guest timed it (Sprint 164; `monitor_code::LOCK_TIMING`): virtual-counter
/// ticks at the wait's start, the taking and the release, its site, and the host's exit count at each of the three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taking {
    pub site: u64,
    pub wait_start: u64,
    pub taken: u64,
    pub released: u64,
    pub exits_at_wait_start: u64,
    pub exits_at_taken: u64,
    pub exits_at_released: u64,
    /// the entry's eighth word (Sprint 386): the last host request made inside the taking, its class and call site
    /// (`request_word`); 0 when it made none
    pub request: u64,
}

/// The runtime word's takings the guest timed: how many it counted, and those it wrote (no more than
/// `LOCK_TAKINGS`, or with `Guest::drain_runtime_word` every one the drains kept).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeWordTimes {
    pub counted: u64,
    pub takings: Vec<Taking>,
    /// of `counted`, the takings the runtime's C made (`Site::Runtime`, Sprint 358's amendment)
    pub counted_in_c: u64,
    /// of `counted`, the takings past the area's end between two drains, counted and never written (Sprint 386)
    pub lost: u64,
}

/// The takings drained from the timing area during the run (Sprint 386), in their order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drained {
    pub takings: Vec<Taking>,
    pub counted: u64,
    pub lost: u64,
}

/// The area's takings a drain waits for (Sprint 386): a quarter of `LOCK_TAKINGS`, so the area holds three quarters more
/// takings before the next exit of any vCPU drains it.
pub const DRAIN_AT: u64 = LOCK_TAKINGS / 4;

/// The entries the area holds at `counted`.
fn read_entries(mem: ConcurrentGuestMemory<'_>, counted: u64) -> Vec<Taking> {
    (0..counted.min(LOCK_TAKINGS))
        .map(|i| {
            let e = LOCK_TIMING + LOCK_ENTRIES + LOCK_ENTRY * i;
            let w = |k: u64| mem.read_u64(e + 8 * k);
            Taking {
                wait_start: w(0),
                taken: w(1),
                released: w(2),
                site: w(3),
                exits_at_wait_start: w(4),
                exits_at_taken: w(5),
                exits_at_released: w(6),
                request: w(7),
            }
        })
        .collect()
}

/// The area's takings moved into `drained` and its count set to 0, once it holds `DRAIN_AT` (Sprint 386). Called under
/// the runtime word, held by the host or by the exiting vCPU's guest, which is stopped in its exit: every entry, its
/// count and the count's index are written by the word's holder before it lets the word go (`record_taking`,
/// `runtime.c` `word_released`), so no taking is half written here. The in-hand taking's header words (+8, +24) are its
/// holder's and are left; the C's own count (`LOCK_C_TAKINGS`) is a total, not an index, and is left.
fn drain_takings(mem: ConcurrentGuestMemory<'_>, drained: &mut Drained) {
    let counted = mem.read_u64(LOCK_TIMING + LOCK_TAKINGS_COUNT);
    if counted >= DRAIN_AT {
        drain_takings_from(mem, drained, counted);
    }
}

/// The area's `counted` takings moved into `drained`, under the runtime word as `drain_takings` says.
fn drain_takings_from(mem: ConcurrentGuestMemory<'_>, drained: &mut Drained, counted: u64) {
    drained.takings.extend(read_entries(mem, counted));
    drained.counted += counted;
    drained.lost += counted.saturating_sub(LOCK_TAKINGS);
    mem.write_u64(LOCK_TIMING + LOCK_TAKINGS_COUNT, 0);
}

/// How often the drain thread drains the timing area (Sprint 386). Measured on the game's batch run on two vCPUs with the
/// drain at exits alone: 66,510,140 takings in 174.9 s, 33,446,943 of them past the area's end between two exits, the
/// takings coming in stretches with no exit on either vCPU. At the run's 380,000 takings a second, 5 ms is 1,900 a
/// drain, an eighth of the area's 16,384, and a stretch would need 3.3 million a second to fill it.
pub const DRAIN_PERIOD: Duration = Duration::from_millis(5);

/// The run's drain thread (Sprint 386): every `DRAIN_PERIOD`, the host's take of the runtime word, as the link thread
/// takes it, given up at the run's stop, then the run's lock, then the drain of every taking the area holds; ends when
/// `end`'s sender is dropped, once the vCPUs' threads have ended. Its holds of the run's lock are timed under its own
/// kind, and the guests' waits behind its holds of the word fall in the split's `unoverlapped`, as the host's do.
fn drain_every_period(lock: &GuestLock<'_>, stopping: &RunStop, end: std::sync::mpsc::Receiver<()>) {
    let mem = lock.view();
    while end.recv_timeout(DRAIN_PERIOD) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
        if !crate::monitor_code::take_word_for_guest(mem, crate::monitor_code::HOST_OWNER, &|| stopping.stopped()) {
            return;
        }
        let word = RuntimeWordGuard { mem, took: true };
        {
            let mut held = lock.serve(VcpuPages::FIRST).of("the timing's drain", 0);
            let counted = mem.read_u64(LOCK_TIMING + LOCK_TAKINGS_COUNT);
            if counted > 0 {
                drain_takings_from(mem, &mut held.records.word, counted);
            }
        }
        drop(word);
    }
}

/// The timing area as the guest left it.
pub fn read_runtime_word(mem: ConcurrentGuestMemory<'_>) -> RuntimeWordTimes {
    let counted = mem.read_u64(LOCK_TIMING + LOCK_TAKINGS_COUNT);
    let takings = read_entries(mem, counted);
    let counted_in_c = mem.read_u64(LOCK_TIMING + crate::monitor_code::LOCK_C_TAKINGS);
    RuntimeWordTimes {
        counted,
        takings,
        counted_in_c,
        lost: counted.saturating_sub(LOCK_TAKINGS),
    }
}

/// A host request's class (Sprint 386): its op in bits 7:0, and for the three ops whose first argument names a
/// sub-request (THREAD 30, EXCEPTION 31, KERNEL 33; `runtime.h`), that argument in bits 15:8, since the release cards of
/// `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` split those ops by sub-request. Every op and
/// sub-request `runtime.h` names is below 256 (`request_class_names_are_runtime_hs`).
pub fn request_class(op: u64, a0: u64) -> u64 {
    match op {
        30 | 31 | 33 => op & 0xFF | (a0 & 0xFF) << 8,
        _ => op & 0xFF,
    }
}

/// A taking's eighth word as the host writes it at a request (Sprint 386): the request's class in bits 15:0 and, from
/// bit 16, its call site as an offset into the runtime image, 0 outside it: the return address `w2m_host` was called
/// with (x30 at its `hvc #8`, a leaf's), or the `hvc` itself where a caller inlined it. The release cards of the design are by call site, and several ops are made from
/// sites of different cards (FILE_READ from LoadImageW's read, card 5, and ReadFile's, card 8); the site names which.
pub fn request_word(class: u64, return_address: u64) -> u64 {
    use guest_runtime::layout::{RUNTIME_IMAGE_SIZE, RUNTIME_IMAGE_VA};
    let site = return_address
        .checked_sub(RUNTIME_IMAGE_VA)
        .filter(|o| *o < RUNTIME_IMAGE_SIZE)
        .unwrap_or(0);
    class & 0xFFFF | site << 16
}

/// The class of a taking's eighth word, its bits 15:0.
pub fn word_class(word: u64) -> u64 {
    word & 0xFFFF
}

/// The class and call site of a taking's eighth word, its bits 47:0.
pub fn word_site(word: u64) -> u64 {
    word & 0xFFFF_FFFF_FFFF
}

/// What a taking held the runtime word for, as the vocabulary's `holder` names it (0.13, P27; Sprint 386): a host request
/// when its eighth word names one; an in-VM compile and install at the compile site; a guest service at a bridge, in
/// the C or at the exception entry; none at the switch stub, which is no holder the vocabulary names. `turn_start` and
/// `spin` are the host's takes, which the guest does not time.
pub fn holder_of(t: &Taking) -> Option<events::Holder> {
    use crate::monitor_code::Site;
    if word_class(t.request) != 0 {
        Some(events::Holder::HostRequest)
    } else if t.site == Site::Compile as u64 {
        Some(events::Holder::CompileInstall)
    } else if t.site == Site::Switch as u64 {
        None
    } else {
        Some(events::Holder::Service)
    }
}

/// `holder_of` as a split's key: 0 for none, else its place in `events::Holder::ALL` + 1.
pub fn holder_key(t: &Taking) -> u64 {
    holder_of(t).map_or(0, |h| {
        events::Holder::ALL.iter().position(|x| *x == h).unwrap() as u64 + 1
    })
}

/// The holder a `holder_key` names.
pub fn holder_of_key(key: u64) -> Option<events::Holder> {
    key.checked_sub(1)
        .and_then(|i| events::Holder::ALL.get(i as usize).copied())
}

/// The service a taking was made in (Sprint 386's amendment): the tag in its eighth word's bits 63:48
/// (`monitor_code::RUNTIME_SERVICE`, `guest::service_tag`) for a bridge's taking or the C's inside a service; 0 for a
/// switch's, a compile's or an exception entry's, whose word carries the last bridge's.
pub fn service_key(t: &Taking) -> u64 {
    use crate::monitor_code::Site;
    if t.site == Site::Bridge as u64 || t.site == Site::Runtime as u64 {
        t.request >> 48
    } else {
        0
    }
}

/// A request class's name, `runtime.h`'s enum names without their `W2M_HOST_` or `W2M_` prefix, the sub-request after a
/// slash ("THREAD/STACK_GROW"); a number the runtime does not name, by its number. 0 is no request.
pub fn request_class_name(class: u64) -> String {
    const OPS: [&str; 34] = [
        "none",
        "WRITE",
        "EXIT",
        "CLOCK",
        "UNIMPLEMENTED",
        "RUNTIME_FAULT",
        "FILE_LOOKUP",
        "FILE_OPEN",
        "FILE_CLOSE",
        "FILE_READ",
        "FILE_WRITE",
        "FILE_SIZE",
        "FILE_TRUNCATE",
        "FILE_UNLINK",
        "FILETIME",
        "MODULE",
        "PROC",
        "MODULE_PATH",
        "MODULE_AT",
        "VIRTUAL_ALLOC",
        "VIRTUAL_FREE",
        "VIRTUAL_PROTECT",
        "VIRTUAL_QUERY",
        "RANDOM",
        "FILE_STAT",
        "FILE_MKDIR",
        "FILE_RMDIR",
        "FILE_FSTAT",
        "FILE_DUP",
        "MAP_VIEW",
        "THREAD",
        "EXCEPTION",
        "FILE_LIST",
        "KERNEL",
    ];
    const THREAD: [&str; 11] = [
        "",
        "CREATE",
        "EXIT_STUB",
        "END",
        "SUSPEND",
        "RESUME",
        "CONTEXT",
        "EXIT_CODE",
        "SIGNAL_RETIRED",
        "STACK_GROW",
        "WAKE",
    ];
    const EXCEPTION: [&str; 3] = ["", "STUBS", "CAPTURE_XMM"];
    const KERNEL: [&str; 14] = [
        "",
        "EVENT_OPEN",
        "EVENT_STATE",
        "EVENT_TAKE",
        "EVENT_SET",
        "EVENT_RESET",
        "CLOSE",
        "PIPE_CREATE",
        "PIPE_READ",
        "PIPE_WRITE",
        "PROCESS_CREATE",
        "PROCESS_STATE",
        "REF",
        "NAMED_OPEN",
    ];
    let (op, sub) = (class & 0xFF, class >> 8 & 0xFF);
    let name = |names: &[&str], n: u64| match names.get(n as usize) {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => n.to_string(),
    };
    // an op alone (judge 3's count is by op), its sub-request 0, by its own name
    match op {
        30 if sub > 0 => format!("THREAD/{}", name(&THREAD, sub)),
        31 if sub > 0 => format!("EXCEPTION/{}", name(&EXCEPTION, sub)),
        33 if sub > 0 => format!("KERNEL/{}", name(&KERNEL, sub)),
        _ => name(&OPS, op),
    }
}

/// One request class's share of the runtime word's takings (Sprint 386, card M): the holdings whose last request is of
/// the class, and the waits of other takings that overlap such a holding. Counter ticks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassShare {
    /// each holding's ticks, taken to released
    pub holds: Vec<u64>,
    /// each wait's whole ticks, wait start to taken, of the takings whose wait overlaps a holding of this class; a wait
    /// that overlaps holdings of several classes counts under each
    pub waits: Vec<u64>,
    /// of those waits, the ticks a holding of this class overlaps
    pub overlapped: u64,
}

/// The runtime word's takings split by the class of the last host request each holding made (Sprint 386; card M of
/// `docs/design-host-requests-off-the-runtime-word-2026-11-26.md`: "A wait whose span overlaps another vCPU's holding of
/// class X counts under X; every vCPU reads the one virtual counter").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestSplit {
    /// by class (`request_class`), 0 for the holdings that made no request
    pub classes: BTreeMap<u64, ClassShare>,
    /// the ticks from the first taking's wait start to the last taking's release
    pub span: u64,
    /// the takings' wait ticks no timed holding overlaps: the host's own holdings, which the guest does not time, and
    /// the hand-over between holders
    pub unoverlapped: u64,
    /// the takings whose times ran backward, left out of the split
    pub backward: u64,
}

impl RequestSplit {
    /// The holdings that carry a request, of every class but 0.
    pub fn request_holdings(&self) -> u64 {
        self.classes
            .iter()
            .filter(|(class, _)| **class != 0)
            .map(|(_, share)| share.holds.len() as u64)
            .sum()
    }
}

/// The split of `takings` (Sprint 386). The word is held by one holder at a time, so the holdings, in the order the
/// takings were taken, do not overlap one another, and a holding that overlaps a taking's wait is another holder's: a
/// vCPU waiting holds nothing. Each wait is walked against the holdings taken before its own taking whose release is past
/// its start.
pub fn request_split(takings: &[Taking]) -> RequestSplit {
    request_split_by(takings, |t| word_class(t.request))
}

/// `request_split` keyed by `key` of each taking: the class of its eighth word for the classes, the class and call site
/// for the sites, the service (`service_key`) for the services (Sprint 386).
pub fn request_split_by(takings: &[Taking], key: impl Fn(&Taking) -> u64) -> RequestSplit {
    let mut split = RequestSplit::default();
    let mut holdings: Vec<&Taking> = Vec::with_capacity(takings.len());
    for t in takings {
        if t.wait_start <= t.taken && t.taken <= t.released {
            holdings.push(t);
        } else {
            split.backward += 1;
        }
    }
    holdings.sort_by_key(|t| t.taken);
    let (Some(first), Some(last)) = (
        holdings.iter().map(|t| t.wait_start).min(),
        holdings.iter().map(|t| t.released).max(),
    ) else {
        return split;
    };
    split.span = last - first;
    // the latest release among the holdings up to each, so a search finds the first that may reach a wait's start
    let reach: Vec<u64> = holdings
        .iter()
        .scan(0, |most, t| {
            *most = (*most).max(t.released);
            Some(*most)
        })
        .collect();
    for t in &holdings {
        split
            .classes
            .entry(key(t))
            .or_default()
            .holds
            .push(t.released - t.taken);
    }
    for t in &holdings {
        if t.taken == t.wait_start {
            continue;
        }
        let mut by_class: BTreeMap<u64, u64> = BTreeMap::new();
        let mut covered = 0;
        let from = reach.partition_point(|r| *r <= t.wait_start);
        for h in holdings[from..].iter().take_while(|h| h.taken < t.taken) {
            let overlap = h.released.min(t.taken).saturating_sub(h.taken.max(t.wait_start));
            if overlap > 0 {
                *by_class.entry(key(h)).or_default() += overlap;
                covered += overlap;
            }
        }
        let wait = t.taken - t.wait_start;
        split.unoverlapped += wait.saturating_sub(covered);
        for (class, overlap) in by_class {
            let share = split.classes.entry(class).or_default();
            share.waits.push(wait);
            share.overlapped += overlap;
        }
    }
    split
}

/// One taking of a leaf lock as the timed image wrote it (Sprint 358; `monitor_code::LOCK_AREAS`): virtual-counter
/// ticks at its wait's start (its taken time when it did not wait), its taking and its release, and the lock word as
/// its holder read it when it wrote the entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockTaking {
    pub wait_start: u64,
    pub taken: u64,
    pub released: u64,
    pub held: u64,
}

/// A leaf lock's takings: how many it counted, and those it wrote (no more than `LOCK_AREA_TAKINGS`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LockTimes {
    pub counted: u64,
    pub takings: Vec<LockTaking>,
}

/// The four leaf locks' timing areas as the guest left them, in `events::Lock::ALL`'s order.
pub fn read_locks(mem: ConcurrentGuestMemory<'_>) -> Vec<(events::Lock, LockTimes)> {
    use crate::monitor_code::{LOCK_AREA, LOCK_AREA_ENTRIES, LOCK_AREA_ENTRY, LOCK_AREA_TAKINGS, LOCK_AREAS};
    events::Lock::ALL
        .iter()
        .enumerate()
        .map(|(k, &lock)| {
            let area = LOCK_AREAS + LOCK_AREA * k as u64;
            let counted = mem.read_u64(area);
            let takings = (0..counted.min(LOCK_AREA_TAKINGS))
                .map(|i| {
                    let w = |n: u64| mem.read_u64(area + LOCK_AREA_ENTRIES + LOCK_AREA_ENTRY * i + 8 * n);
                    LockTaking {
                        wait_start: w(0),
                        taken: w(1),
                        released: w(2),
                        held: w(3),
                    }
                })
                .collect();
            (lock, LockTimes { counted, takings })
        })
        .collect()
}

/// The kind the whole-block judge's host time is counted under, apart from the exit it follows (Sprint 257): the
/// record's `run_seconds` "host judge".
pub const JUDGE_KIND: &str = "judge";

/// What a run did.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub stop: Stop,
    /// the misses a bridge answered, by thunk
    pub bridged: BTreeMap<u64, u64>,
    /// the blocks the C compiler compiled: x86 start -> code VA
    pub blocks: BTreeMap<u64, u64>,
    /// `VMC_COUNTS` at the stop, by name
    pub counts: BTreeMap<&'static str, u64>,
    /// the virtual counter's ticks the miss stub spent calling the in-VM compiler, at the stop (Sprint 247), with the
    /// longest compile and the most in a frame (Sprint 248); 0 unless `Start::time_compile` asked for them
    pub compile_ticks: crate::monitor_code::CompileTicks,
    /// each served exit's host time, from the vCPU's exit to its next run, in ns
    pub serve_ns: Vec<u64>,
    /// the same times by the exit's kind (`hvc <k>`, `vtimer`, or `ec 0x<class>`), for step 3's measure (Sprint 163),
    /// the whole-block judge's part as `JUDGE_KIND` (Sprint 257)
    pub serve_by_kind: BTreeMap<String, Vec<u64>>,
    /// each turn's start, the slice's end and whether another process is due read under the runtime word and the lock
    /// before the vCPU runs, in ns, one a run of the vCPU; not counted in `serve_ns` (Sprint 324: the run-loop design's
    /// measure of its first form against the second)
    pub turn_start_ns: Vec<u64>,
    /// the runtime word's takings when the guest times them (Sprint 164)
    pub runtime_word: RuntimeWordTimes,
    /// each leaf lock's takings when the guest times them (Sprint 358), in `events::Lock::ALL`'s order; empty untimed
    pub locks: Vec<(events::Lock, LockTimes)>,
    /// each run's time, from `hv_vcpu_run`'s call to its return, in ns
    pub run_ns: Vec<u64>,
    /// the exits, by hvc number (0 for a non-hvc exit)
    pub exits: BTreeMap<u16, u64>,
    /// the instructions executed at the stop, the monitor's count the exit ledger's executed column reads
    /// (`vm.instructions_executed()`; Sprint 210, SERVICE_UNIMPLEMENTED's `instructions_executed`)
    pub executed: u64,
    /// each thread the guest created, as CreateThread's host half left it (Sprint 156)
    pub created: Vec<Created>,
    /// each thread request THREAD_EXIT_STUB, THREAD_END and THREAD_EXIT_CODE the host served, in order (Sprint 157)
    pub thread_requests: Vec<ThreadRequest>,
    /// each `hvc #12` hand-over the host served, in order (Sprint 157)
    pub handovers: Vec<Handover>,
    /// every block translated, the C's and the host's, in the order the Python's `vm.translations` keeps (Sprint 158):
    /// the C's log at each exit (`_vm_compiled` 2577), the host's at its compile (`_compile` 4638)
    pub translations: Vec<Translation>,
    /// the start of each block the in-VM compiler compiled, in its log's order, the host's compiles not among them
    /// (Sprint 249: the compiles by image)
    pub vm_compile_starts: Vec<u64>,
    /// the services that change state two vCPUs share (`hvc #1`, `#4`, `#12`, `#13`) served with the runtime word held
    /// neither by the host nor by the vCPU itself, the word read after the take (Sprint 286 for the miss, 294 for the
    /// rest): 0 when each runs under the word, beside the guest's own services, which hold it
    pub served_outside_word: u64,
    /// judge 3 of `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` (Sprint 386, its card M): the host
    /// requests (`hvc #8`) made with the runtime word held by the requesting vCPU's own owner, by op; equal to the
    /// `hvc #8` exits while every request is made under the word, and each release card's ops fall to 0
    pub requests_under_word: BTreeMap<u64, u64>,
    /// the run's lock's waits and holds by what it served (`GuestLock`, `Held::of`), when the run times its runtime word
    /// (Sprint 386); empty otherwise
    pub guest_lock: BTreeMap<String, GuestLockTimes>,
    /// the times the vCPU was resumed through `FLUSH_STUB` after a request split a block, each ending at `hvc #15`
    /// (Sprint 304): equal to `guest.served.splits` at the stop, every split followed by its flush
    pub flushes: u64,
    /// the model steps of a form x86 locks, each taken with every other vCPU stopped (Sprint 331; the run-loop design's
    /// precondition 8, "the batch run counts such steps"): on one vCPU the stop has no other vCPU, and the count is the
    /// same
    pub locked_steps: u64,
    /// the instructions retired at each in-VM compile and install, in its log's order (Sprint 266), from the words
    /// `Timing::instructions_at_compile` writes; all 0 without it
    pub instructions_at: InstructionsAt,
    /// each vCPU's count of runs, `hv_vcpu_run` calls, in the vCPU's order (Sprint 327): a vCPU past the first runs only
    /// once it has taken a thread, so its count above 0 says it ran guest code
    pub runs_by_vcpu: Vec<u64>,
    /// the own pages of the vCPU whose stop is the run's (Sprint 368), whose current thread and stack name the stop's
    /// thread and call (`Guest::stopping_thread`); None when no vCPU stopped the run (the time limit, another process's
    /// stop through the link thread, a run that ended before its vCPUs ran)
    pub stopped_on: Option<crate::VcpuPages>,
}

impl Outcome {
    /// An outcome with nothing in it yet, the stop to be set at the run's end; the crate's tests make one of a stop
    /// (Sprint 368).
    pub(crate) fn empty() -> Outcome {
        Outcome {
            stop: Stop::Exit(String::new()),
            bridged: BTreeMap::new(),
            blocks: BTreeMap::new(),
            counts: BTreeMap::new(),
            compile_ticks: Default::default(),
            serve_ns: Vec::new(),
            serve_by_kind: BTreeMap::new(),
            turn_start_ns: Vec::new(),
            runtime_word: RuntimeWordTimes::default(),
            locks: Vec::new(),
            run_ns: Vec::new(),
            exits: BTreeMap::new(),
            executed: 0,
            created: Vec::new(),
            thread_requests: Vec::new(),
            handovers: Vec::new(),
            translations: Vec::new(),
            vm_compile_starts: Vec::new(),
            instructions_at: InstructionsAt::default(),
            served_outside_word: 0,
            requests_under_word: BTreeMap::new(),
            guest_lock: BTreeMap::new(),
            flushes: 0,
            locked_steps: 0,
            runs_by_vcpu: Vec::new(),
            stopped_on: None,
        }
    }

    /// One vCPU's loop's part, its times, exits and counts, added to the run's (Sprint 327: the merged outcome); the
    /// records the lock holds and the counts read from guest memory at the stop are the run's own, not a vCPU's.
    fn add_vcpu(&mut self, vcpu: Outcome) {
        self.runs_by_vcpu.push(vcpu.run_ns.len() as u64);
        self.serve_ns.extend(vcpu.serve_ns);
        for (kind, ns) in vcpu.serve_by_kind {
            self.serve_by_kind.entry(kind).or_default().extend(ns);
        }
        self.turn_start_ns.extend(vcpu.turn_start_ns);
        self.run_ns.extend(vcpu.run_ns);
        for (number, n) in vcpu.exits {
            *self.exits.entry(number).or_default() += n;
        }
        self.served_outside_word += vcpu.served_outside_word;
        for (op, n) in vcpu.requests_under_word {
            *self.requests_under_word.entry(op).or_default() += n;
        }
        self.flushes += vcpu.flushes;
        self.locked_steps += vcpu.locked_steps;
    }
}

/// The instructions retired at the calls that logged a block inside the VM (Sprint 266), compiles and installs apart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstructionsAt {
    pub compiles: Vec<u64>,
    pub installs: Vec<u64>,
}

/// A translated block: its guest range [start, end) and its code address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Translation {
    pub start: u64,
    pub end: u64,
    pub code: u64,
}

/// A thread request the host served: the sub-request, its first argument, the answer and the thread current at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadRequest {
    pub sub: u64,
    pub a0: u64,
    pub answer: u64,
    pub current: u64,
}

/// A hand-over: state.schedule's bits, the thread that handed vCPU 0 over and the one current after; 0 when the
/// process ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handover {
    pub schedule: u32,
    pub from: u64,
    pub to: u64,
}

/// A created thread at THREAD_CREATE's return: its id, its run table entry and vector slot, and the count and limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    pub tid: u64,
    pub entry: Vec<u8>,
    pub vectors: Vec<u8>,
    pub count: u64,
    pub limit: u64,
}

/// vm_monitor.c `vswap` (440-482): Q0-Q15, FPCR and FPSR to the outgoing thread's slot at memory offset `save`, then
/// from the incoming thread's slot at `load`. A slot is 16 registers of 16 bytes, then FPCR and FPSR of 8 each.
fn swap_vectors(vcpu: &Vcpu<'_>, mem: ConcurrentGuestMemory<'_>, save: u64, load: u64) -> Result<(), HvError> {
    save_vectors(vcpu, mem, save)?;
    load_vectors(vcpu, mem, load)
}

/// `vswap`'s first half: the vCPU's vector registers to the slot at `save`, for a thread put down with no thread loaded
/// after it (Sprint 327: a vCPU that parks).
fn save_vectors(vcpu: &Vcpu<'_>, mem: ConcurrentGuestMemory<'_>, save: u64) -> Result<(), HvError> {
    for n in 0..16u8 {
        mem.write(save + 16 * u64::from(n), &vcpu.simd(n)?.to_le_bytes());
    }
    mem.write_u64(save + 256, vcpu.reg(Reg::Fpcr)?);
    mem.write_u64(save + 264, vcpu.reg(Reg::Fpsr)?);
    Ok(())
}

/// `vswap`'s second half: the slot at `load` to the vCPU's vector registers, for a thread taken by a vCPU that had none
/// (Sprint 327).
fn load_vectors(vcpu: &Vcpu<'_>, mem: ConcurrentGuestMemory<'_>, load: u64) -> Result<(), HvError> {
    for n in 0..16u8 {
        let mut register = [0u8; 16];
        mem.read(load + 16 * u64::from(n), &mut register);
        vcpu.set_simd(n, u128::from_le_bytes(register))?;
    }
    vcpu.set_reg(Reg::Fpcr, mem.read_u64(load + 256))?;
    vcpu.set_reg(Reg::Fpsr, mem.read_u64(load + 264))
}

/// `_dispatch_insert` (vm_backend 4827-4849): (target, va) in its pair, in a slot that is empty or holds it, else
/// first, the first slot's entry moved to the second. Each pair is stored whole after a release fence (Sprint 276):
/// the dispatcher reads a pair by one `LDP` with no lock, so on several vCPUs two stores would let it match a new
/// target with an old block, or the old target with a new one when a filled slot is rewritten. Only the host writes
/// the table, under its compile lock, so its own reads are plain.
pub fn dispatch_insert(mem: ConcurrentGuestMemory<'_>, target: u64, va: u64) {
    let at = DISPATCH_TABLE + 16 * dispatch_slot(target);
    // way 0 read whole, as it may be moved to way 1 (Sprint 286)
    let ((t0, v0), t1) = (mem.load_pair(at), mem.read_u64(at + 16));
    let publish = |slot: u64, t: u64, v: u64| mem.store_pair_release(slot, t, v);
    if t0 == EMPTY_TARGET || t0 == target {
        publish(at, target, va);
    } else if t1 == EMPTY_TARGET || t1 == target {
        publish(at + 16, target, va);
    } else {
        publish(at + 16, t0, v0);
        publish(at, target, va);
    }
}

/// The process area from `PROCESS_VA` up to the trace (`TRACE_OFF`), the exit ledger's last column (Sprint 209).
fn process_below_trace(mem: &[u8]) -> &[u8] {
    let at = MONITOR_SIZE as usize;
    &mem[at..at + guest_runtime::layout::TRACE_OFF as usize]
}

/// The code an `hvc 1` hands back for `target` without a compile: with the host's compiler present, its map alone,
/// which holds both compilers' blocks (`vm_compiled` adds the VM's) and from which a guest write drops a page's blocks
/// (`HostCompiler::code_written`); without it, the in-VM compiler's, which no write handler drops from. The frozen host
/// read its one map so (`vm_backend.py` 5242, 4568). Sprint 250: reading the VM's map first handed back a block's old
/// code once a batch run, at 0x1222ee5fff in the run-time code's arena, after its page was written.
fn known_block(vm_blocks: &BTreeMap<u64, u64>, host_blocks: Option<&BTreeMap<u64, u64>>, target: u64) -> Option<u64> {
    host_blocks.unwrap_or(vm_blocks).get(&target).copied()
}

/// `_vm_compiled` (vm_backend 2559-2580): each block block_compiler.c compiled since the last exit, from its log entry
/// (start, end, code, then u32s first, nmarks, count, cut, live_out, live_used, npages, and the pages at 56), noted as
/// the host notes its own compiles: the marks' tails (`_note_tails`, so a model step's give-back counts the block's
/// unrun instructions; Sprint 207: before, a model step in a block the VM compiled gave nothing back, and the count ran
/// 7 instructions ahead of the frozen host's at the batch run's first `hvc 11`), the block, the pages it covers and the
/// pages it lists, and the translation; then the log emptied. Through the view (Sprint 283). The caller holds the
/// runtime word, which every in-VM compile and install appends under (Sprint 275, census D6: on several vCPUs
/// another's append between the read and the reset would be lost), and the run's lock, `records` and `host` being
/// what the lock guards (Sprint 311).
fn vm_compiled(mem: ConcurrentGuestMemory<'_>, records: &mut Records, mut host: Option<&mut HostCompiler>) {
    use guest_runtime::layout::{PAGE, RECON_TABLE};
    let n = mem.read_u64(VM_COMPILER + VMC_LOG_COUNT);
    for i in 0..n {
        let at = VM_COMPILER + VMC_LOG + VMC_LOG_ENTRY * i;
        let (start, end, code) = (mem.read_u64(at), mem.read_u64(at + 8), mem.read_u64(at + 16));
        records.blocks.insert(start, code);
        let u32_at = |off: u64| u64::from(mem.read_u32(at + off));
        let (first, count, npages, installed) = (u32_at(24), u32_at(32), u32_at(48), u32_at(52) == 1);
        let executed = mem.read_u64(at + VMC_LOG_EXECUTED);
        if installed {
            records.instructions_at.installs.push(executed);
        } else {
            records.instructions_at.compiles.push(executed);
        }
        let hosts: Vec<u64> = (1..=count)
            .map(|k| mem.read_u64(RECON_TABLE + 16 * (first + k)))
            .collect();
        if installed {
            // an install by the installer inside the VM (Sprint 263; card 5's V), not a compile; `pad` cleared, the C
            // leaving it unwritten in a slot it reuses
            mem.write_u32(at + 52, 0);
            if let Some(h) = host.as_deref_mut() {
                h.installed_in_vm(mem, start, end, code, &hosts);
            }
            continue;
        }
        records.translations.push(Translation { start, end, code });
        records.vm_compile_starts.push(start);
        let Some(h) = host.as_deref_mut() else {
            continue;
        };
        h.tails.note(&hosts);
        h.blocks.insert(start, code);
        let mut page = start & !(PAGE - 1);
        while page < end {
            h.code_pages.entry(page).or_default().insert(start);
            page += PAGE;
        }
        for k in 0..npages {
            h.code_pages
                .entry(mem.read_u64(at + 56 + 8 * k))
                .or_default()
                .insert(start);
        }
        h.translations.push((start, end));
    }
    mem.write_u64(VM_COMPILER + VMC_LOG_COUNT, 0);
}

/// Runs `guest`'s program from its entry on `vcpu`, one thread, until the first miss the host must compile or an exit
/// this run does not serve (`VM.steps` 4964-5095 and `serve_exit` 5197-5243 for one vCPU and one thread).
pub fn run_to_first_decline(
    guest: &mut Guest,
    loaded: &Loaded,
    vm: &Vm,
    limit: Option<Duration>,
    max_steps: u64,
) -> Result<Outcome, HvError> {
    run(guest, loaded, vm, limit, max_steps, None)
}

/// As `run_to_first_decline`, with the host compiling the blocks the VM's C declines (Sprint 155: `serve_exit`'s
/// `_compile`, 5243, and its code-write exit, 5297-5299), until an exit this run does not serve or a block it cannot
/// compile.
/// `_give_back` with `_stop_block_length` (vm_backend 4862-4878): a thread leaving at a block's stop goes on at the
/// block's entry, whose SUBS counts the block again, so the block's instructions come off the count. `after_stop` is
/// the word after the stop's `hvc #4`, the B to the block's body; the SUBS x23, x23, #n is two words before the body.
fn give_back(guest: &mut Guest, after_stop: u64) -> Result<(), String> {
    let mem = guest.memory_view();
    let off = after_stop - MONITOR_VA;
    let imm26 = i64::from(mem.read_u32(off) & 0x3FF_FFFF);
    let body = (off as i64 + 4 * if imm26 >> 25 != 0 { imm26 - (1 << 26) } else { imm26 }) as u64;
    let subs = mem.read_u32(body - 8);
    let reg = REG_BUDGET;
    if subs & !(0xFFF << 10) != 0xF100_0000 | reg << 5 | reg {
        return Err(format!(
            "the word before the block's body at 0x{body:x} is 0x{subs:08x}, not its SUBS"
        ));
    }
    let count = mem.read_u64(guest.served.vcpu.monitor);
    mem.write_u64(guest.served.vcpu.monitor, count - u64::from(subs >> 10 & 0xFFF));
    Ok(())
}

/// Whether a run may have `n` vCPUs (Sprint 308; the run-loop design's card 4a): one always; more refused, each reason
/// by name: FEAT_LSE2 not reported (the dispatch pair's single-copy atomicity rests on it, the guest-memory design's
/// choice 3; `lse2` is `hypervisor::feature("FEAT_LSE2")`); a diagnostic (each reads every exit in order, which two
/// threads do not have); the instruction clock (Sprint 315; `instruction_clock_allowed`, which the run loop applies
/// to every caller from Sprint 365); more than the layout's vCPUs. The second vCPU itself is built (Sprint 327). A
/// child process is no reason from Sprint 365 (card 4f4 of `docs/design-a-process-that-starts-another-2026-11-26.md`):
/// a child gets its parent's count, a child of a several-vCPU run running on its run's vCPUs and a child of a one-vCPU
/// run on one (`w2m-vm --child`).
pub fn vcpus_allowed(n: u32, lse2: Option<i32>, diagnostics: &[&str], clock: bool) -> Result<(), String> {
    if n <= 1 {
        return Ok(());
    }
    if lse2 != Some(1) {
        return Err(format!("{n} vCPUs refused: FEAT_LSE2 not reported ({lse2:?})"));
    }
    if let Some(d) = diagnostics.first() {
        return Err(format!("{n} vCPUs refused: {d} reads every exit in order"));
    }
    instruction_clock_allowed(n, clock)?;
    // the monitor region has pages for this many vCPUs (`MAX_VCPUS`, its eight vCPU areas; Sprint 327)
    if u64::from(n) > guest_runtime::layout::MAX_VCPUS {
        return Err(format!(
            "{n} vCPUs refused: the layout has pages for {}",
            guest_runtime::layout::MAX_VCPUS
        ));
    }
    Ok(())
}

/// Whether a run of `n` vCPUs may take the instruction clock (`clock`): on one vCPU only. The C runtime's clock reads
/// the running vCPU's own count (`process.c` 45; Sprint 315), and stays on one vCPU (Sprint 360, the per-vCPU pages
/// design's "Not decided here" settled): the deterministic clock for tests, its threads taken in turn, as QEMU's
/// `--icount` falls back to round robin ("System emulation will fall back to the original round robin approach if: ...
/// enabling --icount mode", `docs/devel/multi-thread-tcg.rst`); a family's start on it runs on the wall clock above one
/// vCPU (`w2m-vm`, before it calls the run loop). `vcpus_allowed` asks it, and from Sprint 365 the run loop itself does
/// (`run`), so no caller of the run loop runs the clock on several vCPUs (the Decision "The instruction clock on several
/// vCPUs"; reviewer-4's thirty-third review, Low 1).
pub fn instruction_clock_allowed(n: u32, clock: bool) -> Result<(), String> {
    if n > 1 && clock {
        return Err(format!(
            "{n} vCPUs refused: the instruction clock reads the running vCPU's own count"
        ));
    }
    Ok(())
}

/// What the flush stub's nested runs saw inside a split, which the run loop folds into its outcome (Sprint 305).
#[derive(Default)]
pub struct FlushCounts {
    pub flushes: std::cell::Cell<u64>,
    pub cancelled: std::cell::Cell<bool>,
    /// the runs through `CODE_SYNC_STUB` before a publish on several vCPUs (Sprint 346), each ending at `hvc #16`
    pub syncs: std::cell::Cell<u64>,
}

/// The requesting vCPU, exited for a request, run by the host through the stub at `entry` with `args` in its registers
/// until the stub's `hvc #done`, then given back its PC, PSTATE and general registers as they were (Sprint 305's flush,
/// made common at Sprint 346 for the code sync): a vtimer exit runs the stub again with the timer masked, as the run
/// loop masks it; a cancel, which `hv_vcpus_exit` leaves pending for the next run when the vCPU is out ("it will return
/// immediately without entering the guest", `hv_vcpu.h` 377-378), runs it again too, noted in `counts` and reported
/// after; any other exit fails, named by `what`. x23, the budget, is not touched.
fn run_through_stub(
    vcpu: &Vcpu,
    counts: &FlushCounts,
    entry: u64,
    done: u32,
    args: &[(u8, u64)],
    what: &str,
) -> Result<(), String> {
    let e = |e: HvError| format!("{what}: {e:?}");
    let pc = vcpu.reg(Reg::Pc).map_err(e)?;
    let cpsr = vcpu.reg(Reg::Cpsr).map_err(e)?;
    let mut x = [0u64; 31];
    for (i, v) in x.iter_mut().enumerate() {
        *v = vcpu.reg(Reg::X(i as u8)).map_err(e)?;
    }
    for &(r, v) in args {
        vcpu.set_reg(Reg::X(r), v).map_err(e)?;
    }
    vcpu.set_reg(Reg::Pc, MONITOR_VA + entry).map_err(e)?;
    loop {
        match vcpu.run().map_err(e)? {
            exit if exit.hvc_immediate() == Some(done as u16) => break,
            Exit::VtimerActivated => vcpu.set_vtimer_mask(true).map_err(e)?,
            Exit::Canceled => counts.cancelled.set(true),
            other => return Err(format!("{what} left by {other:?}, not hvc #{done}")),
        }
    }
    vcpu.set_reg(Reg::Pc, pc).map_err(e)?;
    vcpu.set_reg(Reg::Cpsr, cpsr).map_err(e)?;
    for (i, v) in x.iter().enumerate() {
        vcpu.set_reg(Reg::X(i as u8), *v).map_err(e)?;
    }
    Ok(())
}

/// The code at guest addresses [start, end) made visible to every vCPU's instruction fetch before its entry is
/// published (Sprint 346): the requesting vCPU run through `CODE_SYNC_STUB`, Arm ARM B2.2.5's writer's sequence, its
/// `dsb ish` completing the clean and the invalidation on every vCPU before the host's publish, which follows.
pub fn sync_code_through_stub(vcpu: &Vcpu, counts: &FlushCounts, start: u64, end: u64) -> Result<(), String> {
    use crate::monitor_code::HVC_CODE_SYNCED;
    run_through_stub(
        vcpu,
        counts,
        crate::CODE_SYNC_STUB,
        HVC_CODE_SYNCED,
        &[(0, start), (1, end)],
        "the code sync stub",
    )?;
    counts.syncs.set(counts.syncs.get() + 1);
    Ok(())
}

/// A block split's flush (Sprint 305; the design's precondition 4): the requesting vCPU, exited for the request, run by
/// the host from inside the split at `FLUSH_STUB` until its `hvc #15`, which invalidates every vCPU's TLB before the
/// table is written, then given back its PC, PSTATE and general registers as they were. A second, smaller run loop
/// (reviewer-3, by message at 304): a vtimer exit runs the stub again with the timer masked, as the run loop masks it; a
/// cancel, which `hv_vcpus_exit` leaves pending for the next run when the vCPU is out ("it will return immediately
/// without entering the guest", `hv_vcpu.h` 377-378), runs it again too, noted in `counts` and reported after the split,
/// so no block is left invalid; any other exit fails the split. x23, the budget, is not touched.
pub fn flush_through_stub(vcpu: &Vcpu, counts: &FlushCounts) -> Result<(), String> {
    run_through_stub(vcpu, counts, crate::FLUSH_STUB, HVC_TLB_FLUSHED, &[], "the flush stub")?;
    counts.flushes.set(counts.flushes.get() + 1);
    Ok(())
}

/// The vector slot of thread `tid`, where a thread put down keeps its vector registers (Sprint 327: a vCPU that parks
/// saves them there, as `vswap` does at a switch).
fn vector_slot(guest: &Guest, tid: u64) -> Option<u64> {
    let t = guest.served.threads.get(&tid)?;
    Some(
        guest
            .memory_view()
            .read_u64(crate::threads::entry(t.index) + crate::threads::E_VSLOT),
    )
}

/// The host's take of the runtime word for one service (Sprint 338, the host design's Change 1, its first card): whether
/// the host took it, and the word released in `Drop` when it did, so a service whose guard goes out of scope, by any
/// return, a `?` or a panic, cannot leave the word held for every other vCPU to spin on. One place that cannot be paired
/// wrongly (Ousterhout, *A Philosophy of Software Design*, 2nd ed., chapter 10, "Define Errors Out of Existence"; *The
/// Rust Programming Language*, 15.3, "Running Code on Cleanup with the Drop Trait"): until Sprint 338 nine sites paired
/// the take with a release by hand. A vCPU that held the word already (a miss inside the runtime) keeps it, and its
/// guard releases nothing. A site that must let the word go before a later step drops its guard there; the lock's
/// guard is dropped first, the word outermost.
#[must_use = "a guard dropped at once lets the word go before the service it guards"]
struct RuntimeWordGuard<'a> {
    mem: ConcurrentGuestMemory<'a>,
    /// the host took the word, and the guard's drop releases it
    took: bool,
}

impl Drop for RuntimeWordGuard<'_> {
    fn drop(&mut self) {
        if self.took {
            crate::monitor_code::host_release_runtime_word(self.mem);
        }
    }
}

/// The runtime word taken for the host, for a service that changes state two vCPUs share (`hvc #1`, `#4`, `#12`, `#13`;
/// `docs/design-run-loop-on-several-vcpus-2026-10-31.md`, "The exits"), by the vCPU whose monitor data page is at
/// `monitor`: its guard, which releases it if the host took it; a vCPU that holds it already (a miss inside the
/// runtime) keeps it. A service found outside it after the take, the word held neither by the host nor by this vCPU, is
/// counted in `outside`. With no run's stop to read: `turn`'s take after the Machine's wait, a process with a machine
/// link running on one vCPU (Sprint 325; from Sprint 364 the turn form is one vCPU's alone, `KernelLock::turns`, and
/// several vCPUs take no turns); every other take is `take_word`'s (Sprint 329).
fn take_word_unchecked<'a>(mem: ConcurrentGuestMemory<'a>, monitor: u64, outside: &mut u64) -> RuntimeWordGuard<'a> {
    let own = crate::monitor_code::vcpu_owner(mem, monitor);
    let took = crate::monitor_code::host_take_runtime_word(mem, own);
    let holder = mem
        .atomic_u32(RUN_TABLE + crate::monitor_code::RUNTIME_LOCK)
        .load(std::sync::atomic::Ordering::Relaxed);
    *outside += u64::from(holder != crate::monitor_code::HOST_OWNER && holder != own);
    RuntimeWordGuard { mem, took }
}

/// `take_word_unchecked`, then the run's stop read (Sprint 329; reviewer-3's Low 2 at 327): None when the run has
/// stopped, the guard dropped, giving the word back if the host took it, so the service returns before it reads what
/// the word guards. An ended vCPU's guest's hold is let go at its stop (`release_guests_word`), and the state under it
/// may be half written; a take that finds the stop reads none of it. The take's guard otherwise.
fn take_word<'a>(
    mem: ConcurrentGuestMemory<'a>,
    monitor: u64,
    outside: &mut u64,
    stopping: &RunStop,
) -> Option<RuntimeWordGuard<'a>> {
    let word = take_word_unchecked(mem, monitor, outside);
    if stopping.stopped() {
        drop(word); // the word given back if the host took it
        return None;
    }
    Some(word)
}

/// What a served exit or the in-VM compiler's drain writes into `Outcome` (the run-loop design's "The run loop's own
/// state"; Sprint 311): behind the run's lock with the guest, moved into `Outcome` at the run's end.
#[derive(Default)]
pub struct Records {
    pub bridged: BTreeMap<u64, u64>,
    pub blocks: BTreeMap<u64, u64>,
    pub translations: Vec<Translation>,
    pub created: Vec<Created>,
    pub thread_requests: Vec<ThreadRequest>,
    pub handovers: Vec<Handover>,
    pub vm_compile_starts: Vec<u64>,
    pub instructions_at: InstructionsAt,
    /// on several vCPUs, the code cache's guest address below which every word has been through the code sync
    /// (Sprint 346): blocks, installs and bridges are all placed at the one cursor, so [this, cursor) is all that a
    /// publish may need synced; 0 before the first sync, read as the code cache's start
    pub code_synced: u64,
    /// the runtime word's takings drained from the timing area at exits (Sprint 386; `Guest::drain_runtime_word`)
    pub word: Drained,
}

/// The run's shared state: the guest, the host's compiler and the records (Sprint 311).
pub struct Shared<'a> {
    pub guest: &'a mut Guest,
    pub host: Option<&'a mut HostCompiler>,
    pub records: Records,
}

/// The run's shared state behind one lock (Sprint 310 the guest; Sprint 311 the host's compiler and the records with
/// it; the run-loop design's "How the threads share `Guest`"): taken once per served exit, inside the runtime word,
/// which `serve` asserts before it locks, in release builds too (card 2's guard; Sprint 311). The lock holds the run's
/// borrows, so `run`'s callers keep theirs and get them back when it is dropped. The word lives in guest memory, so the
/// lock keeps a view of the mapping, made once at its creation from the guest's own `mmap` (`GuestMemory::as_ptr`),
/// not reached through the borrow; the view is `Sync`, so card 4c's vCPU threads can share the lock
/// (`the_lock_is_shared_by_threads`).
pub struct GuestLock<'a> {
    shared: std::sync::Mutex<Shared<'a>>,
    mapping: ConcurrentGuestMemory<'a>,
    /// when the run times its runtime word (Sprint 386, card M's third measure): each serve's wait for the lock and its
    /// hold, by what it serves (`Held::of`), taken by the host's clock before the lock, after it and at the guard's drop
    timing: Option<std::sync::Mutex<BTreeMap<String, GuestLockTimes>>>,
}

/// `GuestLock`'s waits and holds for one kind of serve, in ns, one a serve (Sprint 386).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuestLockTimes {
    pub wait_ns: Vec<u64>,
    pub hold_ns: Vec<u64>,
}

/// The run's shared state served to one vCPU, the lock held until it is dropped (Sprint 386: the lock's guard, timed in
/// a timed run). Its kind, named by `of`, is what its times are counted under; "other" until named.
pub struct Held<'l, 'a> {
    guard: Option<std::sync::MutexGuard<'l, Shared<'a>>>,
    lock: &'l GuestLock<'a>,
    /// the lock's taking, by the host's clock, and the wait before it, when the run times its lock
    taken: Option<(Instant, u64)>,
    kind: &'static str,
    /// a host request's class (`request_class`), named after the kind for `hvc 8`; 0 for none
    class: u64,
}

impl<'l, 'a> Held<'l, 'a> {
    /// The serve's kind, and the request class for `hvc 8`, its times counted under them.
    pub fn of(mut self, kind: &'static str, class: u64) -> Held<'l, 'a> {
        self.kind = kind;
        self.class = class;
        self
    }
}

impl<'a> std::ops::Deref for Held<'_, 'a> {
    type Target = Shared<'a>;
    fn deref(&self) -> &Shared<'a> {
        self.guard.as_ref().expect("a served lock's guard, held until its drop")
    }
}

impl<'a> std::ops::DerefMut for Held<'_, 'a> {
    fn deref_mut(&mut self) -> &mut Shared<'a> {
        self.guard.as_mut().expect("a served lock's guard, held until its drop")
    }
}

impl Drop for Held<'_, '_> {
    fn drop(&mut self) {
        let held = self.taken.map(|(at, wait)| (at.elapsed().as_nanos() as u64, wait));
        drop(self.guard.take()); // the lock let go before its times are kept, under the timing's own lock
        if let (Some((hold, wait)), Some(timing)) = (held, &self.lock.timing) {
            let kind = match self.class {
                0 => self.kind.to_string(),
                class => format!("{} {}", self.kind, request_class_name(class)),
            };
            let mut timing = timing.lock().unwrap_or_else(|e| e.into_inner());
            let times = timing.entry(kind).or_default();
            times.wait_ns.push(wait);
            times.hold_ns.push(hold);
        }
    }
}

/// Held at compile time: the lock is `Sync`, the vCPU threads sharing it by `&` (Sprint 310).
const _: fn() = || {
    fn the_lock_is_shared_by_threads<T: Sync>() {}
    the_lock_is_shared_by_threads::<GuestLock<'static>>();
};

impl<'a> GuestLock<'a> {
    pub fn new(guest: &'a mut Guest, host: Option<&'a mut HostCompiler>) -> GuestLock<'a> {
        // SAFETY: the guest's own mapping, writable, live while the borrowed guest is, which outlives the lock
        let mapping = unsafe { ConcurrentGuestMemory::from_raw_parts(guest.memory.as_ptr(), guest.memory.len()) };
        let timing = guest.time_runtime_word.then(Default::default);
        let shared = Shared {
            guest,
            host,
            records: Records::default(),
        };
        GuestLock {
            shared: std::sync::Mutex::new(shared),
            mapping,
            timing,
        }
    }

    /// The serves' waits and holds by kind, when the run timed them; empty otherwise.
    pub fn times(&self) -> BTreeMap<String, GuestLockTimes> {
        self.timing
            .as_ref()
            .map(|t| t.lock().unwrap_or_else(|e| e.into_inner()).clone())
            .unwrap_or_default()
    }

    /// The mapping through the view, without the lock, live as long as the guest's borrow.
    pub fn view(&self) -> ConcurrentGuestMemory<'a> {
        self.mapping
    }

    /// The shared state for a served exit of the vCPU whose pages are `pages`: the runtime word asserted held, by the
    /// host or by that vCPU, before the lock is taken (the guest-memory design's choice 6: the word outermost); then
    /// the guest's `served.vcpu` set to `pages`, so the service reads that vCPU's own words (Sprint 313). A lock its
    /// holder left poisoned by a panic is taken as that holder left it, the panic reported where it happened.
    /// The guard is `Held` (Sprint 386), which a timed run times; its kind is "other" until `Held::of` names it.
    pub fn serve(&self, pages: VcpuPages) -> Held<'_, 'a> {
        let mem = self.view();
        assert!(
            crate::monitor_code::runtime_word_held(mem, crate::monitor_code::vcpu_owner(mem, pages.monitor)),
            "a served exit's lock taken without the runtime word"
        );
        let before = self.timing.is_some().then(Instant::now);
        let mut held = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let taken = before.map(|b| {
            let at = Instant::now();
            (at, (at - b).as_nanos() as u64)
        });
        held.guest.served.vcpu = pages;
        Held {
            guard: Some(held),
            lock: self,
            taken,
            kind: "other",
            class: 0,
        }
    }

    /// The shared state outside a served exit, no other thread able to hold the lock (one vCPU, or the threads joined).
    pub fn get_mut(&mut self) -> &mut Shared<'a> {
        self.shared.get_mut().unwrap_or_else(|e| e.into_inner())
    }

    pub fn into_inner(self) -> Shared<'a> {
        self.shared.into_inner().unwrap_or_else(|e| e.into_inner())
    }
}

/// What a run's processes share, out of `Guest.served` (Sprint 362; card 4f1 of
/// `docs/design-a-process-that-starts-another-2026-11-26.md`): `kernel.rs`' objects (named events, pipes, a record per
/// process) and the turn form's link, the supervisor with its children's table or a child's side.
pub struct Kernel {
    pub objects: crate::kernel::Objects,
    pub link: Option<crate::turns::Link>,
}

/// The host design's Change 4 `kernel` lock, "for processes, cross-process names, handles and pipes, one request at a
/// time" (`docs/design-rust-host-2026-10-24.md` 289), beside `GuestLock` (Sprint 362). A leaf: a KERNEL 33 service and
/// the turn take it under the runtime word and the run's lock, in that order (the runtime word, the run's lock, then
/// `kernel`), and nothing holding it waits for a word or the run's lock. `Guest::kernel` holds it by `Arc`, so a service
/// takes it beside its `&mut Guest`. Whether a link is made is kept beside it, for the readers that ask only that (the
/// time slice, the switch's idle), which take no lock: a link is installed once and kept for the run, so `linked` is set
/// once, at the install (`install` under `kernel` at the first spawn, `set_link` for a child before its run), and never
/// cleared; a set-once fact, not a copy of the link that could drift from it. From Sprint 364 (card 4f3) the link is of
/// one of two forms, fixed by the run's vCPU count: the turn form's (`Link::Supervisor`, `Link::Child`) on one vCPU, and
/// the request server's (`Link::Server`, `Link::Client`) on several, where no Machine runs and processes take no
/// turns; `turns` is set beside `linked` for the first form, and the readers of turns (the switch's idle, the time
/// slice, `others_due`, `others_ready`) read it. Beside them, outside the lock, what a process's link thread and its
/// vCPUs' parks reach with no `kernel` held: the first process's side of the server (`first`), and a child's side of
/// the page (`child`), set with its `Client`.
pub struct KernelLock {
    kernel: std::sync::Mutex<Kernel>,
    linked: std::sync::atomic::AtomicBool,
    turns: std::sync::atomic::AtomicBool,
    pub first: crate::cross_process::FirstProcess,
    child: std::sync::OnceLock<crate::cross_process::ChildSide>,
}

impl Default for KernelLock {
    fn default() -> KernelLock {
        KernelLock {
            kernel: std::sync::Mutex::new(Kernel {
                objects: crate::kernel::Objects::new(),
                link: None,
            }),
            linked: std::sync::atomic::AtomicBool::new(false),
            turns: std::sync::atomic::AtomicBool::new(false),
            first: crate::cross_process::FirstProcess::default(),
            child: std::sync::OnceLock::new(),
        }
    }
}

/// `kernel` held: the objects and the link.
pub type KernelGuard<'k> = std::sync::MutexGuard<'k, Kernel>;

impl KernelLock {
    /// `kernel` for the vCPU whose pages are `pages`: the runtime word asserted held, by the host or by that vCPU,
    /// before the lock is taken, in release builds too, as `GuestLock::serve` asserts it (card 4f1's guard). Card
    /// 4f2's request server, which holds no word, takes it by `take_for_request_server`. A lock its holder left
    /// poisoned by a panic is taken as that holder left it.
    pub fn take(&self, mem: ConcurrentGuestMemory<'_>, pages: VcpuPages) -> KernelGuard<'_> {
        assert!(
            crate::monitor_code::runtime_word_held(mem, crate::monitor_code::vcpu_owner(mem, pages.monitor)),
            "the kernel lock taken without a runtime word"
        );
        self.kernel.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `kernel` for the request server's thread (Sprint 363, card 4f2; `cross_process::Server`), which runs no guest
    /// code and holds no guest's word, so it has none to assert: it takes `kernel` alone, and waits for no word and no
    /// run's lock while it holds it (the design's lock order, "In the server: `kernel` alone"). `server` is a value
    /// only that thread makes, so no other taker passes `take`'s assertion this way.
    pub fn take_for_request_server(&self, server: &crate::cross_process::RequestServerThread) -> KernelGuard<'_> {
        let _ = server;
        self.kernel.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether a link is made, of either form: the process is one of several.
    pub fn linked(&self) -> bool {
        self.linked.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Whether the link is the turn form's (Sprint 364): the process takes turns with the others on one vCPU, the
    /// Machine's; false with no link and with the request server's.
    pub fn turns(&self) -> bool {
        self.turns.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Whether the link is the request server's (Sprint 364): the processes run at once, on several vCPUs.
    pub fn served_by_the_request_server(&self) -> bool {
        self.linked() && !self.turns()
    }

    /// The link installed under `kernel`, `held` this lock's guard (the first process's, at its first spawn): the link
    /// in, then `turns` for the turn form's and `linked` stored true beside it, never cleared.
    pub fn install(&self, held: &mut KernelGuard<'_>, link: crate::turns::Link) {
        let turns = matches!(link, crate::turns::Link::Supervisor(_) | crate::turns::Link::Child(_));
        held.link = Some(link);
        self.turns.store(turns, std::sync::atomic::Ordering::Release);
        self.linked.store(true, std::sync::atomic::Ordering::Release);
    }

    /// The link made before the run, no other thread able to hold the lock (a child's, at its start); a `Client`'s side
    /// of the page mapped and kept beside the lock.
    pub fn set_link(&mut self, link: crate::turns::Link) -> Result<(), String> {
        if let crate::turns::Link::Client(c) = &link {
            let side = c.side()?;
            self.child = std::sync::OnceLock::from(side);
        }
        *self.turns.get_mut() = matches!(link, crate::turns::Link::Supervisor(_) | crate::turns::Link::Child(_));
        self.kernel.get_mut().unwrap_or_else(|e| e.into_inner()).link = Some(link);
        *self.linked.get_mut() = true;
        Ok(())
    }

    /// This process's wake count, which its link thread applies (Sprint 364): a child's on the page, else the first
    /// process's in-process one.
    pub fn wakes(&self) -> u64 {
        match self.child.get() {
            Some(side) => side.wakes(),
            None => self.first.wakes().now(),
        }
    }

    /// Waits until this process's wake count moves from `seen`, `timeout` at most.
    pub fn wait_for_wakes_past(&self, seen: u64, timeout: Duration) {
        match self.child.get() {
            Some(side) => side.wait_past(seen, timeout),
            None => {
                self.first.wakes().wait_past(seen, timeout);
            }
        }
    }

    /// This process's wake count raised by itself, at its run's end, so its link thread ends at once.
    pub fn raise_own_wakes(&self) {
        match self.child.get() {
            Some(side) => side.raise(),
            None => self.first.wakes().raise(),
        }
    }

    /// This process's park post (Sprint 364; the design's "The deadlock rule"): every vCPU parked with no blocked
    /// thread holding a deadline (`true`), or one taking a thread again (`false`), for the request server's verdict.
    pub fn post_parked(&self, parked: bool) {
        match self.child.get() {
            Some(side) => side.post_parked(parked),
            None => self.first.post_parked(parked),
        }
    }

    /// The request server ended, at the run's end, by any path out of it (Sprint 364; the design's "The stop", the
    /// user's Decision of 2026-10-18): taken out of the link under `kernel`, which no other thread holds once the run's
    /// vCPUs have ended but the server's own, then ended with `kernel` let go, its thread joined and every child stopped
    /// and waited for, one waiting on a slot the server never answered among them. The server holds this lock by `Arc`
    /// and sits in its link, so its `Drop` would not run with the guest's; this ends it. No runtime word is asserted:
    /// the run's vCPUs are gone.
    pub fn end_request_server(&self) {
        let server = {
            let mut held = self.kernel.lock().unwrap_or_else(|e| e.into_inner());
            match held.link.take() {
                Some(crate::turns::Link::Server(s)) => Some(s),
                other => {
                    held.link = other;
                    None
                }
            }
        };
        if let Some(mut server) = server {
            server.end();
        }
    }
}

/// The process's turn ends (Sprint 197: `VM.steps` yields "idle" or "slice", vm_backend 5066, 5082): the machine runs
/// the others until this process's turn comes back; a pending wake readies its blocked threads, and on the instruction
/// clock it is caught up to the machine's (`_catch_up`). Err: the run stops (a deadlock, a child's stop). The wait holds
/// neither the lock nor the word (the guest-memory design's choice 6; Sprints 294 and 311): the lock's guard let go,
/// then the word's, releasing it if the host took it; after, the word taken again, then the lock, and both guards
/// handed back (Sprint 338: a guard that took nothing, the vCPU's guest holding the word, is kept across the wait, as
/// the hold was). `kernel`, the link and the objects, is taken under the word and the lock before they are let go, held
/// across the hand-over, which serves the children's requests from it, and let go before the word is taken again
/// (Sprint 362): nothing holding it waits for a word or the run's lock.
fn turn<'l, 'a>(
    lock: &'l GuestLock<'a>,
    held: Held<'l, 'a>,
    message: crate::turns::Message,
    word: RuntimeWordGuard<'a>,
    outside: &mut u64,
) -> (Held<'l, 'a>, RuntimeWordGuard<'a>, Result<(), String>) {
    use crate::turns::{Back, Link};
    let mut state = crate::threads::turn_state(held.guest);
    state.clock = crate::threads::counter_now(held.guest);
    let pages = held.guest.served.vcpu;
    let kernel = std::sync::Arc::clone(&held.guest.kernel);
    let mut shared = kernel.take(lock.view(), pages);
    drop(held);
    let kept = if word.took {
        drop(word); // the host's take let go for the wait
        None
    } else {
        Some(word)
    };
    assert!(lock.shared.try_lock().is_ok(), "a turn's wait with the run's lock held");
    let Kernel { objects, link } = &mut *shared;
    let back = match link {
        Some(Link::Supervisor(s)) => s.hand_over(objects, state).map(|back| match back {
            Back::Run { wake, machine } | Back::Timed { wake, machine } => (wake, machine, 1 + s.children.len()),
        }),
        Some(Link::Child(c)) => {
            let (wake, machine) = c.yield_turn(message, state);
            Ok((wake, machine, 2))
        }
        // the request server's form takes no turns (Sprint 364): `turns()` is false there, and no caller comes here
        Some(Link::Server(_) | Link::Client(_)) | None => Ok((false, 0, 1)),
    };
    drop(shared); // `kernel` let go before the word is taken again
    let word = kept.unwrap_or_else(|| take_word_unchecked(lock.view(), pages.monitor, outside));
    let mut held = lock.serve(pages).of("turn back", 0);
    let handed = back.map(|(wake, machine, processes)| {
        if wake {
            crate::host_request::wake_blocked(held.guest);
        }
        crate::threads::catch_up(held.guest, machine, processes);
    });
    (held, word, handed)
}

pub fn run_compiling(
    guest: &mut Guest,
    loaded: &Loaded,
    vm: &Vm,
    limit: Option<Duration>,
    max_steps: u64,
    host: &mut HostCompiler,
) -> Result<Outcome, HvError> {
    run(guest, loaded, vm, limit, max_steps, Some(host))
}

/// The run on `guest.start.vcpus` vCPUs, each on a thread of its own inside a scope (Sprint 326 for one, Sprint 327
/// for several; the run-loop design's "The threads"): each thread makes its vCPU on `vm`, where it stays (`Vcpu` is
/// neither `Send` nor `Sync`), and runs it (`run_on_vcpu`). vCPU 0 starts at the program's entry; vCPU `k` from 1 on
/// its own pages and root table (`Guest::private_chain`, Sprint 315) with no thread, taking one when one is ready. The
/// first vCPU to stop gives the run its stop and stops the others (`RunStop`). With a `limit`, one more thread stops
/// the run when the limit passes, as `hv_vcpus_exit` from w2m-vm's GUEST_SECONDS or GAME_SECONDS did (Sprint 197); it
/// waits on a channel the run closes when its vCPUs end, so no stop outlives the run to reach a later vCPU given the
/// same id. The set-up before the threads, and the outcome gathered after, are the run's alone.
fn run(
    guest: &mut Guest,
    loaded: &Loaded,
    vm: &Vm,
    limit: Option<Duration>,
    max_steps: u64,
    mut host: Option<&mut HostCompiler>,
) -> Result<Outcome, HvError> {
    let md = VcpuPages::FIRST.monitor; // vCPU 0's monitor data, which the diagnostics of a one-vCPU run read
    let first = Thread {
        // the start's thread id, a child's from the Machine (`_first_tid`, vm_backend 2497; Sprint 206: it was 4)
        tid: guest.start.tid,
        index: 0,
        teb: PROCESS_VA + TEB_OFF,
        stack: guest.served.process.stack,
        exit_code: STILL_ACTIVE,
        parent: 0,
        start: loaded.entry,
        created_suspended: false,
    };
    let mut out = Outcome::empty();
    // the instruction clock on one vCPU only, refused by name for every caller before any thread or vCPU (Sprint 365;
    // reviewer-4's thirty-third review, Low 1: until then only `w2m-vm` refused it)
    if let Err(why) = instruction_clock_allowed(guest.start.vcpus, guest.start.instruction_clock.is_some()) {
        out.stop = Stop::Exit(why);
        return Ok(out);
    }
    if let Err(why) = add_thread(guest, first) {
        out.stop = Stop::Exit(format!("the first thread's entry: {why}")); // a guest run before
        return Ok(out);
    }
    let vcpus = u64::from(guest.start.vcpus.max(1));
    // each vCPU's root table and pages: vCPU 0's the layout's, each other's its private chain (Sprint 315)
    let mut chains = vec![(guest.ttbr, VcpuPages::FIRST)];
    for k in 1..vcpus {
        match guest.private_chain(k) {
            Ok(chain) => chains.push(chain),
            Err(why) => {
                out.stop = Stop::Exit(format!("vCPU {k}'s pages: {why}"));
                return Ok(out);
            }
        }
    }
    {
        // `_set_budget`: one thread, the run's limit; a child of the machine's turns shares the vCPU from its first
        // instruction (Sprint 197); a child of the request server's form runs on its own (Sprint 364)
        let budget = if guest.kernel.turns() {
            max_steps.min(guest_runtime::layout::TIME_SLICE)
        } else {
            max_steps
        };
        let mem = guest.memory_view();
        mem.write_u64(VM_COMPILER + VMC_ENABLED, 1);
        for (k, (_, pages)) in chains.iter().enumerate() {
            let md = pages.monitor;
            mem.write_u64(md + 8, budget);
            mem.write_u32(md + MXCSR_OFF, 0x1F80);
            // the vCPU's owner, its index + 1, which its takes of the word and its claims of threads write (Sprint
            // 316's Observation 2: a private chain copies vCPU 0's page, and with it owner 1)
            mem.write_u64(md + LOCK_OWNER, u64::from(owner_of(k as u64)));
            mem.write(md + FCW_OFF, &0x27Fu16.to_le_bytes());
        }
        // each vCPU past the first starts with no thread, counted in the run table's `waiting` until `threads::take`
        // gives it one, as a parked vCPU is (Sprint 319)
        mem.write_u64(
            RUN_TABLE + crate::threads::RT_WAITING,
            mem.read_u64(RUN_TABLE + crate::threads::RT_WAITING) + (vcpus - 1),
        );
    }
    // the Load facts the loop reads outside a service, copied before it, as each vCPU thread keeps its own (the run-loop
    // design's "How the threads share `Guest`"; Sprint 324)
    let facts = LoadFacts {
        dispatch_va: guest.code.dispatch_va,
        miss_va: guest.code.miss_va,
        time_runtime_word: guest.time_runtime_word,
        drain_runtime_word: guest.time_runtime_word && guest.drain_runtime_word,
        compiling: host.is_some(),
        host_function: function_range(&guest.symbols, "w2m_host"),
    };
    // where vCPU 0 starts: as runtime.Runtime, RSP % 16 == 8; the program's entry in X17; the runtime's entry
    let entry = Entry {
        stack: loaded.stack_top - 0x100 - 8,
        program: loaded.entry,
        runtime: guest.entry_va,
    };
    let sched = std::sync::Arc::clone(&guest.sched);
    // the processes of a run on several vCPUs (Sprint 364; card 4f3): this process's link thread applies the wakes
    // another process sends, from the run's start in the first process (its request server starts at its first spawn)
    // and in a child of the server's form; and the request server ends at the run's end by any path out of it, so no
    // child is left past the run (the user's Decision of 2026-10-18)
    let kernel = std::sync::Arc::clone(&guest.kernel);
    let applies_wakes = guest.start.vcpus > 1 || kernel.served_by_the_request_server();
    let _server_ends = EndRequestServerAtEnd(&kernel);
    let link_ended = std::sync::atomic::AtomicBool::new(false);
    // the run's shared state behind one lock (Sprints 310 and 311), which each vCPU's loop holds by `&` alone (Sprint
    // 324); the vCPUs' threads end inside the scope, before the lock gives the borrows back
    let lock = GuestLock::new(&mut *guest, host.as_deref_mut());
    let stopping = RunStop::default();
    let (ended, end) = std::sync::mpsc::channel::<()>();
    let ran: Vec<Result<Outcome, HvError>> = std::thread::scope(|scope| {
        let link = applies_wakes.then(|| {
            let (lock, kernel, stopping, sched, ended) = (&lock, &*kernel, &stopping, &sched, &link_ended);
            scope.spawn(move || apply_wakes(lock, kernel, stopping, sched, ended))
        });
        let threads: Vec<_> = chains
            .iter()
            .enumerate()
            .map(|(k, &(ttbr, pages))| {
                let place = Place {
                    k: k as u64,
                    vcpus,
                    pages,
                    stopping: &stopping,
                    sched: &sched,
                };
                let lock = &lock;
                scope.spawn(move || run_on_vcpu(lock, vm, ttbr, (k == 0).then_some(entry), place, max_steps, facts))
            })
            .collect();
        if let Some(limit) = limit {
            let (stopping, sched) = (&stopping, &sched);
            scope.spawn(move || {
                if end.recv_timeout(limit) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                    stopping.stop(Stop::TimeLimit, None, sched);
                }
            });
        }
        // the timing area drained every `DRAIN_PERIOD` as well as at exits (Sprint 386): the game runs stretches of
        // takings with no exit on any vCPU, past the area's entries; ends when the vCPUs' threads have
        let (drain_ends, drain_end) = std::sync::mpsc::channel::<()>();
        let drain = facts.drain_runtime_word.then(|| {
            let (lock, stopping) = (&lock, &stopping);
            scope.spawn(move || drain_every_period(lock, stopping, drain_end))
        });
        let ran = threads
            .into_iter()
            .map(|t| t.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
            .collect();
        drop(drain_ends); // the drain leaves
        if let Some(drain) = drain {
            drain.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        }
        drop(ended); // the timer leaves
        // the link thread leaves: its flag, then its wake count raised so its wait ends at once
        if let Some(link) = link {
            link_ended.store(true, std::sync::atomic::Ordering::Release);
            kernel.raise_own_wakes();
            link.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        }
        ran
    });
    for mine in ran {
        out.add_vcpu(mine?);
    }
    (out.stop, out.stopped_on) = stopping
        .first()
        .unwrap_or_else(|| (Stop::Exit("the run's vCPUs ended with no stop".into()), None));
    // the records into the outcome, the borrows given back (Sprint 311); the run's lock's times first (Sprint 386)
    out.guest_lock = lock.times();
    let records = lock.into_inner().records;
    let drained = records.word;
    out.bridged = records.bridged;
    out.blocks = records.blocks;
    out.translations = records.translations;
    out.created = records.created;
    out.thread_requests = records.thread_requests;
    out.handovers = records.handovers;
    out.vm_compile_starts = records.vm_compile_starts;
    out.instructions_at = records.instructions_at;
    // the stop's own row, then the file whole (Sprint 206)
    if let Some(l) = &mut guest.exit_ledger {
        let view = crate::guest::memory_view(&guest.memory);
        let warp = view.read_u64(RUN_TABLE + crate::process::CLOCK_WARP);
        // the ledger's process area as a slice, as at each exit (census D7)
        let _ = l.resume(view.read_u64(md), warp, process_below_trace(guest.memory.as_slice()));
        let _ = l.flush();
        // the blocks both compilers made (Sprint 207)
        let mut blocks: Vec<(u64, u64)> = out.translations.iter().map(|t| (t.start, t.end)).collect();
        if let Some(h) = host.as_deref() {
            blocks.extend(h.translations.iter().copied());
        }
        let _ = l.blocks(&blocks);
    }
    let mem = guest.memory_view();
    for (i, name) in VMC_COUNT_NAMES.iter().enumerate() {
        out.counts
            .insert(name, mem.read_u64(VM_COMPILER + VMC_COUNTS + 8 * i as u64));
    }
    out.compile_ticks = crate::monitor_code::CompileTicks::read(|slot| mem.read_u64(VM_COMPILER + slot));
    // every vCPU's count of instructions run, each in its own monitor data (Sprint 327)
    out.executed = chains.iter().map(|(_, pages)| mem.read_u64(pages.monitor)).sum();
    if guest.time_runtime_word {
        out.runtime_word = read_runtime_word(guest.memory_view()); // Sprint 164: read once, at the stop
        // the takings drained at exits before the area's last (Sprint 386), in their order
        let w = &mut out.runtime_word;
        w.counted += drained.counted;
        w.lost += drained.lost;
        w.takings.splice(0..0, drained.takings);
        out.locks = read_locks(guest.memory_view()); // Sprint 358: the leaf locks', with it
    }
    Ok(out)
}

/// Where vCPU 0 starts: the guest's stack pointer, the program's entry (X17) and the runtime's entry (the PC).
#[derive(Clone, Copy)]
struct Entry {
    stack: u64,
    program: u64,
    runtime: u64,
}

/// The kick (Sprint 330; the run-loop design's 4c3b3, the Python host's Sprint 119): SuspendThread of a thread that the
/// vCPU whose owner is `owner` runs waits until that vCPU puts it down. The requesting guest holds the runtime word at
/// its `hvc #8`: it is let go, so the stopped vCPU can take it to switch; that vCPU is stopped through its handle and,
/// with the run going on, comes back through its turn's start, which ends the suspended thread's slice, and its switch
/// puts the thread down, clearing the run entry's `vcpu` word at `entry`. The wait holds neither the word nor the lock,
/// and ends when the word names another vCPU or none, when that vCPU is out of guest code, or when the run stops; then
/// the word is taken back for the guest, which goes on holding it as before its request. Out of guest code is enough
/// (reviewer-3's Medium 1 at 330): SuspendThread needs only that the thread runs no more guest instructions, and a vCPU
/// in a host service, its own kick's wait among them, runs none; its cancel stays pending, so its next `hv_vcpu_run`
/// returns at once and its turn's start ends the suspended thread's slice. Waiting on the word alone, two vCPUs whose
/// threads suspend each other at once each waited in its own service for the other for ever.
/// The request's `answer` is written again into the requesting vCPU's own transport page once the word is the guest's:
/// `w2m_host` reads `t->result` after its `hvc #8`, and when one page served every vCPU another vCPU's guest could make
/// its own request there while the word was out (reviewer-3's Low 1 at 330). From Sprint 387 the page is this vCPU's
/// own (`place.pages.transport`), which no other vCPU writes, so the rewrite leaves the serve's answer as it was; card
/// 12 of `docs/design-host-requests-off-the-runtime-word-2026-11-26.md` removes it. `k32_SuspendThread` reads nothing
/// else across the request but its own thread's suspend count.
fn kick_and_wait(lock: &GuestLock<'_>, place: Place<'_>, owner: u32, entry: u64, answer: u64) {
    let mem = lock.view();
    let own = owner_of(place.k);
    let released = crate::monitor_code::release_guests_word(mem, own);
    if place.stopping.kick(owner) {
        while mem.read_u64(entry + crate::threads::E_VCPU) == u64::from(owner)
            && place.stopping.in_guest(owner)
            && !place.stopping.stopped()
        {
            std::thread::yield_now();
        }
    }
    if released && crate::monitor_code::take_word_for_guest(mem, own, &|| place.stopping.stopped()) {
        mem.write_u64(place.pages.transport + 56, answer);
    }
}

/// vCPU `k`'s owner, its index + 1: the `LOCK_OWNER` its set-up writes, which its guest's takes of the runtime word and
/// claims of threads write, and the hold its thread's end lets go (Sprint 329: one function, so the two cannot drift;
/// `two_vcpus_end_each_guest_as_one_does` reads vCPU 1's as 2).
fn owner_of(k: u64) -> u32 {
    k as u32 + 1
}

/// One vCPU of the run (Sprint 327): its index, the run's count of vCPUs, its pages, and what the vCPUs share outside
/// the lock: the run's stop and the scheduler's condition a vCPU with no thread parks on.
#[derive(Clone, Copy)]
struct Place<'r> {
    k: u64,
    vcpus: u64,
    pages: VcpuPages,
    stopping: &'r RunStop,
    sched: &'r crate::threads::Sched,
}

/// The run's stop on several vCPUs (Sprint 327; the run-loop design's "The stop"): the first vCPU to stop records its
/// `Stop`, which is the run's, sets the flag, stops every vCPU through its handle and notifies the scheduler, so a
/// running vCPU leaves its run cancelled and a parked one wakes; each finds the flag and ends recording nothing.
#[derive(Default)]
struct RunStop {
    stopped: std::sync::atomic::AtomicBool,
    /// the run's stop and the own pages of the vCPU that made it, None for a stop no vCPU made (Sprint 368)
    first: std::sync::Mutex<Option<(Stop, Option<crate::VcpuPages>)>>,
    /// each vCPU's handle by its owner (`owner_of`), for the stop and the kick (Sprint 330)
    handles: std::sync::Mutex<Vec<(u32, hypervisor::VcpuHandle)>>,
    /// whether each vCPU, by its index, is running guest code, set around `hv_vcpu_run` (Sprint 330; reviewer-3's
    /// Medium 1 at 330): a vCPU outside guest code runs no thread's instructions, which is all SuspendThread needs
    in_guest: [std::sync::atomic::AtomicBool; guest_runtime::layout::MAX_VCPUS as usize],
}

impl RunStop {
    fn stopped(&self) -> bool {
        self.stopped.load(std::sync::atomic::Ordering::Acquire)
    }

    /// A vCPU made, its owner `owner`: its handle kept for the stop and the kick, and stopped at once if the run stopped
    /// before it was made.
    fn add(&self, owner: u32, handle: hypervisor::VcpuHandle) {
        self.handles
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((owner, handle));
        if self.stopped() {
            let _ = handle.stop();
        }
    }

    /// vCPU `k` entering guest code (`true`) or back in the host (`false`), around its `hv_vcpu_run`.
    fn set_in_guest(&self, k: u64, running: bool) {
        self.in_guest[k as usize].store(running, std::sync::atomic::Ordering::SeqCst);
    }

    /// Every vCPU but `own`'s out of guest code for a locked model step (Sprint 331; the run-loop design's precondition
    /// 8): each cancelled through its handle, then a wait until none is in guest code or the run stops, since
    /// `hv_vcpus_exit` only asks a running vCPU. A vCPU not running when cancelled returns from its next `hv_vcpu_run`
    /// "immediately without entering the guest" (`hv_vcpu.h` 377-378), and its way back in is its turn's start, which
    /// waits on the runtime word the step holds; so no vCPU runs guest code until the step's store is done.
    fn stop_others(&self, own: u32) {
        let others: Vec<u32> = {
            let handles = self.handles.lock().unwrap_or_else(|e| e.into_inner());
            for (owner, handle) in handles.iter() {
                if *owner != own {
                    let _ = handle.stop();
                }
            }
            handles.iter().map(|(o, _)| *o).filter(|o| *o != own).collect()
        };
        for owner in others {
            while self.in_guest(owner) && !self.stopped() {
                std::thread::yield_now();
            }
        }
    }

    /// Whether the vCPU whose owner is `owner` is running guest code now.
    fn in_guest(&self, owner: u32) -> bool {
        self.in_guest[(owner - 1) as usize].load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The vCPU whose owner is `owner` stopped through its handle, the run going on (Sprint 330, the kick): it leaves its
    /// run cancelled, and with the run's flag not set goes on through the host. False when no vCPU has that owner.
    fn kick(&self, owner: u32) -> bool {
        let handles = self.handles.lock().unwrap_or_else(|e| e.into_inner());
        let Some((_, handle)) = handles.iter().find(|(o, _)| *o == owner) else {
            return false;
        };
        let _ = handle.stop();
        true
    }

    /// `stop` the run's, unless another vCPU's came first; then every vCPU stopped. `on` is the own pages of the vCPU
    /// that stopped, kept with the stop (Sprint 368), None for a stop no vCPU made.
    fn stop(&self, stop: Stop, on: Option<crate::VcpuPages>, sched: &crate::threads::Sched) {
        self.first
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert((stop, on));
        self.halt(sched);
    }

    /// Every vCPU stopped, the flag set first so a vCPU cancelled by it finds it: at a stop, and when a vCPU's thread
    /// ends by an error or a panic, which would leave the others running.
    fn halt(&self, sched: &crate::threads::Sched) {
        self.stopped.store(true, std::sync::atomic::Ordering::Release);
        for (_, handle) in self.handles.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            let _ = handle.stop();
        }
        sched.notify();
    }

    fn first(&self) -> Option<(Stop, Option<crate::VcpuPages>)> {
        self.first.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

/// When a vCPU's thread ends, by its stop, an error or a panic (Sprint 327): the run halted, then the vCPU's guest's
/// hold of the runtime word let go (`release_guests_word`), as that guest never runs again. Both on every path out
/// of the thread (Sprint 329; reviewer-3's Medium 1 at 329: the release ran on the `Ok` path only, and a peer waiting in
/// a take for a word an erring vCPU's guest held spun for ever). The halt's flag is stored before the word is let go,
/// so a take that then gets the word finds the stop (`take_word`).
struct HaltAtEnd<'r> {
    stopping: &'r RunStop,
    sched: &'r crate::threads::Sched,
    mem: ConcurrentGuestMemory<'r>,
    /// the vCPU's owner, its index + 1
    own: u32,
}

impl Drop for HaltAtEnd<'_> {
    fn drop(&mut self) {
        self.stopping.halt(self.sched);
        crate::monitor_code::release_guests_word(self.mem, self.own);
    }
}

/// The request server ended when `run` leaves, by its return, a `?` or a panic (Sprint 364): every child stopped and
/// waited for, one waiting on a slot the server never answered among them (`KernelLock::end_request_server`).
struct EndRequestServerAtEnd<'k>(&'k KernelLock);

impl Drop for EndRequestServerAtEnd<'_> {
    fn drop(&mut self) {
        self.0.end_request_server();
    }
}

/// This process's link thread (Sprint 364; card 4f3 of `docs/design-a-process-that-starts-another-2026-11-26.md`,
/// "Which lock or request each crossing takes"): it waits on the process's wake count (`KernelLock::wakes`, a child's
/// on the request page, the first process's in-process), and when it rises takes the process's runtime word, the host's
/// take, then the run's lock, and applies the wake (`threads::wake_from_another_process`). It takes no `kernel`, chooses
/// no turn and runs no other process. The word closes the window between a wait's check and its park: a guest checks
/// the host's answer and blocks inside one holding of its word, so the wake lands before the check or after the block,
/// and a thread past its check and not yet parked takes the woken mark and retries. In the first process it also hands
/// the request server's stop, which raises its wake count, to the run's `RunStop`, as a time limit stops it (the
/// design's "The stop"). It ends at the run's stop, or when `ended` is set at the vCPUs' end, looking every 100 ms.
fn apply_wakes(
    lock: &GuestLock<'_>,
    kernel: &KernelLock,
    stopping: &RunStop,
    sched: &crate::threads::Sched,
    ended: &std::sync::atomic::AtomicBool,
) {
    const LOOK_EVERY: Duration = Duration::from_millis(100);
    let mem = lock.view();
    let mut applied = kernel.wakes();
    loop {
        let seen = kernel.wakes();
        if ended.load(std::sync::atomic::Ordering::Acquire) || stopping.stopped() {
            return;
        }
        if let Some(why) = kernel.first.stop() {
            stopping.stop(Stop::Handover { pc: 0, why }, None, sched);
            return;
        }
        if seen != applied {
            // the host's take of the word, waiting while a vCPU's guest holds it, given up at the run's stop
            if !crate::monitor_code::take_word_for_guest(mem, crate::monitor_code::HOST_OWNER, &|| stopping.stopped()) {
                return;
            }
            let word = RuntimeWordGuard { mem, took: true };
            {
                let mut held = lock.serve(VcpuPages::FIRST).of("another process's wake", 0);
                crate::threads::wake_from_another_process(held.guest);
            }
            drop(word); // the lock let go first, the word outermost
            applied = seen;
        }
        kernel.wait_for_wakes_past(seen, LOOK_EVERY);
    }
}

/// One vCPU's thread (Sprint 327): its vCPU made here, where it stays; its registers set, vCPU 0's at the program's
/// entry, another's with no thread; its loop run; its stop, if it is the run's, given to the run; at its end, by any
/// path, the run halted and its guest's hold of the runtime word let go (`HaltAtEnd`).
fn run_on_vcpu(
    lock: &GuestLock<'_>,
    vm: &Vm,
    ttbr: u64,
    entry: Option<Entry>,
    place: Place<'_>,
    max_steps: u64,
    facts: LoadFacts,
) -> Result<Outcome, HvError> {
    let _halt = HaltAtEnd {
        stopping: place.stopping,
        sched: place.sched,
        mem: lock.view(),
        own: owner_of(place.k),
    };
    let vcpu = Vcpu::new(vm)?;
    place.stopping.add(owner_of(place.k), vcpu.handle());
    set_system_registers(&vcpu, ttbr)?;
    vcpu.set_reg(Reg::Fpcr, fpcr_for(0x1F80))?;
    for r in 0..31u8 {
        vcpu.set_reg(Reg::X(r), 0)?;
    }
    vcpu.set_reg(Reg::X(REG_UNDEFINED_FLAGS), 0x3F)?;
    vcpu.set_reg(Reg::X(28), MONITOR_VA + MONITOR_DATA)?;
    vcpu.set_reg(Reg::Cpsr, CPSR_EL1H)?;
    if let Some(entry) = entry {
        vcpu.set_reg(Reg::X(4), entry.stack)?;
        vcpu.set_reg(Reg::X(17), entry.program)?;
        vcpu.set_reg(Reg::Pc, entry.runtime)?;
    }
    let mut mine = Outcome::empty();
    let stop = vcpu_loop(lock, &vcpu, place, max_steps, facts, &mut mine)?;
    if let Some(stop) = stop {
        place.stopping.stop(stop, Some(place.pages), place.sched);
    }
    Ok(mine)
}

/// How a vCPU with no thread came out of `take_a_thread` (Sprint 327).
enum Taken {
    /// a thread loaded, its registers set, the vCPU to go on at the dispatcher
    Thread,
    /// the run stopped: the vCPU ends, recording nothing
    Ended,
    /// the run's stop, from this vCPU
    Stopped(Stop),
}

/// A vCPU with no thread takes one (Sprint 327; the run-loop design's "A vCPU with no thread", the Python host's
/// Sprints 118 to 121): under the word and the lock, expired waits made ready and `threads::take` asked for a ready
/// thread no other vCPU holds; with one, its registers and vectors loaded and the vCPU on at the dispatcher; with none,
/// the vCPU parks on the scheduler, holding neither the word nor the lock, until a change, the earliest blocked
/// thread's deadline, or a deadlock of every vCPU, which stops the run as one vCPU's does (`threads::DEADLOCK`).
fn take_a_thread(
    lock: &GuestLock<'_>,
    vcpu: &Vcpu<'_>,
    place: Place<'_>,
    dispatch_va: u64,
    out: &mut Outcome,
) -> Result<Taken, HvError> {
    let md = place.pages.monitor;
    loop {
        if place.stopping.stopped() {
            return Ok(Taken::Ended);
        }
        // read before the take, so a thread readied after it moves the count and the park returns at once
        let seen = place.sched.changes();
        let Some(word) = take_word(lock.view(), md, &mut out.served_outside_word, place.stopping) else {
            return Ok(Taken::Ended);
        };
        let (taken, deadline) = {
            let mut held = lock.serve(place.pages).of("a thread taken", 0);
            crate::threads::wake_expired(held.guest);
            let mut x = [0u64; 31];
            let taken = crate::threads::take(held.guest, &mut x).map(|t| t.map(|(_, vslot)| (vslot, x)));
            // the taking vCPU's slice (`_set_budget`), as a thread's creation sets the creating vCPU's: each vCPU past
            // the first starts with the run's whole limit, so a thread it took ran to that limit with no slice's end,
            // and one suspended from another vCPU was never put down (Sprint 351: running_thread_context on two
            // vCPUs read the limit 20,000,000,000 on vCPU index 1 at the kick's turn start, and the suspender waited
            // to the run's time limit)
            if matches!(taken, Ok(Some(_))) {
                crate::threads::set_budget(held.guest);
            }
            (taken, crate::threads::park_deadline(held.guest))
        };
        drop(word); // let go before the thread's load or the park, which holds neither the word nor the lock
        match taken {
            Err(why) => return Ok(Taken::Stopped(Stop::Handover { pc: dispatch_va, why })),
            Ok(Some((vslot, x))) => {
                load_vectors(vcpu, lock.view(), vslot)?;
                for (r, v) in x.iter().enumerate() {
                    vcpu.set_reg(Reg::X(r as u8), *v)?;
                }
                vcpu.set_reg(Reg::Pc, dispatch_va)?;
                vcpu.set_reg(Reg::Cpsr, CPSR_EL1H)?;
                return Ok(Taken::Thread);
            }
            Ok(None) => {
                if place.sched.park(seen, deadline, place.vcpus) == crate::threads::Woken::Deadlock {
                    let why = crate::threads::DEADLOCK.into();
                    return Ok(Taken::Stopped(Stop::Handover { pc: dispatch_va, why }));
                }
            }
        }
    }
}

/// What the run loop reads of the loaded guest outside a service, copied before it (the run-loop design's "How the
/// threads share `Guest`"; Sprint 324): fixed for the run, so each vCPU thread keeps its own.
#[derive(Clone, Copy)]
struct LoadFacts {
    dispatch_va: u64,
    miss_va: u64,
    time_runtime_word: bool,
    drain_runtime_word: bool,
    compiling: bool,
    /// `w2m_host`'s code in the runtime image, [its symbol, the next symbol), for a timed request's call site (Sprint
    /// 386): an `hvc #8` there is `w2m_host`'s own, called, its site the return address; elsewhere a caller's that
    /// inlined it, its site the `hvc`
    host_function: Option<(u64, u64)>,
}

/// `name`'s code in `symbols`, from its address to the next symbol's above it.
fn function_range(symbols: &BTreeMap<String, u64>, name: &str) -> Option<(u64, u64)> {
    let start = *symbols.get(name)?;
    let end = symbols.values().copied().filter(|a| *a > start).min()?;
    Some((start, end))
}

/// One vCPU's run loop, to the run's stop (Sprint 324; reviewer-3's Low 1 at 324): it holds the run's lock by `&`, as
/// each vCPU thread will, so the run's shared state is reached only through `GuestLock::serve`, under the runtime word;
/// `GuestLock::get_mut`, which needs `&mut`, does not compile here or in anything the loop hands the lock to (E0596).
/// None when another vCPU's stop ended the run first (Sprint 327): a cancel, a park's wake or a turn's start finds
/// the run's flag set, and the vCPU ends recording nothing.
fn vcpu_loop(
    lock: &GuestLock<'_>,
    vcpu: &Vcpu<'_>,
    place: Place<'_>,
    max_steps: u64,
    facts: LoadFacts,
    out: &mut Outcome,
) -> Result<Option<Stop>, HvError> {
    let LoadFacts {
        dispatch_va,
        miss_va,
        time_runtime_word,
        drain_runtime_word,
        compiling,
        host_function,
    } = facts;
    let pages = place.pages;
    let md = pages.monitor;
    // a vCPU past the first starts with no thread and takes one (Sprint 327)
    if place.k > 0 {
        match take_a_thread(lock, vcpu, place, dispatch_va, out)? {
            Taken::Thread => {}
            Taken::Ended => return Ok(None),
            Taken::Stopped(stop) => return Ok(Some(stop)),
        }
    }
    let runtime = MONITOR_VA + RUNTIME_IMAGE..MONITOR_VA + RUNTIME_IMAGE + RUNTIME_IMAGE_SIZE;
    let mut marked = None::<Instant>;
    let mut kind = String::new(); // the last exit's kind, whose service `marked` times
    let mut judge_ns = 0u64; // the whole-block judge's part of that service
    // what the flush stub's nested runs inside a split saw, folded into the outcome at each turn (Sprint 305)
    let counts = FlushCounts::default();
    let stop = loop {
        let flushed = counts.flushes.take();
        out.flushes += flushed;
        if flushed > 0 {
            *out.exits.entry(HVC_TLB_FLUSHED as u16).or_default() += flushed;
        }
        let synced = counts.syncs.take();
        if synced > 0 {
            *out.exits
                .entry(crate::monitor_code::HVC_CODE_SYNCED as u16)
                .or_default() += synced;
        }
        // a cancel that came while a split's flush ran, reported once the split was done (Sprint 305); another vCPU's
        // stop, or the run's, found at the turn's start (Sprint 327)
        if place.stopping.stopped() {
            return Ok(None);
        }
        // a cancel that came while a split's flush ran and is not the run's stop, found above, is a kick, which this
        // turn's start serves (Sprint 330: the time limit stops the run through `RunStop`, setting the flag first)
        counts.cancelled.take();
        // `_before_run` (5129-5141): one vCPU, no other process: the slice's end (`_slice_until`), the VM may switch
        // threads itself; x23 the budget left, outside the runtime's C and the flush stub
        let pc = vcpu.reg(Reg::Pc)?;
        {
            // the turn's start reads the threads and the link, which another vCPU's services change, under the word and
            // the lock (the design's first form; Sprint 324), and is timed against an exit's service
            let started = Instant::now();
            let mem = lock.view();
            let Some(word) = take_word(mem, md, &mut out.served_outside_word, place.stopping) else {
                return Ok(None);
            };
            let held = lock.serve(pages).of("turn start", 0);
            let guest = &*held.guest;
            let slice_until = slice_until(guest);
            let (count, limit) = (mem.read_u64(md), mem.read_u64(md + 8));
            mem.write_u64(md + SLICE_UNTIL, slice_until);
            mem.write_u64(md + RUN_END, max_steps);
            // the VM switches threads itself unless another process is due (Sprint 197); the link read under `kernel`,
            // a leaf under the word and the lock (Sprint 362); never in the request server's form (Sprint 364)
            let others_due = guest.kernel.turns() && {
                let kernel = guest.kernel.take(mem, pages);
                kernel
                    .link
                    .as_ref()
                    .is_some_and(|l| l.others_due(crate::threads::counter_now(guest)))
            };
            mem.write_u64(RUN_TABLE + u64::from(RT_IN_VM), u64::from(!others_due));
            drop(held);
            drop(word); // let go inside the timed part, as before the guard
            out.turn_start_ns.push(started.elapsed().as_nanos() as u64);
            if !runtime.contains(&pc) {
                vcpu.set_reg(Reg::X(REG_BUDGET as u8), limit.wrapping_sub(count))?;
            }
        }
        if let Some(t) = marked {
            let ns = t.elapsed().as_nanos() as u64;
            out.serve_ns.push(ns);
            // the whole-block judge's share its own kind, not the exit's (reviewer-3's Medium 1 at 257)
            out.serve_by_kind.entry(kind.clone()).or_default().push(ns - judge_ns);
            if judge_ns > 0 {
                out.serve_by_kind
                    .entry(JUDGE_KIND.to_string())
                    .or_default()
                    .push(judge_ns);
            }
        }
        let started = Instant::now();
        // in guest code while it runs, for a kick's wait (Sprint 330) and a locked step's (Sprint 331); out again before
        // any error is returned
        place.stopping.set_in_guest(place.k, true);
        let exit = vcpu.run();
        place.stopping.set_in_guest(place.k, false);
        let exit = exit?;
        // the run's time ends here, before the ledger hashes the process area (reviewer-3's Medium 1 of its review of
        // Sprint 210: `run_seconds` had counted the hashing)
        let returned = Instant::now();
        let mem = lock.view();
        let pc = vcpu.reg(Reg::Pc)?;
        // the exit's diagnostics, the in-VM compiler's log drained and the exit counted with the tails the drain notes,
        // under the runtime word and the lock, taken once (Sprints 275, 311 and 324): another vCPU's compile appends to
        // the log and the tails under the word. The word is in the monitor region (`RUN_TABLE`), below the process area
        // the ledger hashes, so the take leaves the hash as it was. A stop leaves the section before the word is let go
        let Some(word) = take_word(mem, md, &mut out.served_outside_word, place.stopping) else {
            return Ok(None);
        };
        let served: Result<Result<(), HvError>, Stop> = 'exit: {
            let mut held = lock.serve(pages).of("exit's diagnostics", 0);
            let Shared { guest, host, records } = &mut *held;
            let guest: &mut Guest = guest;
            // the exit ledger's row for the last exit, the count and warp as this exit finds them, before its own
            // refresh, as the frozen host's fixture reads them at `serve_exit`'s entry: a bridge stores the count into
            // the word as the guest enters a service, so the word read before the resume lags it (Sprint 207). A
            // split's flush runs nested inside its service and never reaches this loop, so it has no row, the frozen
            // host never taking it
            if let Some(l) = &mut guest.exit_ledger {
                let view = crate::guest::memory_view(&guest.memory);
                let warp = view.read_u64(RUN_TABLE + crate::process::CLOCK_WARP);
                // the ledger hashes the process area from a slice: a diagnostic of one-vCPU runs, where the one vCPU is
                // stopped here (census D7; a copy through the view would copy the area at every exit)
                if let Err(why) = l.resume(view.read_u64(md), warp, process_below_trace(guest.memory.as_slice())) {
                    break 'exit Err(Stop::Exit(format!("the exit ledger: {why}")));
                }
            }
            if time_runtime_word {
                // the exit counted where the guest's timing reads it, so a taking that spans an exit says so (Sprint 164)
                let at = LOCK_TIMING + LOCK_EXITS;
                mem.write_u64(at, mem.read_u64(at) + 1);
                if drain_runtime_word {
                    drain_takings(mem, &mut records.word);
                }
            }
            out.run_ns.push((returned - started).as_nanos() as u64);
            // the exit's kind, named before the service is timed, so the naming is not counted in it (reviewer's
            // finding of 2026-10-27: Sprint 163 named it after starting the timer)
            kind = match (exit.hvc_immediate(), &exit) {
                (Some(n), _) => format!("hvc {n}"),
                (None, Exit::VtimerActivated) => "vtimer".to_string(),
                (None, e) => e
                    .exception_class()
                    .map_or_else(|| format!("{e:?}"), |c| format!("ec 0x{c:02x}")),
            };
            marked = Some(Instant::now());
            // the in-VM compiles judged against the Rust translator's, before the drain empties the log (Sprint 252)
            judge_ns = 0;
            if let Some(mut judge) = guest.block_judge.take() {
                let started = Instant::now();
                let judged = judge.judge(guest);
                judge_ns = started.elapsed().as_nanos() as u64;
                guest.block_judge = Some(judge);
                if let Err(why) = judged {
                    break 'exit Err(Stop::Exit(format!("the block judge: {why}")));
                }
            }
            vm_compiled(mem, records, host.as_deref_mut());
            let counted = if runtime.contains(&pc) {
                Ok(())
            } else {
                // the count, from x23, with a fault's give-back (5199-5208); the VM's own blocks' tails this loop does
                // not note yet (2570), the host's compiles' it does
                let give_back = match exit.hvc_immediate().map(u32::from) {
                    Some(HVC_FAULT_GIVE_BACK) => GiveBack::Fault,
                    Some(10 | 11) => GiveBack::Model { pc }, // HVC_SLOW_SSE, HVC_SLOW_STEP
                    _ => GiveBack::None,
                };
                let none = Tails::default();
                let tails = host.as_deref().map_or(&none, |h| &h.tails);
                exit_count(vcpu, mem, md, tails, give_back)
            };
            if counted.is_ok() && guest.exit_ledger.is_some() {
                // the row: kind, x86 site (the dispatch target for hvc 1, else the hvc's), and a request's op and
                // arguments
                let site = match exit.hvc_immediate() {
                    Some(1) => match vcpu.reg(Reg::X(17)) {
                        Ok(target) => target,
                        Err(e) => break 'exit Ok(Err(e)),
                    },
                    Some(_) => x86_address_at(mem, pc.wrapping_sub(4)).unwrap_or(0),
                    None => pc,
                };
                let request = (exit.hvc_immediate() == Some(8)).then(|| {
                    let t = pages.transport;
                    let w = |i: u64| mem.read_u64(t + 8 * i);
                    [w(0), w(1), w(2), w(3), w(4), 0, 0]
                });
                if let Some(l) = &mut guest.exit_ledger {
                    l.exit(crate::exit_ledger::Row {
                        kind: kind.clone(),
                        site,
                        request,
                    });
                }
            }
            Ok(counted)
        };
        drop(word); // the lock let go at the section's end, then the word, before the exit is dispatched
        match served {
            Err(stop) => break stop,
            Ok(counted) => counted?,
        }
        let Some(number) = exit.hvc_immediate() else {
            if matches!(exit, Exit::VtimerActivated) {
                vcpu.set_vtimer_mask(true)?;
                continue;
            }
            *out.exits.entry(0).or_default() += 1;
            if matches!(exit, Exit::Canceled) {
                // `hv_vcpus_exit` from the run's stop, another vCPU's or the time limit's (w2m-vm's GUEST_SECONDS;
                // Sprint 197), which sets the flag first (Sprint 327); without it, a kick (Sprint 330): the turn's start
                // ends the slice of a suspended thread (`slice_until`), and its switch puts the thread down
                if place.stopping.stopped() {
                    return Ok(None);
                }
                continue;
            }
            break Stop::Exit(format!("{exit:?} at pc 0x{pc:x}"));
        };
        *out.exits.entry(number).or_default() += 1;
        // a guest fault left its block (vm_backend 5294-5296; Sprint 215): the unrun instructions were given back with
        // the count above (`GiveBack::Fault`); on at the hvc's return, to the runtime's exception path
        if u32::from(number) == HVC_FAULT_GIVE_BACK {
            continue;
        }
        if number == HVC_CODE_WRITE as u16 && compiling {
            // a write faulted: behind translated code? (5297-5299) Under the runtime word (Sprint 294): it changes the host
            // compiler's tables, and whether this vCPU holds the word here is not established
            let address = vcpu.reg(Reg::X(17))?;
            let Some(word) = take_word(lock.view(), md, &mut out.served_outside_word, place.stopping) else {
                return Ok(None);
            };
            let written = {
                let mut held = lock.serve(pages).of("hvc 13", 0);
                let s = &mut *held;
                let Some(h) = s.host.as_deref_mut() else {
                    unreachable!("a run compiling holds the host's compiler")
                };
                h.code_written(s.guest, address, &mut || flush_through_stub(vcpu, &counts))
            };
            drop(word); // let go before the answer's register is set, whose error returns
            match written {
                Ok(written) => vcpu.set_reg(Reg::X(17), u64::from(written))?,
                Err(why) => break Stop::Untranslated { target: address, why },
            }
            continue; // on at the hvc's return
        }
        if number == 8 {
            // the request on this vCPU's own transport page (Sprint 387; card 1 of
            // `docs/design-host-requests-off-the-runtime-word-2026-11-26.md`), which `serve` below reads and answers
            // through `served.vcpu`, these pages
            let transport = pages.transport;
            let op = mem.read_u64(transport);
            if !compiling {
                let why = "a run without the host's compiler serves no host request".into();
                break Stop::HostRequest { op, pc, why };
            }
            // judge 3 (Sprint 386; card M of `docs/design-host-requests-off-the-runtime-word-2026-11-26.md`): the request
            // counted by its op when the word's holder is this vCPU's owner, one load; and in a timed run its class and
            // call site written to this vCPU's `RUNTIME_REQUEST`, which the taking in hand carries to its entry at its
            // release
            let class = request_class(op, mem.read_u64(transport + 8));
            if crate::monitor_code::runtime_word_holder(mem) == crate::monitor_code::vcpu_owner(mem, md) {
                *out.requests_under_word.entry(op).or_default() += 1;
                if time_runtime_word {
                    // the site: `w2m_host`'s return address when the `hvc` is its own, else the `hvc` of the caller
                    // that inlined it (`runtime.c`'s own services, through `host_call`)
                    let called = host_function.is_some_and(|(start, end)| (start..end).contains(&(pc - 4)));
                    let site = if called { vcpu.reg(Reg::X(30))? } else { pc - 4 };
                    mem.write_u64(md + crate::monitor_code::RUNTIME_REQUEST, request_word(class, site));
                }
            }
            // the requests the Rust host serves (`_host_request`, 5244-5256): on at the hvc's return, or the end; the
            // guest's own hold of the word
            let mut held = lock.serve(pages).of("hvc 8", class);
            let Shared { guest, records, .. } = &mut *held;
            let guest: &mut Guest = guest;
            let threads = guest.served.threads.len();
            let (sub, a0, current) = (
                mem.read_u64(transport + 8),
                mem.read_u64(transport + 16),
                crate::threads::current_tid(guest),
            );
            let served = crate::host_request::serve(guest, vcpu, &counts);
            if let Some(l) = &mut guest.exit_ledger {
                let (t, mem) = (transport, crate::guest::memory_view(&guest.memory));
                l.answered(mem.read_u64(t + 48), mem.read_u64(t + 56));
            }
            if op == HOST_THREAD && matches!(sub, THREAD_EXIT_STUB | THREAD_END | THREAD_EXIT_CODE) && served.is_ok() {
                let answer = guest.memory_view().read_u64(transport + 56);
                records.thread_requests.push(ThreadRequest {
                    sub,
                    a0,
                    answer,
                    current,
                });
            }
            if guest.served.threads.len() > threads {
                let t = guest.served.threads.values().next_back().unwrap();
                let (at, mem) = (crate::threads::entry(t.index), guest.memory_view());
                let vslot = mem.read_u64(at + crate::threads::E_VSLOT);
                records.created.push(Created {
                    tid: t.tid,
                    entry: {
                        let mut entry = vec![0; RUN_ENTRY as usize];
                        mem.read(at, &mut entry);
                        entry
                    },
                    vectors: {
                        let mut vectors = vec![0; 272];
                        mem.read(vslot, &mut vectors);
                        vectors
                    },
                    count: mem.read_u64(md),
                    limit: mem.read_u64(md + 8),
                });
            }
            // the batch run's end, asked at each answered request, a point on the instruction clock on one vCPU (Sprint
            // 219); on several, at each request any vCPU answers, under the run's lock, the run's instructions every
            // vCPU's (Sprint 367: this vCPU's own count, read here, wrapped below the log's on another vCPU)
            if matches!(served, Ok(crate::host_request::Served::Answered))
                && let Some(mut end) = guest.batch_stop.take()
            {
                let asked = end.check(guest);
                guest.batch_stop = Some(end);
                match asked {
                    Ok(None) => {}
                    Ok(Some(why)) => break Stop::ReferenceEnd(why),
                    Err(why) => break Stop::Exit(format!("the batch run's end: {why}")),
                }
            }
            match served {
                Ok(crate::host_request::Served::Answered) => continue,
                // SuspendThread of a thread another vCPU runs (Sprint 330): the lock let go, that vCPU kicked and the
                // thread waited on, then the guest goes on as after any answer
                Ok(crate::host_request::Served::Kick { owner, entry, answer }) => {
                    drop(held);
                    kick_and_wait(lock, place, owner, entry, answer);
                    continue;
                }
                Ok(crate::host_request::Served::Exit(code)) => break Stop::ExitProcess { code },
                // a request w2m does not serve stops as unserved; a failure in serving one, as a failure (reviewer-3's
                // High 1 of its review of Sprint 211)
                Err(crate::host_request::HostError::NotServed(why)) => break Stop::HostRequest { op, pc, why },
                Err(e) => {
                    break Stop::HostFailure {
                        op,
                        pc,
                        why: e.to_string(),
                    };
                }
            }
        }
        if u32::from(number) == HVC_SCHEDULE && compiling {
            // a service handed the vCPU over, and threads.c `w2m_switch` left it to the host (5300-5303): `_schedule`,
            // then the next thread's registers at the dispatcher (5077-5094), its vectors swapped as the monitor's
            // `vswap` swaps them
            let at = pages.state + u64::from(STATE_SCHEDULE);
            let bits = mem.read_u32(at);
            mem.write_u32(at, 0);
            let mut x = [0u64; 31];
            for (r, v) in x.iter_mut().enumerate() {
                *v = vcpu.reg(Reg::X(r as u8))?;
            }
            // under the runtime word (Sprint 294): the switch stub released it before `hvc #12`, and the scheduler
            // changes the threads and the turn, which another vCPU's services change under it
            let Some(mut word) = take_word(lock.view(), md, &mut out.served_outside_word, place.stopping) else {
                return Ok(None);
            };
            let mut held = lock.serve(pages).of("hvc 12", 0);
            let from = crate::threads::current_tid(held.guest);
            let from_vectors = vector_slot(held.guest, from);
            let mut switched = crate::threads::schedule(held.guest, &mut x, bits);
            // no thread ready in a process of a machine: the turn goes to the others until one is (Sprint 197)
            while switched == Ok(Switch::Idle) {
                let handed;
                (held, word, handed) = turn(
                    lock,
                    held,
                    crate::turns::Message::Idle,
                    word,
                    &mut out.served_outside_word,
                );
                switched = handed.and_then(|()| crate::threads::resume_idle(held.guest, &mut x, from, bits));
            }
            let to = crate::threads::current_tid(held.guest);
            // the hand-over recorded under the lock (Sprint 311): an ended process's to 0
            if let Ok(s) = &switched {
                let to = if matches!(s, Switch::Ended(_)) { 0 } else { to };
                held.records.handovers.push(Handover {
                    schedule: bits,
                    from,
                    to,
                });
            }
            drop(held); // the lock let go before the word, the word outermost
            drop(word); // let go before a park's wait or the next thread's registers
            match switched {
                Err(why) => break Stop::Handover { pc, why },
                Ok(Switch::Idle) => unreachable!(),
                Ok(Switch::Parked) => {
                    // the thread put down by the switch, its vectors saved here, then the vCPU takes another or ends
                    // (Sprint 327)
                    if let Some(slot) = from_vectors {
                        save_vectors(vcpu, lock.view(), slot)?;
                    }
                    match take_a_thread(lock, vcpu, place, dispatch_va, out)? {
                        Taken::Thread => continue,
                        Taken::Ended => return Ok(None),
                        Taken::Stopped(stop) => break stop,
                    }
                }
                Ok(Switch::Ended(code)) => break Stop::ExitProcess { code },
                Ok(Switch::Go { vectors }) => {
                    if let Some((save, load)) = vectors {
                        swap_vectors(vcpu, lock.view(), save, load)?;
                    }
                    for (r, v) in x.iter().enumerate() {
                        vcpu.set_reg(Reg::X(r as u8), *v)?;
                    }
                    vcpu.set_reg(Reg::Pc, dispatch_va)?;
                    vcpu.set_reg(Reg::Cpsr, CPSR_EL1H)?;
                    continue;
                }
            }
        }
        if number == crate::cases::HVC_SLOW_SSE || number == crate::cases::HVC_SLOW_STEP {
            // `serve_exit` (5232, 5270-5271; Sprint 181): the instruction at the hvc's site, one step of the model,
            // on at the dispatcher or the runtime's exception call as the step leaves the PC
            let rip = match x86_address_at(lock.view(), pc - 4) {
                Ok(rip) => rip,
                Err(why) => break Stop::Exit(why),
            };
            // under the runtime word and the lock, as the other services (Sprint 324): the step reads the vCPU's own
            // pages, which `serve` names; a slow step comes from a translated block, which holds nothing
            let Some(word) = take_word(lock.view(), md, &mut out.served_outside_word, place.stopping) else {
                return Ok(None);
            };
            let stepped = {
                let mut held = lock.serve(pages).of("hvc 10 or 11", 0);
                let guest = &mut *held.guest;
                let code = code_at(guest, rip);
                // a form x86 locks, stepped as a load and a store, with every other vCPU out of guest code from before the
                // load to after the store (Sprint 331; precondition 8): the word excludes another vCPU's model steps, not
                // its exclusive pairs, which take none
                if translator::lift::lift(&code, rip).is_ok_and(|ins| translator::lower::is_locked(&ins)) {
                    place.stopping.stop_others(owner_of(place.k));
                    out.locked_steps += 1;
                }
                crate::model_step::model_step(guest, vcpu, &code, rip)
            };
            drop(word); // let go before the step's error returns
            match stepped? {
                crate::model_step::ModelStep::Resumed | crate::model_step::ModelStep::Raised => {
                    vcpu.set_reg(Reg::Cpsr, CPSR_EL1H)?;
                    continue;
                }
                crate::model_step::ModelStep::Refused => {
                    break Stop::Model {
                        rip,
                        why: "an operation the model does not run".into(),
                    };
                }
                crate::model_step::ModelStep::Undefined(f) => {
                    break Stop::Model {
                        rip,
                        why: format!("flag {f} read while undefined"),
                    };
                }
            }
        }
        // a slice's end the VM's switch left to the host: in a process of a machine, and (Sprint 330, the kick) in any
        // process whose running thread was suspended from another vCPU, which `w2m_switch` declines (`threads.c`
        // "suspended from another vCPU: the host puts it down"); with no machine link `others` is false below
        if number == 4 {
            // a slice's end (`serve_exit`, 5280-5293; Sprint 197): at the run's limit a stop; else the next slice's
            // budget and expired waits woken, then the turn to another process that is ready, or the next thread of
            // this one, the stopped block's count given back as the thread goes on at its entry
            let count = lock.view().read_u64(md);
            if count >= max_steps {
                break Stop::StepLimit {
                    count,
                    max: max_steps,
                    pc,
                };
            }
            let mut x = [0u64; 31];
            for (r, v) in x.iter_mut().enumerate() {
                *v = vcpu.reg(Reg::X(r as u8))?;
            }
            // under the runtime word (Sprint 294): a slice's end comes from a translated block, which holds nothing,
            // and the budget, the wakes and the scheduler change the threads and the turn; released once, after
            let Some(mut word) = take_word(lock.view(), md, &mut out.served_outside_word, place.stopping) else {
                return Ok(None);
            };
            let mut held = lock.serve(pages).of("hvc 4", 0);
            let mut from_vectors = None; // the outgoing thread's vector slot, for a park (Sprint 327)
            let switched: Result<Option<Switch>, Stop> = 'slice: {
                crate::threads::set_budget(held.guest);
                crate::threads::wake_expired(held.guest);
                let now = crate::threads::counter_now(held.guest);
                // another process ready takes the turn in the machine's form only (Sprint 364)
                let others = held.guest.kernel.turns() && {
                    let kernel = held.guest.kernel.take(lock.view(), pages);
                    kernel.link.as_ref().is_some_and(|l| l.others_ready(now))
                };
                if !others && held.guest.served.threads.len() < 2 {
                    break 'slice Ok(None);
                }
                x[17] = match x86_address_at(lock.view(), pc - 4) {
                    Ok(at) => at,
                    Err(why) => break 'slice Err(Stop::Exit(why)),
                };
                if let Err(why) = give_back(held.guest, pc) {
                    break 'slice Err(Stop::Exit(why));
                }
                if others {
                    let handed;
                    (held, word, handed) = turn(
                        lock,
                        held,
                        crate::turns::Message::Slice,
                        word,
                        &mut out.served_outside_word,
                    );
                    if let Err(why) = handed {
                        break 'slice Err(Stop::Handover { pc, why });
                    }
                }
                let from = crate::threads::current_tid(held.guest);
                from_vectors = vector_slot(held.guest, from);
                let mut switched = crate::threads::schedule(held.guest, &mut x, 0);
                while switched == Ok(Switch::Idle) {
                    let handed;
                    (held, word, handed) = turn(
                        lock,
                        held,
                        crate::turns::Message::Idle,
                        word,
                        &mut out.served_outside_word,
                    );
                    switched = handed.and_then(|()| crate::threads::resume_idle(held.guest, &mut x, from, 0));
                }
                switched.map(Some).map_err(|why| Stop::Handover { pc, why })
            };
            drop(held);
            drop(word); // let go before a park's wait or the next thread's registers
            match switched {
                Err(stop) => break stop,
                Ok(None) => continue,
                Ok(Some(Switch::Idle)) => unreachable!(),
                Ok(Some(Switch::Parked)) => {
                    // as at `hvc #12` (Sprint 327)
                    if let Some(slot) = from_vectors {
                        save_vectors(vcpu, lock.view(), slot)?;
                    }
                    match take_a_thread(lock, vcpu, place, dispatch_va, out)? {
                        Taken::Thread => continue,
                        Taken::Ended => return Ok(None),
                        Taken::Stopped(stop) => break stop,
                    }
                }
                Ok(Some(Switch::Ended(code))) => break Stop::ExitProcess { code },
                Ok(Some(Switch::Go { vectors })) => {
                    if let Some((save, load)) = vectors {
                        swap_vectors(vcpu, lock.view(), save, load)?;
                    }
                    for (r, v) in x.iter().enumerate() {
                        vcpu.set_reg(Reg::X(r as u8), *v)?;
                    }
                    vcpu.set_reg(Reg::Pc, dispatch_va)?;
                    vcpu.set_reg(Reg::Cpsr, CPSR_EL1H)?;
                    continue;
                }
            }
        }
        // `hvc #9` (vm_backend 5255-5263): a call to an import no service answers; X17 holds its thunk, which names
        // it, and the guest's RSP (X4) the call's return address; both kept for the record, as `self.served.unimplemented`
        // (Sprint 221: 34 family runs stopped on a bare "Hvc 9", which named nothing)
        if number == 9 {
            let thunk = vcpu.reg(Reg::X(17))?;
            let rsp = vcpu.reg(Reg::X(4))?;
            // the record written under the word and the lock (Sprint 311), the run stopping after
            let Some(word) = take_word(lock.view(), md, &mut out.served_outside_word, place.stopping) else {
                return Ok(None);
            };
            let stop = {
                let mut held = lock.serve(pages).of("hvc 9", 0);
                let guest = &mut *held.guest;
                let name = guest
                    .served
                    .thunks
                    .get(&thunk)
                    .cloned()
                    .unwrap_or_else(|| format!("{thunk:#x}"));
                match guest.offset(rsp) {
                    None => Stop::Exit(format!("import {name}: the guest's RSP 0x{rsp:x} is not mapped")),
                    Some(at) => {
                        guest.served.unimplemented = Some((name.clone(), guest.memory_view().read_u64(at)));
                        Stop::Import { name, pc }
                    }
                }
            };
            drop(word);
            break stop;
        }
        if number != 1 {
            break Stop::Hvc { number, pc };
        }
        let target = vcpu.reg(Reg::X(17))?;
        // the install or compile and the dispatch insert under the runtime word (Sprint 286): they write the code cursor,
        // the reconstruction table and the dispatch table, which the in-VM compiler and the installer write holding the
        // word, and the miss stub released it before `hvc 1`; released by the guard before the loop goes on or stops
        let Some(word) = take_word(lock.view(), md, &mut out.served_outside_word, place.stopping) else {
            return Ok(None);
        };
        let mut held = lock.serve(pages).of("hvc 1", 0);
        let Shared { guest, host, records } = &mut *held;
        let guest: &mut Guest = guest;
        let served: Result<u64, Stop> = 'serve: {
            if !compiling && records.bridged.contains_key(&target) {
                // its bridge was inserted at the last miss here: the table should have hit (with the host compiling, a
                // two-way slot may have let it go, and it is inserted again)
                break 'serve Err(Stop::Repeated { target });
            }
            let va = match guest.served.bridges.get(&target) {
                Some(&va) => {
                    *records.bridged.entry(target).or_default() += 1;
                    va
                }
                None => match (
                    known_block(&records.blocks, host.as_deref().map(|h| &h.blocks), target),
                    host.as_deref_mut(),
                ) {
                    (Some(va), _) => va,
                    (None, None) => break 'serve Err(Stop::Declined { target }),
                    (None, Some(h)) => match h.install(guest, target, &mut || flush_through_stub(vcpu, &counts)) {
                        // a cached block installed (Sprint 257): counted apart, not one of the compiles
                        Some(Ok(va)) => va,
                        Some(Err(why)) => break 'serve Err(Stop::Untranslated { target, why }),
                        None => match h.compile(guest, target, &mut || flush_through_stub(vcpu, &counts)) {
                            Ok(va) => {
                                let (start, end) = *h.translations.last().unwrap();
                                records.translations.push(Translation { start, end, code: va });
                                va
                            }
                            Err(why) => break 'serve Err(Stop::Untranslated { target, why }),
                        },
                    },
                },
            };
            // on several vCPUs the words reach every vCPU's instruction fetch before the entry is published (Sprint 346):
            // another vCPU reads the table with no lock and may branch to the block at once, and before this it ran
            // the zero words its instruction cache held from the line before the block (a fault with EC 0), the
            // requester's own `ic ialluis` coming only after its resume
            if place.vcpus > 1 {
                let synced = records.code_synced.max(MONITOR_VA + CODE_CACHE);
                let cursor = MONITOR_VA
                    + guest
                        .memory_view()
                        .read_u64(VM_COMPILER + crate::monitor_code::VMC_CURSOR);
                if va >= synced && cursor > synced {
                    if let Err(why) = sync_code_through_stub(vcpu, &counts, synced, cursor) {
                        break 'serve Err(Stop::Untranslated { target, why });
                    }
                    records.code_synced = cursor;
                }
            }
            dispatch_insert(guest.memory_view(), target, va);
            Ok(va)
        };
        drop(held); // the lock let go before the word, the word outermost
        drop(word);
        if let Err(stop) = served {
            break stop;
        }
        vcpu.set_reg(Reg::Pc, miss_va + 4)?; // ic ialluis; tlbi; dsb; isb; re-dispatch
    };
    Ok(Some(stop))
}

#[cfg(test)]
mod tests {
    use super::known_block;
    use guest_runtime::layout::RUN_TABLE;

    /// Sprint 386: each request class's name is `runtime.h`'s for its number, the ops of its host and file enums and the
    /// sub-requests of THREAD, EXCEPTION and KERNEL, read from the header's enums (an item `NAME = N` or the last + 1).
    #[test]
    fn request_class_names_are_runtime_hs() {
        let h = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/guest_runtime/runtime.h"
        ))
        .unwrap();
        let mut values = std::collections::BTreeMap::new();
        let mut rest = h.as_str();
        while let Some(at) = rest.find("enum {") {
            let body = &rest[at + 6..];
            let end = body.find("};").unwrap();
            let mut next = 0u64;
            for line in body[..end].lines() {
                let code = line.split("/*").next().unwrap();
                for item in code.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    let (name, value) = match item.split_once('=') {
                        Some((n, v)) => (n.trim(), v.trim().parse::<u64>().unwrap()),
                        None => (item, next),
                    };
                    values.insert(name.to_string(), value);
                    next = value + 1;
                }
            }
            rest = &body[end..];
        }
        let op = |name: &str| {
            values
                .get(&format!("W2M_HOST_{name}"))
                .or_else(|| values.get(&format!("W2M_{name}")))
                .copied()
        };
        let mut named = 0;
        for n in 1..=33u64 {
            let name = super::request_class_name(n);
            if matches!(n, 30 | 31 | 33) {
                continue;
            }
            assert_eq!(op(&name), Some(n), "request class {n}'s name {name}");
            named += 1;
        }
        for (family, op_number) in [("THREAD", 30u64), ("EXCEPTION", 31), ("KERNEL", 33)] {
            assert_eq!(op(family), Some(op_number), "{family}'s op");
            for sub in 1..=13u64 {
                let name = super::request_class_name(super::request_class(op_number, sub));
                let (_, sub_name) = name.split_once('/').unwrap();
                match values.get(&format!("W2M_{family}_{sub_name}")) {
                    Some(&v) => {
                        assert_eq!(v, sub, "{name}");
                        named += 1;
                    }
                    None => assert_eq!(sub_name, sub.to_string(), "{name}: runtime.h names no such sub-request"),
                }
            }
        }
        assert_eq!(
            named,
            30 + 10 + 2 + 13,
            "the classes named, every op and sub-request runtime.h has"
        );
    }

    /// Sprint 386: the split puts each holding under its last request's class and each wait under the classes of the
    /// holdings that overlap it, by the ticks each overlaps; the part of a wait no holding overlaps is apart, and a
    /// taking whose times ran backward is left out.
    #[test]
    fn the_split_counts_a_wait_under_the_holdings_it_overlaps() {
        use super::{Taking, request_split};
        let taking = |wait_start, taken, released, request| Taking {
            site: 1,
            wait_start,
            taken,
            released,
            exits_at_wait_start: 0,
            exits_at_taken: 0,
            exits_at_released: 0,
            request,
        };
        let takings = [
            taking(0, 0, 10, 19),   // VirtualAlloc's request, held 10
            taking(5, 12, 20, 0),   // waits 7: 5 under the request, 2 under no holding, then holds 8
            taking(15, 20, 30, 9),  // waits 5, all under class 0
            taking(18, 30, 31, 0),  // waits 12: 10 under FILE_READ, 2 under class 0
            taking(40, 39, 50, 19), // ran backward
        ];
        let split = request_split(&takings);
        assert_eq!(split.backward, 1);
        assert_eq!(split.span, 31);
        assert_eq!(split.request_holdings(), 2);
        let share = |class| split.classes[&class].clone();
        assert_eq!(
            (share(19).holds, share(19).waits, share(19).overlapped),
            (vec![10], vec![7], 5)
        );
        assert_eq!(
            (share(9).holds, share(9).waits, share(9).overlapped),
            (vec![10], vec![12], 10)
        );
        assert_eq!(
            (share(0).holds, share(0).waits, share(0).overlapped),
            (vec![8, 1], vec![5, 12], 7)
        );
        assert_eq!(split.unoverlapped, 2);
    }

    /// Each reason against a second vCPU refused by its own words, and one vCPU allowed whatever holds (Sprint 308); a
    /// child process no reason from Sprint 365, and the instruction clock refused by `instruction_clock_allowed`'s words.
    #[test]
    fn each_reason_against_a_second_vcpu_is_refused_by_name() {
        use super::{instruction_clock_allowed, vcpus_allowed};
        let lse2 = Some(1);
        assert_eq!(vcpus_allowed(1, None, &["--exit-ledger"], true), Ok(()));
        let refused = |r: Result<(), String>| r.expect_err("allowed");
        assert!(refused(vcpus_allowed(2, None, &[], false)).contains("FEAT_LSE2 not reported (None)"));
        assert!(refused(vcpus_allowed(2, Some(0), &[], false)).contains("FEAT_LSE2 not reported (Some(0))"));
        assert!(refused(vcpus_allowed(2, lse2, &["--exit-ledger"], false)).contains("--exit-ledger reads every exit"));
        assert_eq!(
            refused(vcpus_allowed(2, lse2, &[], true)),
            "2 vCPUs refused: the instruction clock reads the running vCPU's own count"
        );
        assert_eq!(
            refused(vcpus_allowed(2, lse2, &[], true)),
            refused(instruction_clock_allowed(2, true))
        );
        assert_eq!(instruction_clock_allowed(1, true), Ok(()));
        assert_eq!(instruction_clock_allowed(2, false), Ok(()));
        // the second vCPU is built (Sprint 327); above the layout's eight, refused
        assert_eq!(vcpus_allowed(2, lse2, &[], false), Ok(()));
        assert_eq!(vcpus_allowed(8, lse2, &[], false), Ok(()));
        assert!(refused(vcpus_allowed(9, lse2, &[], false)).contains("the layout has pages for 8"));
    }

    /// `super::recon_lookup` over a copy of `table`'s bytes, through the view.
    fn recon_lookup(table: &[u8], at: u64, n: u64, capacity: u64, pc: u64) -> Result<u64, String> {
        let mut bytes = table.to_vec();
        super::recon_lookup(
            crate::concurrent_memory::ConcurrentGuestMemory::new(&mut bytes),
            at,
            n,
            capacity,
            pc,
        )
    }
    use std::collections::BTreeMap;

    /// Sprint 250: with the host's compiler present, a block a write dropped from its map is unknown though the
    /// in-VM compiler's map still holds it, and a host-compiled block is known; without it, the VM's map answers.
    #[test]
    fn a_block_a_write_dropped_is_not_handed_back() {
        let vm: BTreeMap<u64, u64> = [(0x1222ee5fff, 0x7f00_0006_0000)].into();
        let host: BTreeMap<u64, u64> = [(0x1_8000_1000, 0x7f00_0007_0000)].into();
        assert_eq!(
            known_block(&vm, Some(&host), 0x1222ee5fff),
            None,
            "the dropped block's old code"
        );
        assert_eq!(known_block(&vm, Some(&host), 0x1_8000_1000), Some(0x7f00_0007_0000));
        assert_eq!(known_block(&vm, None, 0x1222ee5fff), Some(0x7f00_0006_0000));
    }

    /// A table of (host, x86) entries at offset 0, as RECON_TABLE holds them.
    fn table(entries: &[(u64, u64)]) -> Vec<u8> {
        entries
            .iter()
            .flat_map(|(h, x)| h.to_le_bytes().into_iter().chain(x.to_le_bytes()))
            .collect()
    }

    /// Two marks at one host address (a block's first instruction emits no words): bisect_right takes the last.
    #[test]
    fn tied_hosts_give_the_last_entry() {
        let t = table(&[(0x100, 0x1000), (0x110, 0x1004), (0x110, 0x1007), (0x120, 0x100a)]);
        assert_eq!(recon_lookup(&t, 0, 4, 8, 0x110), Ok(0x1007));
        assert_eq!(recon_lookup(&t, 0, 4, 8, 0x11c), Ok(0x1007));
        assert_eq!(recon_lookup(&t, 0, 4, 8, 0x120), Ok(0x100a));
    }

    #[test]
    fn a_pc_below_the_first_entry_gives_zero() {
        let t = table(&[(0x100, 0x1000), (0x110, 0x1004)]);
        assert_eq!(recon_lookup(&t, 0, 2, 8, 0xfc), Ok(0));
    }

    /// Entries past RECON_COUNT are not yet published (vm_backend 4855-4859) and are not read.
    #[test]
    fn entries_past_the_count_are_not_read() {
        let t = table(&[(0x100, 0x1000), (0x110, 0x1004), (0x120, 0x100a)]);
        assert_eq!(recon_lookup(&t, 0, 2, 8, 0x130), Ok(0x1004));
        assert_eq!(recon_lookup(&t, 0, 0, 8, 0x130), Ok(0));
    }

    /// The count is the guest's to write (Sprint 188; reviewer-2's Low 4 of its review of 182-184): one past the
    /// table's capacity, or past the memory, is an error naming it, not a panic.
    #[test]
    fn a_count_past_the_table_is_an_error() {
        let t = table(&[(0x100, 0x1000), (0x110, 0x1004)]);
        let past = "the reconstruction table's count 3 is past its 2 entries or the memory";
        assert_eq!(recon_lookup(&t, 0, 3, 2, 0x110), Err(past.to_string()));
        let beyond = "the reconstruction table's count 3 is past its 8 entries or the memory";
        assert_eq!(recon_lookup(&t, 0, 3, 8, 0x110), Err(beyond.to_string()));
        assert!(recon_lookup(&t, 0, u64::MAX, u64::MAX, 0x110).is_err());
    }

    /// A served exit's lock is taken only under the runtime word (Sprints 310 and 311): with the word free, `serve`
    /// fails its assertion before it locks, and the lock is left free; with the host holding the word, it gives the
    /// run's shared state. The drain of the in-VM compiler's log takes the lock so (Sprint 311), its wait for another
    /// vCPU's hold of the word being the host's take's (`monitor_code`'s test of it, Sprints 275 and 276).
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn a_served_exit_takes_the_lock_only_under_the_word() {
        use crate::monitor_code::{host_release_runtime_word, host_take_runtime_word};

        let (mut g, tid) = crate::threads::tests::guest_with_a_thread();
        let lock = super::GuestLock::new(&mut g, None);
        host_release_runtime_word(lock.view());
        let free = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            drop(lock.serve(crate::guest::VcpuPages::FIRST))
        }));
        let why = free.expect_err("a served exit with the word free");
        assert_eq!(
            why.downcast_ref::<&str>(),
            Some(&"a served exit's lock taken without the runtime word")
        );
        assert!(lock.shared.try_lock().is_ok(), "the lock left taken by a refused serve");
        assert!(host_take_runtime_word(lock.view(), 0));
        assert!(
            lock.serve(crate::guest::VcpuPages::FIRST)
                .guest
                .served
                .threads
                .contains_key(&tid)
        );
    }

    /// A take of the word in a stopped run ends the service (Sprint 329; reviewer-3's Low 2 at 327): with the run's stop
    /// not set and the word free, the host takes it, and its guard's drop releases it (Sprint 338); with this vCPU's
    /// guest holding it, the guard took nothing and its drop leaves the hold; with the stop set, `take_word` answers
    /// None, giving the word back when the host took it, and leaving a hold of this vCPU's guest as it was.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn a_stopped_runs_take_of_the_word_ends_its_service() {
        use crate::monitor_code::{HOST_OWNER, RUNTIME_LOCK, host_release_runtime_word, vcpu_owner};
        use std::sync::atomic::Ordering;

        let (g, _) = crate::threads::tests::guest_with_a_thread();
        let mem = g.memory_view();
        let md = crate::VcpuPages::FIRST.monitor;
        let word = mem.atomic_u32(RUN_TABLE + RUNTIME_LOCK);
        let stopping = super::RunStop::default();
        let mut outside = 0;
        host_release_runtime_word(mem);
        let taken = super::take_word(mem, md, &mut outside, &stopping).expect("a running run's take");
        assert!(taken.took, "a running run's take, the word free");
        assert_eq!(word.load(Ordering::Relaxed), HOST_OWNER, "the word the host's");
        drop(taken);
        assert_eq!(word.load(Ordering::Relaxed), 0, "the word released by the guard's drop");
        // vCPU 0's owner, as the run's set-up writes it; this guest's page holds none, and owner 0 is the free word
        mem.write_u64(md + super::LOCK_OWNER, u64::from(super::owner_of(0)));
        let own = vcpu_owner(mem, md);
        assert_eq!(own, 1, "vCPU 0's owner");
        word.store(own, Ordering::Relaxed);
        let kept = super::take_word(mem, md, &mut outside, &stopping).expect("a running run's take, held");
        assert!(!kept.took, "a take of the word this vCPU's guest holds");
        drop(kept);
        assert_eq!(
            word.load(Ordering::Relaxed),
            own,
            "the guest's hold kept by the guard's drop"
        );
        host_release_runtime_word(mem);
        stopping.stopped.store(true, Ordering::Release);
        assert!(
            super::take_word(mem, md, &mut outside, &stopping).is_none(),
            "a stopped run's take"
        );
        assert_eq!(word.load(Ordering::Relaxed), 0, "the word given back");
        word.store(own, Ordering::Relaxed);
        assert!(
            super::take_word(mem, md, &mut outside, &stopping).is_none(),
            "a stopped run's take, held"
        );
        assert_eq!(word.load(Ordering::Relaxed), own, "the guest's hold kept");
    }

    /// The text of `run.rs` before its tests, each `host_release_runtime_word` in it other than the one in
    /// `RuntimeWordGuard`'s `Drop` named by its line (Sprint 338): a hand-paired release beside a guard lets the word go
    /// early and, at the guard's drop, again, over another vCPU's take made between.
    fn releases_outside_the_guard(text: &str) -> Vec<String> {
        let code = text.split("\n#[cfg(test)]\nmod tests {").next().unwrap_or(text);
        let in_drop = code.find("impl Drop for RuntimeWordGuard<'_> {").map(|at| {
            let end = at + code[at..].find("\n}\n").unwrap_or(code.len() - at);
            at..end
        });
        let mut at = 0;
        let mut found = Vec::new();
        for line in code.split_inclusive('\n') {
            let called = line
                .split("//")
                .next()
                .unwrap_or("")
                .contains("host_release_runtime_word(");
            if called && !in_drop.as_ref().is_some_and(|d| d.contains(&at)) {
                found.push(format!("{}: {}", code[..at].lines().count() + 1, line.trim()));
            }
            at += line.len();
        }
        found
    }

    /// The runtime word is released in one place, the guard's `Drop` (Sprint 338): no service of `run.rs` pairs its
    /// take with a release by hand, and a release written outside the `Drop` is named.
    #[test]
    fn the_word_is_released_only_by_its_guards_drop() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/run.rs")).unwrap();
        assert_eq!(releases_outside_the_guard(&text), Vec::<String>::new());
        assert!(text.contains("impl Drop for RuntimeWordGuard<'_> {"), "no guard's Drop");
        let drop = "impl Drop for RuntimeWordGuard<'_> {\n    fn drop(&mut self) {\n        host_release_runtime_word(self.mem);\n    }\n}\n";
        let paired = format!("fn f() {{\n    let w = take();\n    host_release_runtime_word(mem);\n}}\n{drop}");
        assert_eq!(
            releases_outside_the_guard(&paired),
            vec!["3: host_release_runtime_word(mem);".to_string()]
        );
        assert!(releases_outside_the_guard(drop).is_empty(), "the Drop's own release");
        let commented = "fn f() {\n    // host_release_runtime_word(mem) is the Drop's\n}\n";
        assert!(releases_outside_the_guard(commented).is_empty(), "a comment naming it");
    }

    /// A vCPU's thread that ends by a panic, as by an error's return, halts the run and lets go its guest's hold of the
    /// runtime word (Sprint 329; reviewer-3's Medium 1 at 329): `HaltAtEnd`'s `Drop` runs on every path out of the
    /// thread, so a peer waiting in a take for that word gets it, and finds the stop.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn a_thread_that_ends_by_a_panic_lets_go_its_guests_word() {
        use crate::monitor_code::RUNTIME_LOCK;
        use std::sync::atomic::Ordering;

        let (g, _) = crate::threads::tests::guest_with_a_thread();
        let mem = g.memory_view();
        let word = mem.atomic_u32(RUN_TABLE + RUNTIME_LOCK);
        let stopping = super::RunStop::default();
        // vCPU 1's guest, owner 2, holds the word when its thread panics
        word.store(2, Ordering::Relaxed);
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _halt = super::HaltAtEnd {
                stopping: &stopping,
                sched: &g.sched,
                mem,
                own: 2,
            };
            panic!("vCPU 1's thread ends by a panic");
        }));
        assert!(ended.is_err(), "the thread panicked");
        assert_eq!(word.load(Ordering::Relaxed), 0, "the guest's word let go");
        assert!(stopping.stopped(), "the run halted");
    }

    /// A kick gives the requesting guest back its word and its answer (Sprint 330; reviewer-3's Low 1 at 330): the guest
    /// holds the word at its `hvc #8`, the kick lets it go for the wait, and its transport page is written meanwhile
    /// (another vCPU's request, while one page served every vCPU; from Sprint 387 the page is the requesting vCPU's own,
    /// `place.pages.transport`, and the write stands for any); after the kick the word is the guest's again and its own
    /// transport holds the kick's answer. Owner 2 has no vCPU here, so nothing is stopped and the wait ends at once.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn a_kick_gives_the_guest_back_its_word_and_its_answer() {
        use crate::monitor_code::RUNTIME_LOCK;
        use std::sync::atomic::Ordering;

        let (mut g, _) = crate::threads::tests::guest_with_a_thread();
        let sched = std::sync::Arc::clone(&g.sched);
        let lock = super::GuestLock::new(&mut g, None);
        let stopping = super::RunStop::default();
        let place = super::Place {
            k: 0,
            vcpus: 2,
            pages: crate::VcpuPages::FIRST,
            stopping: &stopping,
            sched: &sched,
        };
        let mem = lock.view();
        let word = mem.atomic_u32(RUN_TABLE + RUNTIME_LOCK);
        let answer_at = place.pages.transport + 56;
        // the guest's hold at its request, and a word written over its answer
        word.store(super::owner_of(0), Ordering::Relaxed);
        mem.write_u64(answer_at, 0xBAD);
        super::kick_and_wait(&lock, place, 2, crate::threads::entry(1), 7);
        assert_eq!(
            word.load(Ordering::Relaxed),
            super::owner_of(0),
            "the guest's word back"
        );
        assert_eq!(mem.read_u64(answer_at), 7, "the kick's answer in the transport");
    }

    /// `turn` holds `kernel` across its hand-over (Sprint 362; card 4f1): the supervisor's turn ends idle and goes to its
    /// child, whose `w2m-vm` a `ChildLink` here stands for; while the supervisor waits for the turn back, `kernel` is
    /// held, the objects and the link in it, not moved out beside it. The child's stop ends the hand-over, the turn's
    /// error names it, and after the turn `kernel` is free, the link and the objects there as before.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn a_turn_holds_kernel_across_its_hand_over() {
        use crate::turns::{ChildLink, Link, Message, Supervisor};

        let (mut g, _) = crate::threads::tests::guest_with_a_thread();
        let pid = g.served.process.process_id;
        let mut supervisor = Supervisor::new(pid, true).unwrap();
        // the child's `w2m-vm`: a process alive until the supervisor's end kills it
        let process = std::process::Command::new("/bin/sleep").arg("60").spawn().unwrap();
        let page_fd = supervisor.adopt(pid + 4, process).unwrap();
        {
            let kernel = std::sync::Arc::get_mut(&mut g.kernel).unwrap();
            kernel.set_link(Link::Supervisor(supervisor)).unwrap();
            kernel.kernel.get_mut().unwrap().objects.add(pid);
        }
        let shared = std::sync::Arc::clone(&g.kernel);
        let lock = super::GuestLock::new(&mut g, None);
        let md = crate::VcpuPages::FIRST.monitor;
        lock.view()
            .write_u64(md + super::LOCK_OWNER, u64::from(super::owner_of(0)));
        let (held_during, handed) = std::thread::scope(|scope| {
            let turned = scope.spawn(|| {
                let mut outside = 0;
                let word = super::take_word_unchecked(lock.view(), md, &mut outside);
                let held = lock.serve(crate::VcpuPages::FIRST);
                let (held, word, handed) = super::turn(&lock, held, Message::Idle, word, &mut outside);
                drop(held);
                drop(word);
                handed
            });
            // the child's turn, given by the supervisor's hand-over, which waits for it back
            let child = ChildLink::open(page_fd, 1, pid + 4).unwrap();
            child.first_turn();
            let held_during = matches!(shared.kernel.try_lock(), Err(std::sync::TryLockError::WouldBlock));
            child.stop("the test's child stops");
            (held_during, turned.join().unwrap())
        });
        assert!(held_during, "kernel free while the turn waits in its hand-over");
        assert_eq!(
            handed,
            Err(format!("child process {}: the test's child stops", pid + 4))
        );
        let after = shared.kernel.try_lock().expect("kernel let go after the turn");
        assert!(
            matches!(after.link, Some(Link::Supervisor(_))),
            "the link after the turn"
        );
        assert!(after.objects.processes.contains_key(&pid), "the objects after the turn");
    }

    /// The request server's `Drop` is a working backstop (Sprint 364): the server holds `kernel` weakly, so sitting in
    /// that lock's link makes no cycle, and the lock's last drop drops the server, which stops and waits for every
    /// child. A child that would run 60 s, adopted, its server installed in the link, is gone once the lock is dropped:
    /// `kill(pid, 0)` finds no such process.
    #[test]
    fn the_request_servers_drop_ends_its_children_with_the_lock() {
        unsafe extern "C" {
            /// `sys/signal.h` 401
            fn kill(pid: i32, signal: i32) -> i32;
        }
        let kernel = std::sync::Arc::new(super::KernelLock::default());
        let server = crate::cross_process::Server::start(&kernel).unwrap();
        let child = std::process::Command::new("/bin/sleep").arg("60").spawn().unwrap();
        let pid = child.id() as i32;
        let memory = crate::shared::anonymous_file(64 * 1024).unwrap();
        server.adopt(0, 4100, child, &memory).unwrap();
        kernel.kernel.lock().unwrap().link = Some(crate::turns::Link::Server(server));
        assert_eq!(unsafe { kill(pid, 0) }, 0, "the child before the lock's drop");
        drop(kernel);
        // the server's own pass may hold the lock's last strong count at the test's drop, so the drop, and the child's
        // end, can come on the server's thread when that pass ends: looked at every 10 ms, 2 s at most
        let mut gone = false;
        for _ in 0..200 {
            gone = unsafe { kill(pid, 0) } == -1;
            if gone {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(gone, "the child {pid} after the lock's drop");
    }
}
