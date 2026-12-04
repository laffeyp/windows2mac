// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright (C) 2026 Peter Laffey
//! A program's guest memory and the code the host writes before it runs (Sprint 141): the layout `VM.__init__` gives
//! the monitor area, the process area, the loaded regions, the heap and the VirtualAlloc arena (`src/w2m/vm_backend.py`
//! 2382-2424), the process area (Sprint 140), the monitor code (Sprint 136), and in the code cache, in the Python's
//! order, the two switch stubs, one bridge per import thunk, the slice stub and the entry stub (2472-2507). Each
//! function cites the lines it carries.

use std::collections::{BTreeMap, BTreeSet};

use a64_encoder as a64;
use guest_runtime::Image;
use guest_runtime::layout::{
    AP_READ_ONLY, BLOCK, CACHE_FILE_SIZE, CACHE_FILE_VA, CODE_CACHE, CURRENT_ENTRY, E_X, HEAP_SIZE, IPA_BASE,
    MONITOR_DATA, MONITOR_SIZE, MONITOR_VA, PAGE, PROCESS_VA, RECON_COUNT, RECON_ENTRIES, RECON_TABLE, RUN_TABLE,
    RUNTIME_STACK, RUNTIME_STACK_SIZE, SLICE_UNTIL, SPLIT_TABLES, SPLIT_TABLES_SIZE, STATE_OFF, TIME_SLICE,
    TRANSLATION_TABLES, TRANSPORT_OFF, VM_COMPILER,
};
use guest_runtime::services::{Lock, Service};
use pe_loader::{Loaded, THUNK_BASE};
use virtual_memory::{GuestPages, MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualMemory};

use crate::GIGA_BLOCK;
use crate::assembler::{Assembler, Target};
use crate::concurrent_memory::ConcurrentGuestMemory;
use crate::monitor_code::{
    self, MonitorCode, REG_BUDGET, STATE_REDIRECT, Site, budget_from_count, count_from_budget, record_taking,
    release_runtime, take_runtime, unlock_runtime,
};
use crate::process::{self, Areas, PARAMETERS_ROOM, ProcessArea, ProcessError, Start};
use crate::tables::{TableError, write_translation_tables};

/// VM_COMPILER + this: the code cache's next free offset from MONITOR_VA (vm_backend 197, 2514-2520).
pub use crate::monitor_code::VMC_CURSOR;
/// vm_backend 261: the process area's size, defined beside the area's writers (Sprint 290).
pub use crate::process::PROCESS_SIZE;
pub use crate::{VIRTUAL_SIZE, VIRTUAL_VA};
/// VM_COMPILER + this: the dispatcher's, the slice stub's and the trace's addresses (vm_backend 197, 2508).
pub const VMC_EXIT: u64 = 0x18;
/// The state block's schedule word (vm_backend 1133).
pub const STATE_SCHEDULE: u32 = 0xF0;
/// hvc numbers (vm_backend 1126; `_bridge` 3746).
pub const HVC_SCHEDULE: u32 = 12;
pub const HVC_NO_SERVICE: u32 = 9;
/// The run table's header: the VM may switch threads (scheduler.py 42-43).
pub const RT_IN_VM: u32 = 0x18;
/// VM_COMPILER + this: the stencil table's symbols' addresses, in `vmc_symbol_name`'s order (vm_backend 198).
pub const VMC_SYMBOLS: u64 = 0x40;
/// VM_COMPILER + this: whether a miss compiles in the VM first (vm_backend 197, 4968-4969).
pub use crate::monitor_code::VMC_ENABLED;
/// VM_COMPILER + these: the C compiler's counts by cause, and their names (vm_backend 199-202).
pub const VMC_COUNTS: u64 = 0x100;
pub const VMC_COUNT_NAMES: [&str; 23] = [
    "compiled",
    "not a code page",
    "host only",
    "decode",
    "no stencil",
    "no choice",
    "encoder",
    "full",
    "key size",
    "guarded",
    "scan pages",
    "log full",
    "code cache full",
    "recon full",
    "cut by decode",
    "cut by no stencil",
    "cut by no choice",
    "cut by encoder",
    "cut by key size",
    "cut by guarded",
    "page needs a split",
    "pages protected",
    "pause",
];
/// VM_COMPILER + this, past the counts (Sprint 247): the virtual counter's ticks spent in the miss stub's call of
/// `w2m_vm_compile`, summed by the monitor code when `Start::time_compile` asks (`monitor_code::dispatcher`); the C
/// runtime is not changed, so the runtime image and every address in it stay the frozen host's.
pub use crate::monitor_code::VMC_COMPILE_TICKS;
const _: () = assert!(
    VMC_COMPILE_TICKS == VMC_COUNTS + 8 * VMC_COUNT_NAMES.len() as u64,
    "the compile ticks' slot is just past the C compiler's counts"
);

const DXGI_OBJECT: [&str; 7] = [
    "QueryInterface",
    "AddRef",
    "Release",
    "SetPrivateData",
    "SetPrivateDataInterface",
    "GetPrivateData",
    "GetParent",
];

/// vm_backend 293-307: each COM class's vtable in the runtime image: its symbol, its DLL, its methods' name prefix, and
/// the methods after the DXGI object's seven (when `dxgi`) in vtable order. A slot whose method has no service stops
/// the run by its name when called (`hvc #9`).
const COM_VTABLES: [(&str, &str, &str, bool, &[&str]); 5] = [
    (
        "w2m_enumerator_vtable",
        "MMDEVAPI.dll",
        "W2mEnumerator",
        false,
        &[
            "QueryInterface",
            "AddRef",
            "Release",
            "EnumAudioEndpoints",
            "GetDefaultAudioEndpoint",
            "GetDevice",
            "RegisterEndpointNotificationCallback",
            "UnregisterEndpointNotificationCallback",
        ],
    ),
    (
        "w2m_collection_vtable",
        "MMDEVAPI.dll",
        "W2mCollection",
        false,
        &["QueryInterface", "AddRef", "Release", "GetCount", "Item"],
    ),
    (
        "w2m_dxgi_factory_vtable",
        "dxgi.dll",
        "W2mFactory",
        true,
        &[
            "EnumAdapters",
            "MakeWindowAssociation",
            "GetWindowAssociation",
            "CreateSwapChain",
            "CreateSoftwareAdapter",
        ],
    ),
    (
        "w2m_dxgi_adapter_vtable",
        "dxgi.dll",
        "W2mAdapter",
        true,
        &["EnumOutputs", "GetDesc", "CheckInterfaceSupport"],
    ),
    (
        "w2m_dxgi_output_vtable",
        "dxgi.dll",
        "W2mOutput",
        true,
        &[
            "GetDesc",
            "GetDisplayModeList",
            "FindClosestMatchingMode",
            "WaitForVBlank",
            "TakeOwnership",
            "ReleaseOwnership",
            "GetGammaControlCapabilities",
            "SetGammaControl",
            "GetGammaControl",
            "SetDisplaySurface",
            "GetDisplaySurfaceData",
            "GetFrameStatistics",
        ],
    ),
];

/// `_vm_compiler_symbols` (vm_backend 1068-1072): the quoted names in `stencil_table.h`'s `vmc_symbol_name[]`, in order.
pub fn vm_compiler_symbols(stencil_table_h: &str) -> Result<Vec<String>, String> {
    let start = stencil_table_h
        .find("vmc_symbol_name[")
        .ok_or("no vmc_symbol_name in the table")?;
    let body = &stencil_table_h[start..];
    let body = &body[..body.find("};").ok_or("vmc_symbol_name is not closed")?];
    Ok(body.split('"').skip(1).step_by(2).map(str::to_string).collect())
}
/// vm_backend 291-293: imports by ordinal, as Wine's specs number them.
const ORDINAL_NAMES: [(&str, &str, &str); 8] = [
    ("OLEAUT32.DLL", "#2", "SysAllocString"),
    ("OLEAUT32.DLL", "#6", "SysFreeString"),
    ("OLEAUT32.DLL", "#7", "SysStringLen"),
    ("OLEAUT32.DLL", "#8", "VariantInit"),
    ("OLEAUT32.DLL", "#9", "VariantClear"),
    ("WS2_32.DLL", "#111", "WSAGetLastError"),
    ("WS2_32.DLL", "#115", "WSAStartup"),
    ("WS2_32.DLL", "#116", "WSACleanup"),
];

/// The symbol only an image built with `W2M_TIME_LOCKS` defines (`heap.c`, Sprint 358): its leaf locks' takes and
/// releases timed into `monitor_code::LOCK_AREAS`.
pub const LOCKS_TIMED_SYMBOL: &str = "w2m_lock_timing_areas";

/// The defines the runtime image is built with for a run that times its runtime word or not (Sprint 358): the layout's
/// (`runtime_defines`), and with timing `W2M_TIME_LOCKS`, which times the four leaf locks. Without it the image is the
/// one built before Sprint 358, byte for byte, so an untimed run's takes and releases are unchanged.
pub fn runtime_defines_for(timed: bool) -> Vec<(String, u64)> {
    let mut defines = guest_runtime::layout::runtime_defines();
    if timed {
        defines.push(("W2M_TIME_LOCKS".to_string(), 1));
    }
    defines
}

/// Why a guest could not be laid out.
#[derive(Debug)]
pub enum GuestError {
    Memory(std::io::Error),
    Tables(TableError),
    Process(ProcessError),
    /// the Python's `CompileError`, in its words
    Layout(String),
}

/// `service_for` (vm_backend 2302-2315): the runtime service an import binds to (its C symbol, whether it sets RAX), or
/// `None`: `hvc #9` at the call. `services` is `guest_runtime::services::services`'s list.
pub fn service_for<'a>(services: &'a [Service], dll: &str, function: &str) -> Option<&'a Service> {
    let upper = dll.to_uppercase();
    let function = ORDINAL_NAMES
        .iter()
        .find(|(d, ordinal, _)| *d == upper && *ordinal == function)
        .map_or(function, |(_, _, name)| name);
    let find = |table: &str| services.iter().find(|s| s.dll == table && s.name == function);
    let kernel = upper == "KERNEL32.DLL" || upper == "KERNELBASE.DLL";
    let service = if kernel { find("KERNEL32") } else { find(&upper) };
    // kernel.appcore's AppPolicy* functions are threads.c's k32_ services (Sprint 063)
    let service = service.or_else(|| (upper == "KERNEL.APPCORE.DLL").then(|| find("KERNEL32")).flatten());
    // kernel32 exports RtlUnwindEx, RtlCaptureContext and the other Rtl* exception functions as its own, and they do
    // ntdll's work: one service serves both names
    service.or_else(|| kernel.then(|| find("NTDLL.DLL")).flatten())
}

fn round_up(n: u64, to: u64) -> u64 {
    (n + to - 1) & !(to - 1)
}

/// Where each part of guest memory sits in the memory the VM maps at `IPA_BASE` (vm_backend 2382-2392, 2421-2423).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// the loaded regions but the thunks: (region index in `Loaded::memory`, offset)
    pub placed: Vec<(usize, u64)>,
    pub heap_off: u64,
    /// the cache file's part, mapped read-only at `CACHE_FILE_VA` when a run uses a cache (Sprint 261)
    pub cache_file_off: Option<u64>,
    pub virtual_off: u64,
    pub size: u64,
    /// (VA, IPA, size)
    pub maps: Vec<(u64, u64, u64)>,
}

impl Layout {
    /// The guest's memory for `loaded`, with the cache file's region when `cache` (card 5's I).
    pub fn new(loaded: &Loaded, cache: bool) -> Layout {
        let mut size = MONITOR_SIZE + PROCESS_SIZE;
        let mut placed = Vec::new();
        for (i, r) in loaded.memory.regions.iter().enumerate() {
            if r.name == "thunks" {
                continue;
            }
            placed.push((i, size));
            size += round_up(r.data.len() as u64, PAGE);
        }
        let heap_off = round_up(size, BLOCK); // the process heap: 2 MB aligned, mapped in blocks
        size = heap_off + HEAP_SIZE;
        // the cache file: 2 MB aligned, mapped in blocks, read-only (`Guest::new`)
        let cache_file_off = cache.then(|| {
            let off = round_up(size, BLOCK);
            size = off + CACHE_FILE_SIZE;
            off
        });
        // the VirtualAlloc arena: its IPA 1 GB aligned for 1 GB blocks; sparse
        let virtual_off = round_up(IPA_BASE + size, GIGA_BLOCK) - IPA_BASE;
        size = virtual_off + VIRTUAL_SIZE;
        let mut maps = vec![
            (MONITOR_VA, IPA_BASE, MONITOR_SIZE),
            (PROCESS_VA, IPA_BASE + MONITOR_SIZE, PROCESS_SIZE),
        ];
        maps.extend(placed.iter().map(|&(i, off)| {
            let r = &loaded.memory.regions[i];
            (r.base, IPA_BASE + off, round_up(r.data.len() as u64, PAGE))
        }));
        maps.push((guest_runtime::layout::HEAP_VA, IPA_BASE + heap_off, HEAP_SIZE));
        if let Some(off) = cache_file_off {
            maps.push((CACHE_FILE_VA, IPA_BASE + off, CACHE_FILE_SIZE));
        }
        maps.push((VIRTUAL_VA, IPA_BASE + virtual_off, VIRTUAL_SIZE));
        Layout {
            placed,
            heap_off,
            cache_file_off,
            virtual_off,
            size: round_up(size, 0x4000),
            maps,
        }
    }

