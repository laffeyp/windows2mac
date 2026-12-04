// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright (C) 2026 Peter Laffey
//! The VM a `w2m-vm` process owns (Sprint 134, the walking skeleton's third link): the monitor area mapped at
//! `IPA_BASE`, stage-1 tables that put it at `MONITOR_VA`, the C guest runtime copied to where it was linked, the
//! system registers the Python host set, and vectors that hand every exception to the host. Carried from
//! `src/w2m/vm_backend.py`; each value cites its line.

/// The assembler moved to `a64_encoder` (Sprint 151), where the translator reaches it too.
pub use a64_encoder::assembler;
pub mod approximate;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod batch_stop;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod block_judge;
pub mod built_from;
pub mod cache_file;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod case_inputs;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod cases;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod compile;
pub mod concurrent_memory;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod cross_process;
pub mod exit_ledger;
pub mod file_bridge;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod guest;
pub mod guest_stubs;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod host_request;
pub mod host_state;
pub mod kernel;
pub mod ledger;
pub mod machine;
pub mod model;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod model_step;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod modules;
pub mod monitor_code;
pub mod mt19937;
pub mod process;
pub mod record;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod run;
pub mod run_outputs;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod shared;
pub mod tables;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod threads;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod turns;
pub mod x86fp;
pub mod x87;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod monitor;

/// vm_backend 334-335: the VirtualAlloc arena, sparse (here, ungated, so the arena's replay runs on CI; Sprint 149).
pub const VIRTUAL_VA: u64 = 0x0000_0010_0000_0000;
pub const VIRTUAL_SIZE: u64 = 0x80_0000_0000;
/// A level-1 block in the 4 KB granule, 1 GB (vm_backend 84).
pub const GIGA_BLOCK: u64 = 0x4000_0000;
/// The exception vectors, 16 slots of 0x80 (vm_backend 127).
pub const VECTORS: u64 = 0x01000;
/// The dispatcher's place (vm_backend 128).
pub const DISPATCHER: u64 = 0x01800;
/// The skeleton's return stub: `hvc #1` in the free area just past the exception entry (vm_backend 130), a Rust
/// test aid the Python host did not have.
pub const RETURN_STUB: u64 = 0x02000;
/// The TLB flush a vCPU is resumed through after its request split a block (Sprint 304): `dsb ishst; tlbi vmalle1is;
/// dsb ish; isb; hvc #15`, in the same free area, so every vCPU's stale block entry goes before the requester touches
/// memory again; at `hvc #15` the host puts it back where it stopped.
pub const FLUSH_STUB: u64 = 0x02010;
pub const FLUSH_STUB_END: u64 = FLUSH_STUB + 4 * 5;
/// The code sync a vCPU is run through on several vCPUs before the host publishes a block's dispatch entry (Sprint
/// 346): the words in [x0, x1) cleaned to the point of unification and invalidated from every vCPU's instruction cache,
/// each completed by `dsb ish`, then `isb; hvc #16`; at `hvc #16` the host puts the vCPU back where it stopped. In the
/// same free area, before the tests' stubs at `RETURN_STUB + 0x100`.
pub const CODE_SYNC_STUB: u64 = 0x02030;
pub const CODE_SYNC_STUB_END: u64 = 0x02100;
/// The native helper operands (vm_backend 126): 32 bytes the skeleton's calls write their results to.
pub const NATIVE_OPERANDS: u64 = 0x300;

/// The memory offsets of one vCPU's own pages (`docs/design-each-vcpus-own-pages-2026-10-31.md`; Sprint 313): its
/// monitor data page, its state block, its runtime stack and, from Sprint 387, its host-request transport page, which
/// every vCPU reaches at the same guest addresses. The host reads a vCPU's own words through these, by offset (Sprint
/// 313) or by guest address (`private`, Sprint 328); vCPU 0's are the layout's, and `Guest::private_chain` puts each
/// later vCPU's in its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VcpuPages {
    /// the vCPU's index, 0 for the first and `k` for the vCPU `Guest::private_chain(k)` made (Sprint 388): the request
    /// record a child's KERNEL 33 posts on (`cross_process::Client::request`)
    pub index: u64,
    pub monitor: u64,
    pub state: u64,
    /// the runtime stack's first page, `RUNTIME_STACK_SIZE` bytes (Sprint 328)
    pub stack: u64,
    /// the transport page, `struct w2m_transport` (`runtime.h` 78-82) at its start: the op, the arguments from +8, the
    /// second answer at +48 and the result at +56, which this vCPU's `w2m_host` writes and reads at `W2M_TRANSPORT_VA`
    /// and the host reads and answers here (Sprint 387; card 1 of
    /// `docs/design-host-requests-off-the-runtime-word-2026-11-26.md`). Until then one page served every vCPU.
    pub transport: u64,
}

