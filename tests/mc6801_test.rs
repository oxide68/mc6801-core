// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The oxide68 Contributors

mod common;
use common::{HaltReason, TestHarness, run_to_halt};

use mc6801_core::Cpu;

/// Pre-assembled test binary.  Rebuild with:
///   vasm6800_mot -m6801 -Fbin -o asm/mc6801_test.bin asm/mc6801_test.asm
#[test]
fn mc6801_integration() {
    const BINARY: &[u8] = include_bytes!("../asm/mc6801_test.bin");

    let mut system = TestHarness::new();
    system.load(BINARY, 0x0000);

    let mut cpu = Cpu::new();
    cpu.reset(&mut system);

    match run_to_halt(&mut cpu, &mut system) {
        HaltReason::Pass(_) => {}
        HaltReason::Fail(test_num) => {
            panic!(
                "Assembly test {:02} FAILED  (PC={:#06X}, cycles={})",
                test_num,
                cpu.registers().pc,
                cpu.cycles(),
            );
        }
        HaltReason::CycleLimit => {
            panic!(
                "Cycle limit exceeded without pass/fail signal  (PC={:#06X})",
                cpu.registers().pc,
            );
        }
    }
}