    /// The memory offset of guest address `va` as the vCPU whose pages are `vcpu` sees it, if a map holds it: an
    /// address in that vCPU's own pages (its monitor data page, state block or runtime stack) resolves to its copy, every
    /// other through the layout's maps (Sprint 328; the maps alone are vCPU 0's view). A caller with no served vCPU
    /// names vCPU 0's, `VcpuPages::FIRST`.
    pub fn offset(&self, va: u64, vcpu: VcpuPages) -> Option<u64> {
        vcpu.private(va).or_else(|| {
            self.maps
                .iter()
                .find(|(v, _, n)| (*v..v + n).contains(&va))
                .map(|(v, ipa, _)| ipa - IPA_BASE + (va - v))
        })
    }
}

fn read_u64(mem: &[u8], off: u64) -> u64 {
    u64::from_le_bytes(mem[off as usize..off as usize + 8].try_into().unwrap())
}

fn write_u64(mem: &mut [u8], off: u64, v: u64) {
    mem[off as usize..off as usize + 8].copy_from_slice(&v.to_le_bytes());
}

/// The code cache's cursor and its writes (vm_backend 2514-2520, 4401-4402, 4850-4859).
/// Through the view (Sprint 278).
struct CodeCache<'a> {
    mem: ConcurrentGuestMemory<'a>,
}

impl CodeCache<'_> {
    fn cursor(&self) -> u64 {
        self.mem.read_u64(VM_COMPILER + VMC_CURSOR)
    }

    /// Puts `build`'s words at the cursor, advances it, and marks the code as not the guest's in the reconstruction
    /// table: a fault there is the runtime's (`_recon_append([(va, 0)])`).
    fn put(&mut self, build: impl FnOnce(&mut Assembler)) -> Result<u64, GuestError> {
        let off = self.cursor();
        let va = MONITOR_VA + off;
        let mut a = Assembler::new(va);
        build(&mut a);
        let words = a.finish();
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        self.mem.write(off, &bytes);
        self.mem.write_u64(VM_COMPILER + VMC_CURSOR, off + bytes.len() as u64);
        self.recon_append(&[(va, 0)])?;
        Ok(va)
    }

    /// `_recon_append` (vm_backend 4850-4859): (host code VA, x86 address) pairs after the table's entries.
    fn recon_append(&mut self, marks: &[(u64, u64)]) -> Result<(), GuestError> {
        let n = self.mem.read_u64(RUN_TABLE + RECON_COUNT);
        if n + marks.len() as u64 > RECON_ENTRIES {
            return Err(GuestError::Layout("reconstruction table full".into()));
        }
        for (i, (host, guest)) in marks.iter().enumerate() {
            let at = RECON_TABLE + 16 * (n + i as u64);
            self.mem.write_u64(at, *host);
            self.mem.write_u64(at + 8, *guest);
        }
        self.mem.write_u64(RUN_TABLE + RECON_COUNT, n + marks.len() as u64);
        Ok(())
    }
}

/// `_switch_stub` (vm_backend 2650-2701): the thread switch inside the VM. Save the guest registers in the running
/// thread's run-table entry and its vectors in its slot, write the count, and call threads.c `w2m_switch(schedule,
/// stop)` on the runtime's stack; on 1 load the thread it chose and dispatch; on 0 restore and take the exit the stub
/// stands for (a slice's end returns to the block's `hvc #4` in x30, a bridge's hand-over makes `hvc #12`).
/// `timed`: the runtime word's takings timed (Sprint 164), the taking recorded before the guest registers are reloaded
/// (x18, x25 and x26 are reloaded there; x16 holds the entry they come from).
/// The x86 `_init_stub` writes (vm_backend 4002-4021): with `trace` (the trace header's address) the trace closed
/// around the call; DllMain(base, DLL_PROCESS_ATTACH, NULL) under the shadow space; a FALSE return calls `failed`;
/// then RAX = base and a jump through the caller's return address, which module.c writes at +INIT_STUB_SLOT.
pub fn init_stub_code(base: u64, entry: u64, failed: u64, trace: Option<u64>) -> Vec<u8> {
    use guest_runtime::layout::INIT_STUB_SLOT;
    let mut code = Vec::new();
    let trace_word = |code: &mut Vec<u8>, value: u8| {
        if let Some(t) = trace {
            code.extend([0x48, 0xb9]); // mov rcx, the trace header
            code.extend(t.to_le_bytes());
            code.extend([0x48, 0xc7, 0x01, value, 0, 0, 0]); // mov qword [rcx], value
        }
    };
    trace_word(&mut code, 0); // closed
    code.extend([0x48, 0x83, 0xec, 0x20]); // sub rsp, 0x20
    code.extend([0x48, 0xb9]); // mov rcx, instance
    code.extend(base.to_le_bytes());
    code.extend([0xba, 0x01, 0, 0, 0]); // mov edx, DLL_PROCESS_ATTACH
    code.extend([0x45, 0x31, 0xc0]); // xor r8d, r8d: a dynamic load
    code.extend([0x48, 0xb8]); // mov rax, DllMain
    code.extend(entry.to_le_bytes());
    code.extend([0xff, 0xd0]); // call rax
    code.extend([0x48, 0x83, 0xc4, 0x20]); // add rsp, 0x20
    trace_word(&mut code, 1); // open again
    code.extend([0x85, 0xc0]); // test eax, eax
    code.extend([0x75, 0x0c]); // jnz past the failure call
    code.extend([0x48, 0xb8]);
    code.extend(failed.to_le_bytes());
    code.extend([0xff, 0xd0]);
    code.extend([0x48, 0xb8]); // mov rax, the module's handle
    code.extend(base.to_le_bytes());
    let disp = INIT_STUB_SLOT as i64 - (code.len() as i64 + 6);
    code.extend([0xff, 0x25]); // jmp [the caller's return]
    code.extend((disp as i32).to_le_bytes());
    assert!(code.len() as u64 <= INIT_STUB_SLOT);
    code
}

fn switch_stub(a: &mut Assembler, from_slice: bool, switch: u64, dispatch_va: u64, timed: bool) {
    let entry_in_x16 = |a: &mut Assembler| {
        a.emit(&a64::mov_imm(16, MONITOR_VA + MONITOR_DATA));
        a.emit(&[a64::ldr(8, 16, 16, CURRENT_ENTRY as u32)]);
    };
    let registers = |a: &mut Assembler, op: fn(u32, u32, u32, i64) -> u32| {
        for r in [0, 2, 4, 6, 8, 10, 12, 14, 17, 19, 21, 23, 25, 27, 29] {
            a.emit(&[op(r, r + 1, 16, (E_X + 8 * u64::from(r)) as i64)]);
        }
    };
    let vectors_at_x17 = |a: &mut Assembler| {
        a.emit(&[a64::ldr(8, 17, 16, 0x28)]); // E_VSLOT
        a.emit(&a64::mov_imm(18, MONITOR_VA));
        a.emit(&[a64::add(17, 17, 18, a64::LSL, 0)]);
    };
    take_runtime(a, timed); // before the first store to the shared run table
    entry_in_x16(a);
    registers(a, a64::stp);
    vectors_at_x17(a);
    for q in (0..16).step_by(2) {
        a.emit(&[a64::stp_q(q, q + 1, 17, 16 * i64::from(q))]);
    }
    a.emit(&[
        a64::mrs(18, a64::FPCR),
        a64::mrs(25, a64::FPSR),
        a64::stp(18, 25, 17, 256),
    ]);
    a.emit(&count_from_budget());
    a.emit(&a64::mov_imm(16, MONITOR_VA + RUNTIME_STACK + RUNTIME_STACK_SIZE));
    a.emit(&[a64::addi(31, 16, 0)]);
    if from_slice {
        a.emit(&[a64::movz(0, 0, 0), a64::mov(1, 30)]);
    } else {
        a.emit(&a64::mov_imm(16, PROCESS_VA + STATE_OFF));
        a.emit(&[a64::ldr(4, 0, 16, STATE_SCHEDULE), a64::movz(1, 0, 0)]);
    }
    a.emit(&a64::mov_imm(16, switch));
    a.emit(&[a64::blr(16)]);
    let decline = a.label();
    entry_in_x16(a);
    a.branch(|off| a64::cbz(0, off), decline);
    vectors_at_x17(a);
    for q in (0..16).step_by(2) {
        a.emit(&[a64::ldp_q(q, q + 1, 17, 16 * i64::from(q))]);
    }
    a.emit(&[
        a64::ldp(18, 25, 17, 256),
        a64::msr(a64::FPCR, 18),
        a64::msr(a64::FPSR, 25),
    ]);
    if timed {
        record_taking(a, Site::Switch, 18, 25, 26);
    }
    registers(a, a64::ldp);
    unlock_runtime(a); // x16 is not among the registers loaded
    a.branch(a64::b, Target::Va(dispatch_va));
    a.bind(decline);
    if timed {
        record_taking(a, Site::Switch, 18, 25, 26);
    }
    registers(a, a64::ldp);
    unlock_runtime(a);
    a.emit(&[if from_slice { a64::ret() } else { a64::hvc(HVC_SCHEDULE) }]);
}

/// `_slice_stub` (vm_backend 2622-2648): when the count is below SLICE_UNTIL and a further TIME_SLICE stays within
/// RUN_END, raise the limit and x23 and return past the block's `hvc #4`; otherwise, when the run table lets the VM
/// switch, on to the switch stub, else back to the `hvc`.
fn slice_stub(a: &mut Assembler, switch_slice_va: u64) {
    let out = a.label();
    a.emit(&[
        a64::ldp(16, 17, 28, SLICE_UNTIL as i64),
        a64::ldr(8, 18, 28, 8),
        a64::sub(25, 18, REG_BUDGET),
        a64::cmp(25, 16),
    ]);
    a.branch(|off| a64::bcond("hs", off), out);
    a.emit(&a64::mov_imm(25, TIME_SLICE));
    a.emit(&[a64::add(18, 18, 25, a64::LSL, 0), a64::cmp(18, 17)]);
    a.branch(|off| a64::bcond("hi", off), out);
    a.emit(&[
        a64::str(8, 18, 28, 8),
        a64::add(REG_BUDGET, REG_BUDGET, 25, a64::LSL, 0),
        a64::addi(30, 30, 4),
        a64::ret(),
    ]);
    a.bind(out);
    let hvc = a.label();
    a.emit(&a64::mov_imm(16, MONITOR_VA + RUN_TABLE));
    a.emit(&[a64::ldr(8, 16, 16, RT_IN_VM)]);
    a.branch(|off| a64::cbz(16, off), hvc);
    a.branch(a64::b, Target::Va(switch_slice_va));
    a.bind(hvc);
    a.emit(&[a64::ret()]);
}

/// `_entry_stub` (vm_backend 2609-2620): SP at the runtime stack's top, which the miss stub checks, then the dispatcher.
fn entry_stub(a: &mut Assembler, dispatch_va: u64) {
    a.emit(&a64::mov_imm(16, MONITOR_VA + RUNTIME_STACK + RUNTIME_STACK_SIZE));
    a.emit(&[a64::addi(31, 16, 0)]);
    a.branch(a64::b, Target::Va(dispatch_va));
}

/// `_bridge` (vm_backend 3733-3794) for an import with service `symbol` at `service_va`: save the guest GPRs in the
/// state block, pass RCX, RDX, R8, R9 and RSP in x0-x4, call the C service on the runtime stack under the runtime lock,
/// put its result in RAX unless it is void, restore the GPRs, and do RET's pop (the Microsoft x64 convention; AAPCS64
/// keeps x19-x28, so the flag registers survive). A service may set `state.redirect_rip` (the next x86 address instead
/// of the return; RSP keeps the return address) and `state.schedule`: RETRY leaves the call unreturned with RIP at
/// `thunk`; any schedule bit goes to the switch stub. With no service: `hvc #9`. Call tracing (`call_trace`) is not
/// carried yet.
/// `timed`: the runtime word's takings timed (Sprint 164); x1 and x2 are free at the release (x0-x15 reloaded after).
/// call_trace.h's UNTRACED (vm_backend 256-259): functions that read or unwind their caller's context or never return
/// keep a plain bridge.
const UNTRACED: [&str; 16] = [
    "RaiseException",
    "RtlUnwindEx",
    "RtlUnwind",
    "RtlCaptureContext",
    "RtlVirtualUnwind",
    "RtlLookupFunctionEntry",
    "RtlRestoreContext",
    "RtlCaptureStackBackTrace",
    "CaptureStackBackTrace",
    "ExitProcess",
    "ExitThread",
    "FreeLibraryAndExitThread",
    "TerminateProcess",
    "GetProcAddress",
    "SetUnhandledExceptionFilter",
    "UnhandledExceptionFilter",
];