impl VcpuPages {
    pub const FIRST: VcpuPages = VcpuPages {
        index: 0,
        monitor: guest_runtime::layout::MONITOR_DATA,
        state: guest_runtime::layout::MONITOR_SIZE + guest_runtime::layout::STATE_OFF,
        stack: guest_runtime::layout::RUNTIME_STACK,
        transport: guest_runtime::layout::MONITOR_SIZE + guest_runtime::layout::TRANSPORT_OFF,
    };

    /// The memory offset of guest address `va` when it lies in one of this vCPU's own pages: its monitor data page,
    /// its state block, its transport page (one page each) or its runtime stack (Sprint 328: the C runtime hands the
    /// host pointers into its frames there, and `statsize`'s stat landed in vCPU 0's stack); None for any other address,
    /// which every vCPU reaches alike.
    pub fn private(&self, va: u64) -> Option<u64> {
        use guest_runtime::layout::{
            MONITOR_DATA, MONITOR_VA, PAGE, PROCESS_VA, RUNTIME_STACK, RUNTIME_STACK_SIZE, STATE_OFF, TRANSPORT_OFF,
        };
        let within = |start: u64, size: u64, at: u64| (start..start + size).contains(&va).then(|| at + (va - start));
        within(MONITOR_VA + MONITOR_DATA, PAGE, self.monitor)
            .or_else(|| within(PROCESS_VA + STATE_OFF, PAGE, self.state))
            .or_else(|| within(PROCESS_VA + TRANSPORT_OFF, PAGE, self.transport))
            .or_else(|| within(MONITOR_VA + RUNTIME_STACK, RUNTIME_STACK_SIZE, self.stack))
    }
}
/// AttrIndx 0 (MAIR byte 0 = 0xFF, Normal write-back), inner shareable, the access flag (vm_backend 352).
pub const PAGE_ATTRIBUTES: u64 = (3 << 8) | (1 << 10);
/// FP/SIMD at EL1 and EL0 not trapped (vm_backend 351).
pub const CPACR_FPEN: u64 = 3 << 20;
/// ACTLR_EL1.EnTSO: x86's store order in the guest (vm_backend 350).
pub const ACTLR_ENTSO: u64 = 1 << 1;
/// M, C, I; alignment checks off (vm_backend 353).
pub const SCTLR: u64 = 0x30D0_1805;
/// T0SZ 16, write-back, inner shareable, EPD1, IPS 40 (vm_backend 354).
pub const TCR: u64 = 16 | (1 << 8) | (1 << 10) | (3 << 12) | (1 << 23) | (2 << 32);
/// MAIR_EL1 (vm_backend 4980): attribute 0 Normal, inner and outer write-back.
pub const MAIR: u64 = 0xFF;
/// EL1h with D, A, I and F masked (vm_backend 355).
pub const CPSR_EL1H: u64 = 0x3C5;

/// `hvc #imm` (Arm ARM C6.2: 0xD4000002 with the immediate at bits 20:5).
pub fn hvc(imm: u16) -> u32 {
    0xD400_0002 | (u32::from(imm) << 5)
}

/// The immediate each exception vector's `hvc` carries: 0x100 + the slot (0 to 15), so an exit names the vector.
pub const VECTOR_HVC_BASE: u16 = 0x100;
/// The immediate of the skeleton's return stub.
pub const RETURN_HVC: u16 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hvc_encodes_as_clang_assembles_it() {
        // clang --target=aarch64-linux-gnu, 2026-10-25: hvc #8 = d4000102, hvc #0 = d4000002
        assert_eq!(hvc(8), 0xd400_0102);
        assert_eq!(hvc(0), 0xd400_0002);
    }

    #[test]
    fn the_tcr_is_the_python_hosts() {
        assert_eq!(TCR, 0x2_0080_3510);
    }
}