/// `TRACE_WIDE_ARGS` (vm_backend 253): functions whose argument i is a UTF-16 string the trace keeps, bit i.
const TRACE_WIDE_ARGS: [(&str, u8); 1] = [("SetThreadDescription", 1 << 1)];

/// vm_backend 3754-3757 (Sprint 191): with the trace on, a bridge calls `w2m_traced`, but for UNTRACED functions and
/// w2m's own COM methods (`W2m*`, reached through a vtable, not an import); a function whose arguments the trace keeps
/// as strings gets its mask byte. Some(`w2m_traced`'s address) for the traced form.
fn traced_form(
    call_trace: &[String],
    function: &str,
    symbols: &BTreeMap<String, u64>,
    mem: ConcurrentGuestMemory<'_>,
    thunk: u64,
) -> Option<u64> {
    use guest_runtime::layout::{TRACE_OFF, TRACE_THUNKS, TRACE_WIDE_OFF};
    if call_trace.is_empty() || UNTRACED.contains(&function) || function.starts_with("W2m") {
        return None;
    }
    let index = (thunk - THUNK_BASE) / 16;
    if let Some((_, mask)) = TRACE_WIDE_ARGS.iter().find(|(f, _)| *f == function)
        && index < TRACE_THUNKS
    {
        mem.write(MONITOR_SIZE + TRACE_OFF + TRACE_WIDE_OFF + index, &[*mask]);
    }
    symbols.get("w2m_traced").copied()
}

/// The run's clock mode, the monitor's `CLOCK_MODE` word on vCPU 0's page: `process::write` sets it once at the load
/// from the start options (`process.rs` 280-287), before any bridge is built, and the host only reads it after; the
/// mode a bridge's lock is chosen for (Sprint 342, `Service::lock_in`).
fn clock_mode_at_load(mem: ConcurrentGuestMemory<'_>) -> u64 {
    mem.read_u64(VcpuPages::FIRST.monitor + process::CLOCK_MODE)
}

/// The words `code` would emit, branched over (Sprint 342): a `b` past as many words, the rest `UDF #0`, never reached,
/// so the code after lies where it would with them.
fn branched_over(a: &mut Assembler, code: impl FnOnce(&mut Assembler)) {
    let mut probe = Assembler::new(a.here());
    code(&mut probe);
    let words = probe.finish().len();
    let past = a.label();
    a.branch(a64::b, past);
    a.emit(&vec![0; words - 1]);
    a.bind(past);
}

/// The tag a timed bridge writes for its service (Sprint 386's amendment): its thunk's index + 1, 16 bits, so 0 is no
/// service; `service_of_tag` gives the thunk back.
pub fn service_tag(thunk: u64) -> u64 {
    let index = (thunk - pe_loader::THUNK_BASE) / 16 + 1;
    assert!(
        index <= 0xFFFF,
        "thunk {thunk:#x}: past the 16 bits a taking names its service in"
    );
    index
}

/// The thunk a taking's service tag names, None for 0.
pub fn service_of_tag(tag: u64) -> Option<u64> {
    tag.checked_sub(1).map(|i| pe_loader::THUNK_BASE + 16 * i)
}

/// A service's bridge (`_bridge`, vm_backend 3746). `service`: its address, whether it sets RAX, and the lock its call
/// holds (`Service::lock_in`). Change 1's class none (Sprint 342): a call of class none takes no runtime word, and a
/// traced call takes it whatever its class, since `w2m_traced` writes the process-wide trace area. The take's and the
/// release's words are branched over for it, not dropped, so every later bridge and block lies where the frozen host
/// put it: `run_loop.rs`' `qpc_runs_past_its_first_decline_compiling_as_the_python_host` holds each host compile's code
/// address to the Python host's.
fn bridge(
    a: &mut Assembler,
    service: Option<(u64, bool, Lock)>,
    thunk: u64,
    resume_va: u64,
    switch_va: u64,
    timed: bool,
    traced: Option<u64>,
) {
    let Some((service_va, sets_rax, lock)) = service else {
        a.emit(&[a64::hvc(HVC_NO_SERVICE)]);
        return;
    };
    let state = PROCESS_VA + STATE_OFF;
    a.emit(&a64::mov_imm(16, state));
    for i in (0..16).step_by(2) {
        a.emit(&[a64::stp(i, i + 1, 16, 8 * i64::from(i))]);
    }
    a.emit(&[a64::mov(0, 1), a64::mov(1, 2), a64::mov(2, 8), a64::mov(3, 9)]); // x4 = RSP already
    a.emit(&a64::mov_imm(16, MONITOR_VA + RUNTIME_STACK + RUNTIME_STACK_SIZE));
    a.emit(&[a64::addi(31, 16, 0)]);
    // vm_backend 3754-3760 (Sprint 191): a traced call goes through `w2m_traced` (call_trace.c), the service in x5 and
    // the thunk's index in x6
    let target = match traced {
        Some(traced_va) => {
            a.emit(&a64::mov_imm(5, service_va));
            a.emit(&a64::mov_imm(6, (thunk - pe_loader::THUNK_BASE) / 16));
            traced_va
        }
        None => service_va,
    };
    let word = lock == Lock::RuntimeWord || traced.is_some();
    if timed {
        // the service named for the takings inside it, its thunk's index + 1, whatever its class (Sprint 386's
        // amendment; `monitor_code::RUNTIME_SERVICE`); x16 and x18, which the take clobbers already
        a.emit(&a64::mov_imm(16, service_tag(thunk)));
        a.emit(&a64::mov_imm(18, MONITOR_VA + MONITOR_DATA));
        a.emit(&[a64::str(8, 16, 18, crate::monitor_code::RUNTIME_SERVICE as u32)]);
    }
    a.emit(&count_from_budget());
    if word {
        take_runtime(a, timed);
    } else {
        branched_over(a, |a| take_runtime(a, timed));
    }
    a.emit(&a64::mov_imm(16, target));
    a.emit(&[a64::blr(16)]);
    a.emit(&budget_from_count());
    if word {
        release_runtime(a, timed, Site::Bridge, (16, 1, 2));
    } else {
        branched_over(a, |a| release_runtime(a, timed, Site::Bridge, (16, 1, 2)));
    }
    a.emit(&a64::mov_imm(16, state));
    if sets_rax {
        a.emit(&[a64::str(8, 0, 16, 0)]);
    }
    for i in (0..16).step_by(2) {
        a.emit(&[a64::ldp(i, i + 1, 16, 8 * i64::from(i))]);
    }
    let (not_retry, pop, after, to_host) = (a.label(), a.label(), a.label(), a.label());
    a.emit(&[a64::ldr(4, 17, 16, STATE_SCHEDULE)]);
    a.branch(|off| a64::tbz(17, 1, off), not_retry);
    a.emit(&a64::mov_imm(17, thunk)); // RETRY: RIP back at the call, RSP as it is
    a.branch(a64::b, to_host);
    a.bind(not_retry);
    a.emit(&[a64::ldr(8, 17, 16, STATE_REDIRECT)]);
    a.branch(|off| a64::cbz(17, off), pop);
    a.emit(&[a64::str(8, a64::ZR, 16, STATE_REDIRECT)]);
    a.branch(a64::b, after);
    a.bind(pop);
    a.emit(&[a64::ldr(8, 17, 4, 0), a64::addi(4, 4, 8)]);
    a.bind(after);
    a.emit(&[a64::ldr(4, 16, 16, STATE_SCHEDULE)]);
    a.branch(|off| a64::cbnz(16, off), to_host);
    a.branch(a64::b, Target::Va(resume_va));
    a.bind(to_host);
    a.branch(a64::b, Target::Va(switch_va)); // threads.c w2m_switch, or hvc #12
}

/// One traced call (`Guest::trace_record`): whether it has returned, its seq and thread, the calling image's label
/// ("GetProcAddress" for its hook), the DLL and function, eight arguments, the return value and the last error.
pub struct TraceRecord<'a> {
    pub ready: bool,
    pub seq: u64,
    pub tid: u64,
    pub label: &'a str,
    pub dll: &'a str,
    pub function: &'a str,
    pub args: [u64; 8],
    pub ret: u64,
    pub error: u64,
}

/// What call_trace.c recorded at a stop (`Guest::traced`), in `scripts/call_compare.py`'s file forms.
pub struct Traced {
    /// the returned calls, `write_tsv`'s lines
    pub calls: String,
    /// the calls not yet returned, without their return and error
    pub in_flight: String,
    /// the calls the full area left out
    pub dropped: u64,
    /// the kept string arguments, `write_strings`' lines
    pub strings: String,
}

/// The flush a block split calls between making the block invalid and writing its table (Sprint 305): the run loop's
/// run of the requesting vCPU through `FLUSH_STUB`, every vCPU's TLB invalidated; at load, before any vCPU ran, none.
pub type Flush<'a> = &'a mut dyn FnMut() -> Result<(), String>;

/// A program's guest memory, laid out and written up to its first instruction. Its fields are the Load part, written
/// while the guest is built and read after; the mapping, `memory`; the diagnostics; and `served`, the part a served exit
/// writes (`docs/design-run-loop-on-several-vcpus-2026-10-31.md`, "The guest's parts"; Sprint 302).
pub struct Guest {
    pub memory: hypervisor::GuestMemory,
    pub layout: Layout,
    pub ttbr: u64,
    pub code: MonitorCode,
    pub switch_va: u64,
    pub switch_slice_va: u64,
    pub slice_va: u64,
    pub entry_va: u64,
    /// the services and the runtime's symbols, for a bridge made after construction (`make_thunk`, 2920-2924)
    pub services: Vec<Service>,
    pub symbols: BTreeMap<String, u64>,
    /// the program's image as `Modules` holds it (vm_backend 2958-2959): (base, SizeOfImage)
    pub image_range: Option<(u64, u64)>,
    /// the runtime word's takings timed in the monitor code and bridges (`Start::time_runtime_word`, Sprint 164)
    pub time_runtime_word: bool,
    /// with `time_runtime_word`, the timing area's takings drained into the run's records at an exit once it holds
    /// `run::DRAIN_AT` of them, so a run of more takings than the area's `LOCK_TAKINGS` keeps them all (Sprint 386: the
    /// game's batch run); off, the area holds the run's first takings, as `run_measurements` reads them
    pub drain_runtime_word: bool,
    /// the order the DLLs' entries run in (`self.ld.init_order`; Sprint 156)
    pub init_order: Vec<usize>,
    /// what PEB.Ldr is written again from after a late load (`_write_loader_data`; Sprint 205): the program's entry and
    /// every DLL dependencies first (`ld.dependency_order`, which a late load leaves)
    pub image_entry: u64,
    pub dependency_order: Vec<usize>,
    /// the images whose calls call_trace.c records (`Start::call_trace`; Sprint 191)
    pub call_trace: Vec<String>,
    /// the host directory that is C:\w2m\app (`Start::app_root`; Sprint 196)
    pub app_root: Option<std::path::PathBuf>,
    /// the block whose first compile opens the trace (`_trace_from`, vm_backend 2483-2487), 0 for from the start
    pub trace_from: u64,
    /// how the process started: a child's start copies its environment, group and clock (`spawner`; Sprint 197)
    pub start: Start,
    /// the run stops at the 60 s limit (guests and their children, Sprint 197); a child inherits it (Sprint 204)
    pub limited: bool,
    /// one row per host exit, for the comparison with the frozen host's (`w2m-vm --exit-ledger`; Sprint 206)
    pub exit_ledger: Option<crate::exit_ledger::Ledger>,
    /// each in-VM compile judged against the Rust translator's (`w2m-vm --judge-blocks`; Sprint 252)
    pub block_judge: Option<crate::block_judge::BlockJudge>,
    /// where the batch run ends, asked after each host request answered (`w2m-vm --game --log-lines`; Sprint 219)
    pub batch_stop: Option<crate::batch_stop::BatchStop>,
    /// what a parked vCPU waits on, outside the run's lock (Sprint 319): every thread readied notifies it
    pub sched: std::sync::Arc<crate::threads::Sched>,
    /// the objects this process shares through KERNEL 33 (`kernel.py`; Sprint 193) and the process's place in the run's
    /// machine (Sprint 197), behind their own lock beside the run's, `kernel` (Sprint 362; `run::KernelLock`)
    pub kernel: std::sync::Arc<crate::run::KernelLock>,
    /// the part a served exit writes
    pub served: Served,
}

/// The part of a guest a served exit writes after load: the design's 22 Served fields (Sprints 302, 304 and 313; the
/// kernel objects and the link behind `kernel` from Sprint 362), which the run loop's card 2b puts behind a lock taken
/// only under the runtime word.
pub struct Served {
    pub process: ProcessArea,
    /// thunk address -> "DLL!Name": the loader's, then those the COM vtables made
    pub thunks: BTreeMap<u64, String>,
    /// the import thunks by "dll!name" in lower case (`Modules.imports`, vm_backend 2918): the loader's, then those
    /// `import_thunk` makes; not the trace's own nor GetProcAddress's (Sprint 209)
    pub imports: BTreeMap<String, u64>,
    /// GetProcAddress's thunks of system modules by "DLL!Name" as asked (`Modules._thunks`, modules.py 176, 189)
    pub proc_thunks: BTreeMap<String, u64>,
    /// thunk address -> its bridge's address
    pub bridges: BTreeMap<u64, u64>,
    /// the VirtualAlloc arena (vm_backend 2498-2505)
    pub arena: VirtualMemory,
    /// guest_stubs.rs's page, once written (vm_backend 2492)
    pub stub_page: u64,
    /// the guest's standard output, as HOST_WRITE gives it (vm_backend `self.out`, Sprint 155)
    pub stdout: Vec<u8>,
    /// the program's DLLs as `Modules.dlls` holds them (2958): (base, SizeOfImage)
    pub dll_ranges: Vec<(u64, u64)>,
    /// the split tables' next free page (`_next_table`, 2425): `page_descriptor`'s, which thread creation's
    /// `_map_pages` and the host's compiles share (Sprint 156)
    pub next_table: u64,
    /// the threads by id (`self.served.threads`, Sprint 156): the host's own fields; their run table entries are in memory
    pub threads: BTreeMap<u64, crate::threads::Thread>,
    /// the loader's images, the program first (`self.ld.images`): what a created thread's stack, static TLS and attach
    /// stub read (Sprint 156)
    pub images: Vec<pe_loader::Image>,
    /// a late DLL's full path by its lowercase name (`Modules.dll_paths`; Sprint 205)
    pub dll_paths: BTreeMap<String, String>,
    /// the DllMain stub of a DLL LoadLibrary just mapped, the module request's second answer (`_pending_init`,
    /// vm_backend 2381, 3873-3874; Sprint 205); 0: none
    pub pending_init: u64,
    /// GetProcAddress's thunks: untraced ones given while the trace was closed, traced ones its hook gave after
    /// (`_trace_quiet`, `_trace_dynamic`), by "DLL!Name"
    pub trace_quiet: BTreeMap<String, u64>,
    pub trace_dynamic: BTreeMap<String, u64>,
    /// the traced images whose import slots are already on their own thunks (`_trace_bound`)
    pub trace_bound: BTreeSet<String>,
    /// the host's random bytes on the instruction clock, `random.Random(0x5EED)` (vm_backend 2357; Sprint 203); None:
    /// the host's CSPRNG
    pub random: Option<crate::mt19937::Random>,
    /// the process's file system (`self.served.files`, vm_backend; Sprint 204); None: a run with no file-system root
    pub files: Option<crate::file_bridge::FileBridge>,
    /// the service HOST_UNIMPLEMENTED named and the call's return address, read from the saved RSP (`self.served.unimplemented`,
    /// vm_backend 3880-3882), which the record's SERVICE_UNIMPLEMENTED names whatever image made the call (Sprint 219)
    pub unimplemented: Option<(String, u64)>,
    /// the valid blocks `page_descriptor` has made tables (Sprint 304): the run loop resumes the vCPU through
    /// `FLUSH_STUB` while this is ahead of its flushes
    pub splits: u64,
    /// the pages of the vCPU whose exit is served (Sprint 313): set by the run's lock as each served exit takes it
    pub vcpu: VcpuPages,
}

pub use crate::VcpuPages;

/// Guest memory by guest address, for the arena (`_zero`, and the `read` the arena is given, vm_backend 2498-2500).
/// Through the view (Sprint 278): no reference into guest memory. An address resolves as the vCPU whose pages are
/// `vcpu` sees it (Sprint 328; reviewer-3's Low 1 at 328), the served vCPU's where a request builds the view, so a
/// caller that hands it a buffer in a vCPU's own pages reaches that vCPU's.
pub struct GuestView<'a> {
    pub mem: ConcurrentGuestMemory<'a>,
    pub layout: &'a Layout,
    pub vcpu: VcpuPages,
}

impl GuestView<'_> {
    fn at(&self, va: u64) -> u64 {
        self.layout
            .offset(va, self.vcpu)
            .unwrap_or_else(|| panic!("guest address 0x{va:x} is not mapped"))
    }
}

impl GuestPages for GuestView<'_> {
    fn zero(&mut self, va: u64, n: u64) {
        self.mem.write(self.at(va), &vec![0; n as usize]);
    }

    fn read(&self, va: u64, n: u64) -> Vec<u8> {
        let mut out = vec![0; n as usize];
        self.mem.read(self.at(va), &mut out);
        out
    }
}

/// The last unhandled exception the guest runtime recorded: the EXCEPTION_RECORD and the CONTEXT fields it built
/// (vm_backend `exception`, 4173-4195; runtime.h `w2m_exception_area`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exception {
    pub code: u32,
    pub flags: u32,
    pub address: u64,
    pub parameters: u32,
    pub information: [u64; 2],
    pub context_flags: u32,
    pub mxcsr: u32,
    /// CS, DS, ES, FS, GS, SS
    pub segments: [u16; 6],
    pub eflags: u32,
    pub gpr: [u64; 16],
    pub rip: u64,
    pub fltsave_control_word: u16,
    pub fltsave_mxcsr: u32,
    pub xmm: [u128; 16],
}

/// runtime.h 222: "ETIONw2x".
pub const EXCEPTION_MAGIC: u64 = 0x7832_774E_4F49_5445;

/// `memory` whole as a view that makes no reference into it (Sprint 278), for the borrow's life: what the host reads
/// and writes while another vCPU may run goes through it (census D7). It borrows the field alone, so a service may
/// hold it beside a mutable borrow of another field, as the arena's.
pub fn memory_view(memory: &hypervisor::GuestMemory) -> ConcurrentGuestMemory<'_> {
    // SAFETY: the mapping's own pointer, writable, live while `memory` is borrowed; the host makes slices of it only
    // while every vCPU that may write it is stopped, the view's rule
    unsafe { ConcurrentGuestMemory::from_raw_parts(memory.as_ptr(), memory.len()) }
}

/// The gigabytes whose level-2 tables a vCPU's private chain copies (the per-vCPU pages design, "The copied tables
/// after load"; Sprint 315): the monitor area's first and the process area's first. A descriptor written in them after
/// load would not reach the copies, so `page_descriptor` refuses it, naming the range.
fn copied_range(va: u64) -> Option<&'static str> {
    const GIGA: u64 = 1 << 30;
    if (MONITOR_VA..MONITOR_VA + GIGA).contains(&va) {
        Some("in the monitor area's first gigabyte, whose tables each vCPU's private chain copies")
    } else if (PROCESS_VA..PROCESS_VA + GIGA).contains(&va) {
        Some("in the process area's first gigabyte, whose tables each vCPU's private chain copies")
    } else {
        None
    }
}

impl Guest {
    /// `memory_view` of this guest's memory.
    pub fn memory_view(&self) -> ConcurrentGuestMemory<'_> {
        memory_view(&self.memory)
    }

    /// The memory offset of guest address `va` as the served vCPU sees it (Sprint 328): `Layout::offset` with
    /// `served.vcpu`, which the run loop's `serve` sets to the vCPU whose exit is served, so a host request's buffer in
    /// the requesting vCPU's runtime stack is that vCPU's.
    pub fn offset(&self, va: u64) -> Option<u64> {
        self.layout.offset(va, self.served.vcpu)
    }

    /// `VM.__init__`'s memory and code (vm_backend 2382-2424, 2461, 2472-2475, 2506-2508) for `loaded`, with the
    /// runtime `image`, its `services`, and `vm_compiler_symbols`, the stencil table's symbols in its order
    /// (`vm_compiler_symbols`); with the COM vtables (2488, 3078-3093) and the symbol table (2509-2510).
    pub fn new(
        loaded: &Loaded,
        image: &Image,
        services: &[Service],
        start: &Start,
        system_modules: &BTreeSet<String>,
        vm_compiler_symbols: &[String],
    ) -> Result<Guest, GuestError> {
        // the leaf locks timed exactly when the run times the runtime word (Sprint 358): an image built for a timed run
        // in an untimed one, or the other way about, is refused before any memory is made
        let image_timed = image.symbols.contains_key(LOCKS_TIMED_SYMBOL);
        if image_timed != start.time_runtime_word {
            return Err(GuestError::Layout(format!(
                "the runtime image's leaf locks are {} and the run's runtime word {}: build it with \
                 guest::runtime_defines_for",
                if image_timed { "timed" } else { "not timed" },
                if start.time_runtime_word { "timed" } else { "not timed" }
            )));
        }
        let layout = Layout::new(loaded, start.host_range.is_some());
        let mut memory = match start.memory_fd {
            // a child's: the supervisor's unlinked file, sized here and mapped shared (Sprint 197)
            Some(fd) => {
                use std::os::fd::FromRawFd;
                let file = std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(fd) });
                file.set_len(layout.size).map_err(GuestError::Memory)?;
                hypervisor::GuestMemory::shared(fd, layout.size as usize).map_err(GuestError::Memory)?
            }
            None => hypervisor::GuestMemory::new(layout.size as usize).map_err(GuestError::Memory)?,
        };
        // load time, no vCPU yet: a slice is sound (the design's choice 1)
        let mem = memory.as_mut_slice();
        for &(i, off) in &layout.placed {
            let r = &loaded.memory.regions[i];
            mem[off as usize..off as usize + r.data.len()].copy_from_slice(&r.data);
        }
        for (va, data) in &image.segments {
            let off = (va - MONITOR_VA) as usize;
            mem[off..off + data.len()].copy_from_slice(data);
        }
        let process_area = {
            let (monitor, rest) = mem.split_at_mut(MONITOR_SIZE as usize);
            let (process, rest) = rest.split_at_mut(PROCESS_SIZE as usize);
            let heap_start = (layout.heap_off - MONITOR_SIZE - PROCESS_SIZE) as usize;
            let heap = &mut rest[heap_start..heap_start + PARAMETERS_ROOM as usize];
            process::write(&mut Areas { monitor, process, heap }, loaded, start, system_modules)
                .map_err(GuestError::Process)?
        };
        let (ttbr, _) = write_translation_tables(mem, &layout.maps).map_err(GuestError::Tables)?;
        if layout.cache_file_off.is_some() {
            // the installer only reads the file (card 5's I): its blocks read-only
            for va in (CACHE_FILE_VA..CACHE_FILE_VA + CACHE_FILE_SIZE).step_by(BLOCK as usize) {
                let at =
                    crate::tables::block_descriptor(mem, va).expect("Layout::new maps the cache file in 2 MB blocks");
                write_u64(mem, at, read_u64(mem, at) | AP_READ_ONLY);
            }
        }
        write_u64(mem, VM_COMPILER + VMC_CURSOR, CODE_CACHE);
        let timed = start.time_runtime_word;
        let timing = monitor_code::Timing {
            runtime_word: timed,
            compile: start.time_compile,
            instructions_at_compile: start.instructions_at_compile,
        };
        let code = monitor_code::write(
            mem,
            &image.symbols,
            monitor_code::Options {
                timing,
                host_range: start.host_range,
                install_in_vm: start.install_in_vm,
                // one vCPU keeps the frozen host's dispatcher, its words and its miss stub's address (Sprint 346)
                isb_before_entry: start.vcpus > 1,
            },
        );
        let switch = image.symbols["w2m_switch"];
        // the cache's view from the mapping, not from the load's slice (Sprint 292), whose last use is above
        let mut cache = CodeCache {
            mem: memory_view(&memory),
        };
        let clock_mode = clock_mode_at_load(cache.mem);
        let switch_va = cache.put(|a| switch_stub(a, false, switch, code.dispatch_va, timed))?;
        let switch_slice_va = cache.put(|a| switch_stub(a, true, switch, code.dispatch_va, timed))?;
        let thunks = loaded.thunks.clone();
        // `imports` (vm_backend 2918): the loader's thunks by their lowercase names
        let imports: BTreeMap<String, u64> = thunks.iter().map(|(t, n)| (n.to_lowercase(), *t)).collect();
        let mut bridges = BTreeMap::new();
        let mut bind = |cache: &mut CodeCache<'_>, thunk: u64, name: &str| -> Result<(), GuestError> {
            let (dll, function) = name.split_once('!').unwrap_or((name, ""));
            let service = service_for(services, dll, function)
                .map(|s| (image.symbols[&s.symbol], s.sets_rax, s.lock_in(clock_mode)));
            let traced = traced_form(&start.call_trace, function, &image.symbols, cache.mem, thunk);
            let va = cache.put(|a| bridge(a, service, thunk, code.dispatch_va, switch_va, timed, traced))?;
            bridges.insert(thunk, va);
            Ok(())
        };
        for (&thunk, name) in &loaded.thunks {
            bind(&mut cache, thunk, name)?;
        }
        // the trace's own thunks, the COM vtables', then the slice and entry stubs, in the Python's `__init__` order
        // (2480-2508): `with_trace` makes them (Sprint 209)
        for (i, name) in vm_compiler_symbols.iter().enumerate() {
            let va = *image.symbols.get(name).ok_or_else(|| {
                GuestError::Layout(format!("the stencil table names {name}, which the runtime lacks"))
            })?;
            cache.mem.write_u64(VM_COMPILER + VMC_SYMBOLS + 8 * i as u64, va);
        }
        // the arena (2498-2505): the program's images, the main stack, the heap, every mapped range and the thunks'
        // 4 GB, and each writable image page as loaded
        let images = if loaded.images.is_empty() {
            loaded.image.iter().map(|p| (p.image_base, p.clone())).collect()
        } else {
            loaded.images.iter().map(|i| (i.base, i.pe.clone())).collect()
        };
        let mut arena = VirtualMemory::new(VIRTUAL_VA, VIRTUAL_SIZE, images);
        arena.stack = Some(process_area.stack);
        arena.heap = Some((guest_runtime::layout::HEAP_VA, HEAP_SIZE));
        arena.mapped = layout.maps.iter().map(|(va, _, size)| (*va, *size)).collect();
        arena.mapped.push((THUNK_BASE, 1 << 32));
        arena.snapshot(&GuestView {
            mem: memory_view(&memory),
            layout: &layout,
            vcpu: VcpuPages::FIRST, // at load, before any vCPU runs
        });
        Guest {
            memory,
            layout,
            ttbr,
            code,
            switch_va,
            switch_slice_va,
            slice_va: 0,
            entry_va: 0,
            services: services.to_vec(),
            symbols: image.symbols.clone(),
            image_range: loaded.image.as_ref().map(|p| (p.image_base, p.size_of_image as u64)),
            time_runtime_word: timed,
            drain_runtime_word: false,
            init_order: loaded.init_order.clone(),
            image_entry: loaded.image_entry,
            dependency_order: loaded.dependency_order.clone(),
            call_trace: start.call_trace.clone(),
            app_root: start.app_root.clone(),
            trace_from: 0,
            start: start.clone(),
            limited: false,
            exit_ledger: None,
            block_judge: None,
            batch_stop: None,
            sched: Default::default(),
            kernel: Default::default(),
            served: Served {
                process: process_area,
                thunks,
                imports,
                proc_thunks: BTreeMap::new(),
                bridges,
                arena,
                stub_page: 0,
                stdout: Vec::new(),
                dll_ranges: loaded
                    .images
                    .iter()
                    .skip(1)
                    .map(|d| (d.base, d.pe.size_of_image as u64))
                    .collect(),
                next_table: SPLIT_TABLES,
                threads: BTreeMap::new(),
                images: loaded.images.clone(),
                dll_paths: BTreeMap::new(),
                pending_init: 0,
                trace_quiet: BTreeMap::new(),
                trace_dynamic: BTreeMap::new(),
                trace_bound: BTreeSet::new(),
                random: start.instruction_clock.map(|_| crate::mt19937::Random::new(0x5EED)),
                files: None,
                unimplemented: None,
                splits: 0,
                vcpu: VcpuPages::FIRST,
            },
        }
        .with_trace(start)
    }

    /// The trace's start (vm_backend 2480-2487, 2508; Sprint 191): the traced images' slots on their own thunks, and,
    /// with `call_trace_from`, the trace closed until that export's block is first compiled, its address given to the
    /// VM's compiler (`VMC_EXIT + 16`), which leaves that block to the host.
    fn with_trace(mut self, start: &Start) -> Result<Guest, GuestError> {
        use guest_runtime::layout::TRACE_OFF;
        self.trace_ranges()?;
        if let Some(from) = &start.call_trace_from {
            let (dll, export) = from.split_once('!').unwrap_or((from, ""));
            let image = self
                .served
                .images
                .iter()
                .find(|im| im.name.eq_ignore_ascii_case(dll))
                .ok_or_else(|| GuestError::Layout(format!("the trace opens at {from}, whose image is not loaded")))?;
            let at = image
                .export(export)
                .ok()
                .flatten()
                .ok_or_else(|| GuestError::Layout(format!("the trace opens at {from}, which is not exported")))?;
            self.trace_from = at;
            // load time (`Guest::new` calls `with_trace`), no vCPU yet: a slice is sound
            let mem = self.memory.as_mut_slice();
            mem[(MONITOR_SIZE + TRACE_OFF) as usize..(MONITOR_SIZE + TRACE_OFF + 8) as usize].fill(0);
        }
        self.com_vtables()?;
        // the slice and entry stubs after every bridge, then the VM compiler's exits (vm_backend 2506-2508): the
        // dispatcher, the slice stub, the block that opens the trace (0: from the start)
        let (switch_slice_va, dispatch_va) = (self.switch_slice_va, self.code.dispatch_va);
        let mut cache = CodeCache {
            mem: crate::guest::memory_view(&self.memory),
        };
        self.slice_va = cache.put(|a| slice_stub(a, switch_slice_va))?;
        self.entry_va = cache.put(|a| entry_stub(a, dispatch_va))?;
        // the installer last, the miss stub reaching it through `VMC_INSTALLER` (Sprint 263): placed before the slice
        // stub it moved the stub, whose address every cached block embeds and the cache's key hashes
        let installer = if start.host_range.is_some() && start.install_in_vm {
            cache.put(monitor_code::installer)?
        } else {
            0
        };
        // load time, no vCPU yet: a slice is sound
        let mem = self.memory.as_mut_slice();
        write_u64(mem, VM_COMPILER + monitor_code::VMC_INSTALLER, installer);
        write_u64(mem, VM_COMPILER + VMC_EXIT, dispatch_va);
        write_u64(mem, VM_COMPILER + VMC_EXIT + 8, self.slice_va);
        write_u64(mem, VM_COMPILER + VMC_EXIT + 16, self.trace_from);
        Ok(self)
    }

    /// `_com_vtables` (3078-3085): each COM class's vtable in the runtime image filled with its methods' thunks, each an
    /// import thunk (`_import_thunk`, 3087-3092) with its bridge; made after the trace's own thunks (`_trace_ranges`,
    /// 2480, before `_com_vtables`, 2488), so each thunk's address is the frozen host's (Sprint 209: made before them,
    /// the 54 COM thunks moved the traced image's 490 own thunks, and the exit ledger's site column parted at the
    /// game's first exit).
    fn com_vtables(&mut self) -> Result<(), GuestError> {
        for (symbol, dll, prefix, dxgi, methods) in COM_VTABLES {
            let at = self.symbols[symbol] - MONITOR_VA;
            let all = if dxgi { &DXGI_OBJECT[..] } else { &[][..] }.iter().chain(methods);
            for (i, method) in all.enumerate() {
                let thunk = self.import_thunk(&format!("{dll}!{prefix}{method}"))?;
                // load time (`with_trace` calls `com_vtables`), no vCPU yet: a slice is sound
                write_u64(self.memory.as_mut_slice(), at + 8 * i as u64, thunk);
            }
        }
        Ok(())
    }

    /// The cache file's bytes into its read-only region at `CACHE_FILE_VA` (Sprint 261; card 5's I), the rest of the
    /// region left zero. Err when the guest was built without the region, or the file is larger than it.
    pub fn place_cache_file(&mut self, bytes: &[u8]) -> Result<(), String> {
        let off = self
            .layout
            .cache_file_off
            .ok_or("the guest has no cache file region: its start set no host range")?;
        if bytes.len() as u64 > CACHE_FILE_SIZE {
            return Err(format!(
                "the cache file's {} bytes exceed its region's {CACHE_FILE_SIZE}",
                bytes.len()
            ));
        }
        let s = crate::cache_file::sections(bytes)?;
        // load time (`w2m-vm` places the file before the run loop starts), no vCPU yet: a slice is sound
        let mem = self.memory.as_mut_slice();
        mem[off as usize..off as usize + bytes.len()].copy_from_slice(bytes);
        // where the installer finds the file's tables (Sprint 263)
        for (slot, value) in [
            (monitor_code::VMC_CACHE_BASE, s.base),
            (monitor_code::VMC_CACHE_BLOCKS, CACHE_FILE_VA + s.blocks),
            (monitor_code::VMC_CACHE_NBLOCKS, s.nblocks),
            (monitor_code::VMC_CACHE_WORDS, CACHE_FILE_VA + s.words),
            (monitor_code::VMC_CACHE_MARKS, CACHE_FILE_VA + s.marks),
            (monitor_code::VMC_CACHE_FIXUPS, CACHE_FILE_VA + s.fixups),
        ] {
            write_u64(mem, VM_COMPILER + slot, value);
        }
        Ok(())
    }

    /// `_page_descriptor` (4507-4533): the memory offset of the level-3 descriptor that maps page `va`, a 1 GB or 2 MB
    /// block over it split into the next level's 512 descriptors with the block's attributes; 0 when nothing maps it.
    /// One vCPU: no private regions.
    pub fn page_descriptor(&mut self, va: u64, flush: Flush<'_>) -> Result<u64, String> {
        if let Some(why) = copied_range(va) {
            return Err(format!("0x{va:x}: {why}"));
        }
        let mem = memory_view(&self.memory);
        let mut off = TRANSLATION_TABLES;
        for (level, shift) in [(0u32, 39u32), (1, 30), (2, 21)] {
            let at = off + 8 * ((va >> shift) & 0x1FF);
            let mut desc = mem.read_u64(at);
            if desc & 1 == 0 {
                return Ok(0);
            }
            if desc & 2 == 0 {
                // a block: split it; never a level-0 or level-1 block under the private roots 0xFE and 0xFF, whose
                // level-1 tables each vCPU's chain copies (Sprint 315)
                if level < 2 && va >> 39 >= 0xFE {
                    return Err(format!(
                        "0x{va:x}: a level-{level} block under a private root split after load"
                    ));
                }
                let size = 1u64 << shift;
                let base = desc & 0x0000_FFFF_FFFF_F000 & !(size - 1);
                let attributes = desc & !0x0000_FFFF_FFFF_F000 & !0x3;
                let new = self.served.next_table;
                if new + PAGE > SPLIT_TABLES + SPLIT_TABLES_SIZE {
                    return Err("stage-1 split table area full".into());
                }
                self.served.next_table += PAGE;
                let low = if level == 2 { 0x3 } else { 0x1 }; // pages at level 3, blocks at level 2
                for i in 0..512u64 {
                    mem.write_u64(new + 8 * i, (base + i * (size >> 9)) | attributes | low);
                }
                // A change of block size needs break-before-make, the vCPU reporting BBM 0 (Sprint 303), in the Arm
                // order, with every other vCPU stopped: the block invalid, every vCPU's TLB flushed (`flush`, the run
                // loop's run of this vCPU through `FLUSH_STUB`), then the table, its descriptors before the entry that
                // points at them for a walker on another vCPU (Sprint 281), the entry last (Sprint 305; the design's
                // precondition 4)
                mem.atomic_u64(at)
                    .store(desc & !1, std::sync::atomic::Ordering::Release);
                flush()?;
                desc = (IPA_BASE + new) | 0x3;
                mem.atomic_u64(at).store(desc, std::sync::atomic::Ordering::Release);
                self.served.splits += 1;
            }
            off = (desc & 0x0000_FFFF_FFFF_F000) - IPA_BASE;
        }
        Ok(off + 8 * ((va >> 12) & 0x1FF))
    }

    /// `_map_pages` (3152-3159): the pages [start, end) mapped or unmapped in the stage-1 tables (the descriptor's
    /// valid bit). The guest runtime flushes the TLB after the request that changed them.
    pub fn map_pages(&mut self, start: u64, end: u64, valid: bool, flush: Flush<'_>) -> Result<(), String> {
        let mut page = start;
        while page < end {
            let at = self.page_descriptor(page, &mut *flush)?;
            if at != 0 {
                // one atomic store: a walker on another vCPU reads the whole descriptor; the runtime then invalidates
                // the TLB on every vCPU (`runtime.h` 331-335)
                let word = memory_view(&self.memory).atomic_u64(at);
                let desc = word.load(std::sync::atomic::Ordering::Relaxed);
                word.store(
                    if valid { desc | 1 } else { desc & !1 },
                    std::sync::atomic::Ordering::Release,
                );
            }
            page += PAGE;
        }
        Ok(())
    }

    /// vCPU `k`'s private chain (`k` from 1; the per-vCPU pages design, form B; Sprint 315): in its `VCPU_STRIDE` slot of
    /// the monitor area, its 19 pages, the monitor data page, the state block, the 16 runtime stack pages and, from
    /// Sprint 387, the transport page (the 19th, `slot + 18 * PAGE`, mapped at `PROCESS_VA + TRANSPORT_OFF`; card 1 of
    /// `docs/design-host-requests-off-the-runtime-word-2026-11-26.md`), at the same guest addresses as vCPU 0's, the
    /// first two copied from vCPU 0's with the set-once words; the transport page holds none, `w2m_host` writing each
    /// request whole before its `hvc #8`. Then its own level-0 table and each table on the walk to those pages, a copy
    /// of the shared table, or a 2 MB block expanded into its pages with the block's attributes, the vCPU's leaves put
    /// in; the transport page lies in the state block's 2 MB, so it adds no table. Every other entry is the shared
    /// table's, so every other address maps as on vCPU 0. Made before any run of vCPU `k`, with the tables vCPU 0 walks
    /// unchanged. The `TTBR0_EL1` value, the table's base with CnP 0, and the vCPU's pages.
    pub fn private_chain(&self, k: u64) -> Result<(u64, VcpuPages), String> {
        use guest_runtime::layout::{MAX_VCPUS, VCPU_AREA, VCPU_STRIDE};
        const TABLES: u64 = 8;
        if k == 0 || k >= MAX_VCPUS {
            return Err(format!("vCPU {k}: a private chain is for vCPUs 1 to {}", MAX_VCPUS - 1));
        }
        let mem = memory_view(&self.memory);
        let slot = VCPU_AREA + k * VCPU_STRIDE;
        let stack_pages = RUNTIME_STACK_SIZE / PAGE;
        let pages = VcpuPages {
            index: k,
            monitor: slot,
            state: slot + PAGE,
            stack: slot + 2 * PAGE,
            transport: slot + (2 + stack_pages) * PAGE,
        };
        // the private pages: (guest address, memory offset); the first two start as vCPU 0's
        let mut private = vec![
            (MONITOR_VA + MONITOR_DATA, pages.monitor),
            (PROCESS_VA + STATE_OFF, pages.state),
        ];
        private.extend((0..stack_pages).map(|i| (MONITOR_VA + RUNTIME_STACK + i * PAGE, slot + (2 + i) * PAGE)));
        private.push((PROCESS_VA + TRANSPORT_OFF, pages.transport));
        let mut page = vec![0u8; PAGE as usize];
        for (from, to) in [
            (VcpuPages::FIRST.monitor, pages.monitor),
            (VcpuPages::FIRST.state, pages.state),
        ] {
            mem.read(from, &mut page);
            mem.write(to, &page);
        }
        // the tables, after the pages, each made once: (level, the address bits above the level's reach) -> offset
        let first_table = pages.transport + PAGE;
        if first_table + TABLES * PAGE > slot + VCPU_STRIDE {
            return Err(format!("vCPU {k}: {TABLES} tables after its pages outgrow its slot"));
        }
        let mut made: BTreeMap<(u32, u64), u64> = BTreeMap::new();
        let mut count = 0u64;
        let mut table = |source: Option<u64>, block: Option<(u64, u64, u64)>| -> Result<u64, String> {
            if count == TABLES {
                return Err(format!("vCPU {k}: more than {TABLES} private tables"));
            }
            let at = first_table + count * PAGE;
            count += 1;
            for i in 0..512u64 {
                let entry = match (source, block) {
                    (Some(s), _) => mem.read_u64(s + 8 * i),
                    // a 2 MB block expanded: its 512 pages with its attributes
                    (None, Some((base, attributes, step))) => (base + i * step) | attributes | 0x3,
                    (None, None) => 0,
                };
                mem.write_u64(at + 8 * i, entry);
            }
            Ok(at)
        };
        let root = table(Some(TRANSLATION_TABLES), None)?;
        made.insert((0, 0), root);
        for &(va, to) in &private {
            let (mut shared, mut own) = (Some(TRANSLATION_TABLES), root);
            for (level, shift) in [(0u32, 39u32), (1, 30), (2, 21)] {
                let index = (va >> shift) & 0x1FF;
                let desc = match shared {
                    Some(s) => mem.read_u64(s + 8 * index),
                    None => mem.read_u64(own + 8 * index),
                };
                if desc & 1 == 0 {
                    return Err(format!("vCPU {k}: 0x{va:x} is not mapped at level {level}"));
                }
                let key = (level + 1, va >> shift);
                let child = match made.get(&key) {
                    Some(&c) => c,
                    None => {
                        let c = if desc & 2 != 0 {
                            table(Some((desc & 0x0000_FFFF_FFFF_F000) - IPA_BASE), None)?
                        } else if level == 2 {
                            let base = desc & 0x0000_FFFF_FFFF_F000 & !(BLOCK - 1);
                            table(None, Some((base, desc & !0x0000_FFFF_FFFF_F000 & !0x3, PAGE)))?
                        } else {
                            return Err(format!("vCPU {k}: 0x{va:x} lies in a level-{level} block"));
                        };
                        made.insert(key, c);
                        mem.write_u64(own + 8 * index, (IPA_BASE + c) | 0x3);
                        c
                    }
                };
                shared = (desc & 2 != 0).then(|| (desc & 0x0000_FFFF_FFFF_F000) - IPA_BASE);
                own = child;
            }
            let leaf = own + 8 * ((va >> 12) & 0x1FF);
            let desc = mem.read_u64(leaf);
            mem.write_u64(leaf, (IPA_BASE + to) | (desc & !0x0000_FFFF_FFFF_F000));
        }
        Ok((IPA_BASE + root, pages))
    }

    /// The memory offset of the process area's `off` (`_process`).
    fn process_off(off: u64) -> usize {
        (MONITOR_SIZE + off) as usize
    }

    /// The Windows call a service stopped in (Sprint 210): the return address at the guest's saved RSP (the state
    /// block's slot 4, as vm_backend 3804-3805 reads it), and the function it called when the instruction before it is
    /// `call [rip+disp32]` (FF 15) through an import slot holding one of the thunks; None when RSP is unmapped. The
    /// frozen host names the refusal's words as the service, where vocabulary 0.12 names "DLL!Function"; the name is
    /// read here instead, the words kept when the call does not resolve. Only `call [rip+disp32]` resolves: a call
    /// through a register or a jump into a thunk gives no name (reviewer-3's Low 3 of its review of Sprint 211), and
    /// `record::RunEnd::of` trusts a name only when the stopping thread has that call in flight.
    pub fn called_service(&self) -> Option<(u64, Option<String>)> {
        self.called_service_on(self.served.vcpu)
    }

    /// `called_service` on the vCPU whose own pages are `pages`: its state block's RSP, each address read as that vCPU
    /// reaches it (Sprint 368).
    pub fn called_service_on(&self, pages: crate::VcpuPages) -> Option<(u64, Option<String>)> {
        let mem = self.memory_view();
        let word = |at: u64| mem.read_u64(at);
        let offset = |va: u64| self.layout.offset(va, pages);
        let rsp = word(pages.state + 8 * 4);
        let ret = word(offset(rsp)?);
        let name = (|| {
            let at = offset(ret.checked_sub(6)?)?;
            if at + 6 > mem.len() as u64 {
                return None;
            }
            let mut call = [0u8; 6];
            mem.read(at, &mut call);
            if call[..2] != [0xff, 0x15] {
                return None;
            }
            let disp = i32::from_le_bytes(call[2..6].try_into().unwrap());
            let slot = ret.wrapping_add_signed(i64::from(disp));
            let thunk = word(offset(slot)?);
            self.served.thunks.get(&thunk).cloned()
        })();
        Some((ret, name))
    }

    /// The thread and the call the run's stop names (Sprint 368; Sprint 367's open item): the current thread and
    /// `called_service_on` of the vCPU whose stop is the run's (`Outcome::stopped_on`). After a run on several vCPUs the
    /// vCPU served last (`served.vcpu`) may be another, running another thread; a stop no vCPU made (the time limit)
    /// names that last-served vCPU, as every stop did before. On one vCPU both are vCPU 0.
    pub fn stopping_thread(&self, out: &crate::run::Outcome) -> (u64, Option<(u64, Option<String>)>) {
        let pages = out.stopped_on.unwrap_or(self.served.vcpu);
        (
            crate::threads::current_tid_on(self, pages),
            self.called_service_on(pages),
        )
    }

    /// `_import_thunk` (3087-3092) with `make_thunk` (2920-2924): the thunk `name` ("KERNEL32.dll!Name") has, or a new
    /// one after the others with its bridge.
    pub fn import_thunk(&mut self, name: &str) -> Result<u64, GuestError> {
        // `m.imports.get(key) or m.make_thunk(name)` over the import thunks only, not every thunk of the name (Sprint
        // 209: matching the trace's own or GetProcAddress's thunks, the Rust host made 11 fewer after mono's load)
        let key = name.to_lowercase();
        if let Some(t) = self.served.imports.get(&key) {
            return Ok(*t);
        }
        let t = self.make_thunk(name)?;
        self.served.imports.insert(key, t);
        Ok(t)
    }

    /// `make_thunk` (2920-2924): a new thunk after the others, with its bridge, whatever thunks the name has already
    /// (a traced image's own slots and GetProcAddress's hook each need one of their own; Sprint 191).
    pub fn make_thunk(&mut self, name: &str) -> Result<u64, GuestError> {
        let thunk = THUNK_BASE + 16 * self.served.thunks.len() as u64;
        self.served.thunks.insert(thunk, name.to_string());
        let (dll, function) = name.split_once('!').unwrap_or((name, ""));
        let clock_mode = clock_mode_at_load(memory_view(&self.memory));
        let service = service_for(&self.services, dll, function)
            .map(|s| (self.symbols[&s.symbol], s.sets_rax, s.lock_in(clock_mode)));
        let (dispatch_va, switch_va, timed) = (self.code.dispatch_va, self.switch_va, self.time_runtime_word);
        let traced = traced_form(
            &self.call_trace,
            function,
            &self.symbols,
            memory_view(&self.memory),
            thunk,
        );
        let mut cache = CodeCache {
            mem: crate::guest::memory_view(&self.memory),
        };
        let va = cache.put(|a| bridge(a, service, thunk, dispatch_va, switch_va, timed, traced))?;
        self.served.bridges.insert(thunk, va);
        Ok(thunk)
    }

    /// The owner byte of `thunk` in the trace header (call_trace.c `owner`): 1 + a traced image, 1 + TRACE_DYNAMIC for
    /// GetProcAddress's hook, 0xFF for never; thunks past the first TRACE_THUNKS have none.
    fn trace_owner(&mut self, thunk: u64, owner: u8) {
        use guest_runtime::layout::{TRACE_OFF, TRACE_OWNER_OFF, TRACE_THUNKS};
        let index = (thunk - THUNK_BASE) / 16;
        if index < TRACE_THUNKS {
            self.memory_view()
                .write(MONITOR_SIZE + TRACE_OFF + TRACE_OWNER_OFF + index, &[owner]);
        }
    }

    /// `_trace_ranges` (4097-4120; Sprint 191): each traced image's range in the trace header as it is mapped, and its
    /// import slots on thunks of their own, owner 1 + the image, as tools/jit_capture points each hooked image's slots at
    /// its own thunks; a slot bound to a game DLL's export (no Windows hook there) stays.
    pub fn trace_ranges(&mut self) -> Result<(), GuestError> {
        use guest_runtime::layout::TRACE_OFF;
        for (i, name) in self.call_trace.clone().iter().enumerate() {
            let Some(image) = self
                .served
                .images
                .iter()
                .find(|im| im.name.eq_ignore_ascii_case(name))
                .cloned()
            else {
                continue;
            };
            let (base, end) = (image.base, image.base + u64::from(image.pe.size_of_image));
            let at = MONITOR_SIZE + TRACE_OFF + 40 + 16 * i as u64;
            let mem = self.memory_view();
            mem.write_u64(at, base);
            mem.write_u64(at + 8, end);
            if self.served.trace_bound.contains(&name.to_lowercase()) {
                continue;
            }
            self.served.trace_bound.insert(name.to_lowercase());
            for &slot in image.pe.iat.keys() {
                let va = base + u64::from(slot);
                let off = self
                    .offset(va)
                    .ok_or_else(|| GuestError::Layout(format!("{name}'s import slot 0x{va:x} is not mapped")))?;
                let held = self.memory_view().read_u64(off);
                let Some(key) = self.served.thunks.get(&held).cloned() else {
                    continue;
                };
                let own = self.make_thunk(&key)?;
                self.memory_view().write_u64(off, own);
                self.trace_owner(own, i as u8 + 1);
            }
        }
        Ok(())
    }

    /// `_traced_proc` (4062-4095; Sprint 191): GetProcAddress's answer as the capture's process sees it. With the trace
    /// closed, a thunk of its own marked never traced; with it open and the caller (the return address at the saved
    /// RSP) inside a traced image, a thunk of its own with the GetProcAddress label; another caller's, the shared one.
    pub fn traced_proc(&mut self, va: u64) -> Result<u64, GuestError> {
        use guest_runtime::layout::{TRACE_DYNAMIC, TRACE_OFF};
        if self.call_trace.is_empty() {
            return Ok(va);
        }
        let Some(key) = self.served.thunks.get(&va).cloned() else {
            return Ok(va);
        };
        let t = MONITOR_SIZE + TRACE_OFF;
        let word = |mem: ConcurrentGuestMemory<'_>, at: u64| mem.read_u64(at);
        if word(self.memory_view(), t) != 0 {
            let mem = self.memory_view();
            let rsp = word(mem, self.served.vcpu.state + 8 * 4);
            // the Python's `self.mem.read(rsp, 8)` raises on an unmapped RSP (Sprint 194; reviewer-2's Low 1)
            let caller = match self.offset(rsp) {
                Some(off) => word(mem, off),
                None => {
                    return Err(GuestError::Layout(format!(
                        "GetProcAddress's saved RSP {rsp:#x} is not mapped"
                    )));
                }
            };
            let traced_caller = (0..2).any(|i| {
                let (lo, hi) = (word(mem, t + 40 + 16 * i), word(mem, t + 48 + 16 * i));
                lo <= caller && caller < hi
            });
            if !traced_caller {
                return Ok(va);
            }
            if let Some(hooked) = self.served.trace_dynamic.get(&key) {
                return Ok(*hooked);
            }
            let hooked = self.make_thunk(&key)?;
            self.served.trace_dynamic.insert(key, hooked);
            self.trace_owner(hooked, 1 + TRACE_DYNAMIC);
            return Ok(hooked);
        }
        if let Some(quiet) = self.served.trace_quiet.get(&key) {
            return Ok(*quiet);
        }
        let quiet = self.make_thunk(&key)?;
        self.served.trace_quiet.insert(key, quiet);
        self.trace_owner(quiet, 0xFF);
        Ok(quiet)
    }

    /// The trace area at a stop, read once (Sprint 217; reviewer-3's Low 3 of its review of Sprints 212-214: the strings
    /// were read by a second reader whose count nothing bounded): the calls, the calls in flight, the count the full
    /// area left out, and the string arguments. A count past the area's (the records' `capacity`, the strings'
    /// `W2M_TRACE_STRINGS`) is an error, not a read past it.
    pub fn traced(&self) -> Result<Traced, String> {
        let (calls, in_flight, dropped) = self.traced_calls()?;
        Ok(Traced {
            calls,
            in_flight,
            dropped,
            strings: self.traced_strings()?,
        })
    }

    /// `traced_strings` (vm_backend 4149-4161; Sprint 214): the string arguments call_trace.c kept, in the capture's
    /// `<capture>.strings.tsv` form, one line each: seq, argument, the text with ASCII as is and every other unit as
    /// `\uXXXX` (`scripts/call_compare.py` `write_strings`). The comparison against Windows names the game's threads by
    /// them (SetThreadDescription).
    fn traced_strings(&self) -> Result<String, String> {
        use guest_runtime::layout::{TRACE_OFF, TRACE_STRING, TRACE_STRINGS, TRACE_STRINGS_OFF};
        let mem = self.memory_view();
        let t = MONITOR_SIZE + TRACE_OFF + TRACE_STRINGS_OFF;
        let word = |at: u64| mem.read_u64(at);
        let count = word(t);
        if count > TRACE_STRINGS {
            return Err(format!("the trace holds {count} strings, past its {TRACE_STRINGS}"));
        }
        let mut out = String::new();
        for k in 0..count {
            let at = t + 16 + TRACE_STRING * k;
            let (seq, arg) = (word(at), word(at + 8));
            let mut units = [0u8; 120];
            mem.read(at + 16, &mut units);
            let text: String = units
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .take_while(|&u| u != 0)
                .map(|u| {
                    if (0x20..0x7F).contains(&u) {
                        char::from(u as u8).to_string()
                    } else {
                        format!("\\u{u:04x}")
                    }
                })
                .collect();
            out += &format!("{seq}\t{arg}\t{text}\n");
        }
        Ok(out)
    }

    /// `traced_calls` (4133-4147; Sprint 191): the calls call_trace.c recorded, in `scripts/call_compare.py`
    /// `write_tsv`'s form (seq, tid, label, DLL, function, eight arguments, return value and last error, hex but for
    /// seq, tid and the error), and the count the full area left out.
    ///
    /// From Sprint 194 (reviewer-2's Medium 2 and Low 1 of its review of 190-192) it also returns the records not yet
    /// ready, the calls in flight, as (seq, tid, image, dll, function, a0..a7), and a thunk with no name is an error,
    /// as the Python's `self.ld.thunks[...]` raises.
    fn traced_calls(&self) -> Result<(String, String, u64), String> {
        let (count, dropped) = self.trace_count()?;
        let (mut tsv, mut in_flight) = (String::new(), String::new());
        for k in 0..count {
            let r = self.trace_record(k)?;
            let args: Vec<String> = r.args.iter().map(|a| format!("{a:x}")).collect();
            let call = format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                r.seq,
                r.tid,
                r.label,
                r.dll,
                r.function,
                args.join("\t")
            );
            if r.ready {
                tsv += &format!("{call}\t{:x}\t{}\n", r.ret, r.error);
            } else {
                in_flight += &format!("{call}\n");
            }
        }
        Ok((tsv, in_flight, dropped))
    }

    /// The trace area's record count and the count the full area left out; a count past the area's `capacity` or the
    /// guest's memory is an error, not a read past it.
    pub fn trace_count(&self) -> Result<(u64, u64), String> {
        use guest_runtime::layout::{TRACE_OFF, TRACE_RECORD, TRACE_RECORDS_OFF};
        let mem = self.memory_view();
        let t = MONITOR_SIZE + TRACE_OFF;
        let word = |at: u64| mem.read_u64(at);
        let (count, capacity, dropped) = (word(t + 16), word(t + 24), word(t + 32));
        let end = t + TRACE_RECORDS_OFF + TRACE_RECORD * count;
        if count > capacity || end > mem.len() as u64 {
            return Err(format!(
                "the trace holds {count} records, past its capacity {capacity} or the guest's memory"
            ));
        }
        Ok((count, dropped))
    }

    /// Trace record `k` (call_trace.c's `w2m_trace_record`): an index at or past the count `trace_count` gives is an
    /// error, not a read of whatever lies there (reviewer-3's Low 2 of its review of Sprint 219); a thunk with no name is
    /// an error, as the Python's `self.ld.thunks[...]` raises.
    pub fn trace_record(&self, k: u64) -> Result<TraceRecord<'_>, String> {
        use guest_runtime::layout::{TRACE_OFF, TRACE_RECORD, TRACE_RECORDS_OFF};
        let (count, _) = self.trace_count()?;
        if k >= count {
            return Err(format!("trace record {k}: the trace holds {count}"));
        }
        let mem = self.memory_view();
        let r = MONITOR_SIZE + TRACE_OFF + TRACE_RECORDS_OFF + TRACE_RECORD * k;
        let f: Vec<u64> = (0..15).map(|i| mem.read_u64(r + 8 * i)).collect();
        let thunk = THUNK_BASE + 16 * f[4];
        let (dll, function) = self
            .served
            .thunks
            .get(&thunk)
            .and_then(|n| n.split_once('!'))
            .ok_or_else(|| {
                format!(
                    "trace record {k} (seq {}) names thunk {thunk:#x}, which has no name",
                    f[1]
                )
            })?;
        Ok(TraceRecord {
            ready: f[0] != 0,
            seq: f[1],
            tid: f[2],
            label: self
                .call_trace
                .get(f[3] as usize)
                .map_or("GetProcAddress", String::as_str),
            dll,
            function,
            args: f[5..13].try_into().unwrap(),
            ret: f[13],
            error: f[14],
        })
    }

    /// `_code_page` (vm_backend): x86 code the host writes, on fresh pages of the arena, an address never translated
    /// before.
    pub fn code_page(&mut self, code: &[u8]) -> Result<u64, GuestError> {
        let mut view = GuestView {
            mem: crate::guest::memory_view(&self.memory),
            layout: &self.layout,
            vcpu: self.served.vcpu,
        };
        let (va, err) = self
            .served
            .arena
            .alloc(
                &mut view,
                0,
                code.len() as u64,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_EXECUTE_READWRITE,
            )
            .map_err(|e| GuestError::Layout(e.0))?;
        if err != 0 {
            return Err(GuestError::Layout(format!(
                "a host code page: VirtualAlloc error {err}"
            )));
        }
        view.mem.write(view.at(va), code);
        Ok(va)
    }

    /// `_init_stub` (vm_backend 3988-4023; Sprint 205): the page LoadLibrary returns through for a DLL just mapped,
    /// which runs its DllMain(base, DLL_PROCESS_ATTACH, NULL) with the call trace closed around a traced image's
    /// DllMain (Sprint 060) and returns the module's handle to the caller module.c left at +INIT_STUB_SLOT.
    pub fn init_stub(&mut self, base: u64, entry: u64) -> Result<u64, GuestError> {
        use guest_runtime::layout::{PROCESS_VA, TRACE_OFF};
        let traced = self.call_trace.iter().any(|n| {
            self.served
                .images
                .iter()
                .skip(1)
                .any(|d| d.name.eq_ignore_ascii_case(n) && d.base == base)
        });
        let open = self.memory_view().read_u64(Self::process_off(TRACE_OFF) as u64) == 1;
        let trace = (traced && open).then_some(PROCESS_VA + TRACE_OFF);
        let failed = self.make_thunk(pe_loader::DLL_INIT_FAILED)?;
        self.code_page(&init_stub_code(base, entry, failed, trace))
    }

    /// `_guest_stubs`: the x86 stubs services call guest code and resume contexts through (guest_stubs.rs), on a page
    /// of the arena written at the first use, so a process that needs none keeps its address space.
    pub fn guest_stubs(&mut self) -> Result<u64, GuestError> {
        if self.served.stub_page == 0 {
            let thunk = self.import_thunk("KERNEL32.dll!W2mGuestReturn")?;
            self.served.stub_page = self.code_page(&crate::guest_stubs::page(thunk))?;
        }
        Ok(self.served.stub_page)
    }

    /// `exception` (4173-4195): the last unhandled exception the guest runtime recorded, or None.
    pub fn exception(&self) -> Option<Exception> {
        let mem = self.memory_view();
        let e = Self::process_off(guest_runtime::layout::EXCEPTION_OFF);
        let bytes = |at: usize, out: &mut [u8]| mem.read(at as u64, out);
        let q = |at: usize| mem.read_u64(at as u64);
        let d = |at: usize| mem.read_u32(at as u64);
        let h = |at: usize| {
            let mut b = [0u8; 2];
            bytes(at, &mut b);
            u16::from_le_bytes(b)
        };
        if q(e) != EXCEPTION_MAGIC {
            return None;
        }
        let (r, c) = (e + 16, e + 0x100);
        Some(Exception {
            code: d(r),
            flags: d(r + 4),
            address: q(r + 16),
            parameters: d(r + 24),
            information: [q(r + 32), q(r + 40)],
            context_flags: d(c + 48),
            mxcsr: d(c + 52),
            segments: std::array::from_fn(|i| h(c + 56 + 2 * i)),
            eflags: d(c + 68),
            gpr: std::array::from_fn(|i| q(c + 120 + 8 * i)),
            rip: q(c + 248),
            fltsave_control_word: h(c + 256),
            fltsave_mxcsr: d(c + 256 + 24),
            xmm: std::array::from_fn(|i| {
                let mut b = [0u8; 16];
                bytes(c + 256 + 160 + 16 * i, &mut b);
                u128::from_le_bytes(b)
            }),
        })
    }

    /// `clear_exception` (4197-4200): forget the last unhandled exception.
    pub fn clear_exception(&mut self) {
        let at = Self::process_off(guest_runtime::layout::EXCEPTION_OFF);
        self.memory_view().write_u64(at as u64, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Assembler, CODE_CACHE, Guest, GuestError, Lock, MONITOR_SIZE, MONITOR_VA, Start, THUNK_BASE, a64, bridge,
        init_stub_code,
    };
    use pe_loader::Loaded;
    use std::collections::BTreeSet;

    /// A bridge's words for a service of `lock`, traced or not, timed or not.
    fn bridge_words(lock: Lock, traced: bool, timed: bool) -> Vec<u32> {
        let at = MONITOR_VA + CODE_CACHE;
        let mut a = Assembler::new(at);
        let traced = traced.then_some(at + 0x2000);
        bridge(
            &mut a,
            Some((at + 0x3000, true, lock)),
            THUNK_BASE + 16,
            at + 0x1000,
            at + 0x1800,
            timed,
            traced,
        );
        a.finish()
    }

    /// Sprint 342: the runtime's C takes the runtime word where the monitor code does (`runtime.c`'s
    /// `W2M_RUNTIME_LOCK_OFF`, read by `w2m_unimplemented` for a service of lock class none).
    #[test]
    fn the_cs_runtime_word_is_the_monitor_codes() {
        let c = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/guest_runtime/runtime.c"
        ))
        .unwrap();
        let off = c
            .lines()
            .find_map(|l| l.strip_prefix("#define W2M_RUNTIME_LOCK_OFF 0x"))
            .map(|h| u64::from_str_radix(h.trim(), 16).unwrap());
        assert_eq!(
            off,
            Some(crate::monitor_code::RUNTIME_LOCK),
            "runtime.c's W2M_RUNTIME_LOCK_OFF"
        );
    }

    /// Sprint 358: the timed image's leaf-lock areas are where the host reads them (`runtime.h`'s `W2M_LOCK_AREA`,
    /// `W2M_LOCK_TAKING_OFF`, its entry of four words and its locks' order, against `monitor_code::LOCK_AREA`,
    /// `LOCK_TAKING`, `LOCK_AREA_ENTRY` and `events::Lock::ALL`), and the areas lie at the monitor region's end, past
    /// the runtime word's.
    #[test]
    fn the_cs_leaf_lock_areas_are_the_hosts() {
        use crate::monitor_code::{LOCK_AREA, LOCK_AREA_ENTRY, LOCK_AREAS, LOCK_TAKING};
        let h = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/guest_runtime/runtime.h"
        ))
        .unwrap();
        let hex = |name: &str| {
            h.lines()
                .find_map(|l| l.strip_prefix(&format!("#define {name} 0x")))
                .map(|v| u64::from_str_radix(v.trim().trim_end_matches("ull"), 16).unwrap())
        };
        assert_eq!(hex("W2M_LOCK_AREA"), Some(LOCK_AREA), "runtime.h's W2M_LOCK_AREA");
        assert_eq!(
            hex("W2M_LOCK_TAKING_OFF"),
            Some(LOCK_TAKING),
            "runtime.h's W2M_LOCK_TAKING_OFF"
        );
        assert!(
            h.contains("struct w2m_lock_entry { u64 wait_start, taken, released, held; };") && LOCK_AREA_ENTRY == 32,
            "runtime.h's entry, four words"
        );
        assert!(
            h.contains("#define W2M_LOCK_AREAS_VA (W2M_MONITOR_VA + W2M_MONITOR_SIZE - W2M_LOCKS * W2M_LOCK_AREA)")
                && LOCK_AREAS == MONITOR_SIZE - 4 * LOCK_AREA,
            "runtime.h's areas at the monitor region's end"
        );
        let order: Vec<&str> = events::Lock::ALL
            .iter()
            .map(|l| match l {
                events::Lock::Heap => "W2M_LOCK_HEAP",
                events::Lock::Slots => "W2M_LOCK_SLOTS",
                events::Lock::Handles => "W2M_LOCK_HANDLES",
                events::Lock::SyncObjects => "W2M_LOCK_SYNC_OBJECTS",
            })
            .collect();
        assert!(
            h.contains(&format!("enum {{ {}, W2M_LOCKS }};", order.join(", "))),
            "runtime.h's locks in events::Lock::ALL's order, {order:?}"
        );
    }

    /// Sprint 358's amendment: the runtime C times its takings of the runtime word where the monitor code does
    /// (`runtime.h`'s `W2M_WORD_TIMING_OFF`, `W2M_WORD_WAIT_START_OFF`, `W2M_WORD_TAKINGS` and `W2M_WORD_SITE_RUNTIME`,
    /// against `monitor_code::LOCK_TIMING`, `RUNTIME_WAIT_START`, `LOCK_TAKINGS` and `Site::Runtime`), its entry the
    /// monitor code's eight words from `LOCK_ENTRIES` and its count `LOCK_C_TAKINGS`, the header's first word.
    #[test]
    fn the_cs_runtime_word_timing_is_the_monitor_codes() {
        use crate::monitor_code::{
            LOCK_C_TAKINGS, LOCK_ENTRIES, LOCK_ENTRY, LOCK_TAKINGS, LOCK_TIMING, RUNTIME_WAIT_START, Site,
        };
        let h = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/guest_runtime/runtime.h"
        ))
        .unwrap();
        let c = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/guest_runtime/runtime.c"
        ))
        .unwrap();
        let value = |name: &str| {
            h.lines()
                .find_map(|l| l.strip_prefix(&format!("#define {name} ")))
                .map(|v| {
                    let v = v.trim().trim_end_matches("ull");
                    match v.strip_prefix("0x") {
                        Some(x) => u64::from_str_radix(x, 16).unwrap(),
                        None => v.parse().unwrap(),
                    }
                })
        };
        assert_eq!(value("W2M_WORD_TIMING_OFF"), Some(LOCK_TIMING), "W2M_WORD_TIMING_OFF");
        assert_eq!(
            value("W2M_WORD_WAIT_START_OFF"),
            Some(RUNTIME_WAIT_START),
            "W2M_WORD_WAIT_START_OFF"
        );
        assert_eq!(value("W2M_WORD_TAKINGS"), Some(LOCK_TAKINGS), "W2M_WORD_TAKINGS");
        // the last request inside a taking, the entry's eighth word (Sprint 386)
        assert_eq!(
            value("W2M_WORD_REQUEST_OFF"),
            Some(crate::monitor_code::RUNTIME_REQUEST),
            "W2M_WORD_REQUEST_OFF"
        );
        assert!(
            c.contains("e[7] = word_request()[0] | (word_request()[1] & 0xFFFFull) << 48;")
                && c.contains("word_request()[0] = 0;")
                && crate::monitor_code::RUNTIME_SERVICE == crate::monitor_code::RUNTIME_REQUEST + 8,
            "runtime.c's release copies the request word and the service, the word after it, into the entry's eighth \
             word, and clears the request"
        );
        assert_eq!(
            value("W2M_WORD_SITE_RUNTIME"),
            Some(Site::Runtime as u64),
            "W2M_WORD_SITE_RUNTIME"
        );
        assert!(
            LOCK_ENTRIES == 8 * 8
                && LOCK_ENTRY == 8 * 8
                && LOCK_C_TAKINGS == 0
                && c.contains("volatile u64 *e = h + 8 + 8 * i;")
                && c.contains("h[0] = h[0] + 1;"),
            "runtime.c's entry at word 8 + 8 * i and its count at word 0"
        );
    }

    /// Sprint 358: an image built for an untimed run has no timed leaf lock and one built for a timed run has them
    /// (`runtime_defines_for`, the symbol `LOCKS_TIMED_SYMBOL`), and a guest refuses an image of the other kind, so an
    /// untimed run's takes and releases are the image built before the timing.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_run_times_its_leaf_locks_exactly_when_it_times_its_runtime_word() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let image = |timed: bool| {
            guest_runtime::build(
                &root,
                &super::runtime_defines_for(timed),
                guest_runtime::layout::RUNTIME_IMAGE_VA,
            )
            .unwrap()
            .1
        };
        let (untimed, timed) = (image(false), image(true));
        assert!(
            !untimed.symbols.contains_key(super::LOCKS_TIMED_SYMBOL),
            "the untimed image times its locks"
        );
        assert!(
            timed.symbols.contains_key(super::LOCKS_TIMED_SYMBOL),
            "the timed image does not time its locks"
        );
        let texts = guest_runtime::texts(&root).unwrap();
        let services = guest_runtime::services::services(&texts).unwrap();
        let loaded = Loaded::bare(pe_loader::Memory::default(), 0x1000, 0x2000);
        for (image, time) in [(&untimed, true), (&timed, false)] {
            let mut start = Start::console("probe.exe");
            start.time_runtime_word = time;
            let refused = Guest::new(&loaded, image, &services, &start, &BTreeSet::new(), &[]);
            assert!(
                matches!(&refused, Err(GuestError::Layout(why)) if why.contains("leaf locks")),
                "a guest built with an image of the other kind: {:?}",
                refused.err()
            );
        }
    }

    /// Sprint 342 (Change 1's class none): a bridge of lock class none, untraced, holds no `lock_runtime` (its CASA) and
    /// no `unlock_runtime` (its STLR), timed or not, and is as long as the runtime word's, so the code after it does not
    /// move; a bridge of the runtime word's class holds both, and a traced bridge of class none is the word's, word for
    /// word.
    #[test]
    fn a_bridge_of_lock_class_none_takes_no_runtime_word() {
        let has = |words: &[u32], w: u32| words.contains(&w);
        for timed in [false, true] {
            let none = bridge_words(Lock::None, false, timed);
            let word = bridge_words(Lock::RuntimeWord, false, timed);
            let traced = bridge_words(Lock::None, true, timed);
            assert!(
                !has(&none, a64::CASA_WZR_W18_X16) && !has(&none, a64::STLR_WZR_X16),
                "a bridge of class none, timed {timed}: lock_runtime's CASA {} and unlock_runtime's STLR {}",
                has(&none, a64::CASA_WZR_W18_X16),
                has(&none, a64::STLR_WZR_X16)
            );
            for (what, words) in [("the runtime word's class", &word), ("class none, traced", &traced)] {
                assert!(
                    has(words, a64::CASA_WZR_W18_X16) && has(words, a64::STLR_WZR_X16),
                    "a bridge of {what}, timed {timed}, takes and releases no runtime word"
                );
            }
            assert_eq!(
                none.len(),
                word.len(),
                "timed {timed}: the bridge of class none's length"
            );
            assert_eq!(
                traced,
                bridge_words(Lock::RuntimeWord, true, timed),
                "timed {timed}: a traced bridge of class none against the runtime word's"
            );
            // Sprint 343: the heap's class takes its lock in the C (`heap.c` `hold`), so its bridge is class none's,
            // word for word, untraced and traced; Sprint 345: so does the slots' class (`thread_storage.c`
            // `hold_slots`); Sprint 355: so does the handle table's class (`sync_objects.c` `hold_handles`); Sprint 356:
            // so does the sync objects' class (`hold_sync`, the runtime word taken in the C to park and to ready)
            for traced in [false, true] {
                for (class, lock) in [
                    ("heap", Lock::Heap),
                    ("slots", Lock::Slots),
                    ("handles", Lock::Handles),
                    ("sync objects", Lock::SyncObjects),
                ] {
                    assert_eq!(
                        bridge_words(lock, traced, timed),
                        bridge_words(Lock::None, traced, timed),
                        "timed {timed}, traced {traced}: a bridge of class {class} against class none's"
                    );
                }
            }
        }
    }

    /// vm_backend 4002-4021's bytes, instruction by instruction, for mono's base and entry as the batch run maps
    /// them (0x1180010000, RVA 0x31953c), a failure thunk and the trace header (Sprint 205's card; Sprint 207).
    #[test]
    fn the_init_stub_is_the_pythons() {
        let (base, entry, failed, trace) = (
            0x11_8001_0000u64,
            0x11_8034_953cu64,
            0x7ffe_0000_6670u64,
            0x7ffe_0007_b000u64,
        );
        let q = |v: u64| v.to_le_bytes().to_vec();
        let mut body = vec![0x48, 0x83, 0xec, 0x20, 0x48, 0xb9]; // sub rsp, 0x20; mov rcx, base
        body.extend(q(base));
        body.extend([0xba, 1, 0, 0, 0, 0x45, 0x31, 0xc0, 0x48, 0xb8]); // mov edx, 1; xor r8d, r8d; mov rax, entry
        body.extend(q(entry));
        body.extend([0xff, 0xd0, 0x48, 0x83, 0xc4, 0x20]); // call rax; add rsp, 0x20
        let mut tail = vec![0x85, 0xc0, 0x75, 0x0c, 0x48, 0xb8]; // test eax, eax; jnz; mov rax, failed
        tail.extend(q(failed));
        tail.extend([0xff, 0xd0, 0x48, 0xb8]); // call rax; mov rax, base
        tail.extend(q(base));
        let word = |value: u8| {
            let mut w = vec![0x48, 0xb9];
            w.extend(q(trace));
            w.extend([0x48, 0xc7, 0x01, value, 0, 0, 0]);
            w
        };
        // no trace: 64 bytes, then jmp [rip + 0x80 - 70]
        let mut plain = [body.clone(), tail.clone()].concat();
        plain.extend([0xff, 0x25, 0x3a, 0, 0, 0]);
        assert_eq!(init_stub_code(base, entry, failed, None), plain);
        // the trace closed around the call: 98 bytes, then jmp [rip + 0x80 - 104]
        let mut traced = [word(0), body, word(1), tail].concat();
        traced.extend([0xff, 0x25, 0x18, 0, 0, 0]);
        assert_eq!(init_stub_code(base, entry, failed, Some(trace)), traced);
    }
}
