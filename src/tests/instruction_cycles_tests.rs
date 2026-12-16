// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The oxide68 Contributors

//! Unit tests for `instruction_cycles` and `instruction_cycles_for`.

use crate::{CpuVariant, instruction_cycles, instruction_cycles_for};

#[test]
fn empty_slice_returns_zero() {
    assert_eq!(instruction_cycles(&[]), 0);
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[]), 0);
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6801, &[]), 0);
}

// --- Inherent / single-byte ---

#[test]
fn inherent_cycles() {
    assert_eq!(instruction_cycles(&[0x01]), 2); // NOP
    assert_eq!(instruction_cycles(&[0x06]), 2); // TAP
    assert_eq!(instruction_cycles(&[0x08]), 3); // INX (6801)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x08]), 4); // INX (6800)
    assert_eq!(instruction_cycles(&[0x40]), 2); // NEGA
    assert_eq!(instruction_cycles(&[0x50]), 2); // NEGB
    assert_eq!(instruction_cycles(&[0x04]), 3); // LSRD (6801)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x04]), 1); // illegal on 6800
}

// --- Branches ---

#[test]
fn branch_cycles() {
    assert_eq!(instruction_cycles(&[0x20]), 3); // BRA (6801)
    assert_eq!(instruction_cycles(&[0x21]), 3); // BRN (6801)
    assert_eq!(instruction_cycles(&[0x27]), 3); // BEQ (6801)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x20]), 4); // BRA (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x21]), 1); // BRN illegal on 6800
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x27]), 4); // BEQ (6800)
}

// --- Stack / control ---

#[test]
fn stack_and_control_cycles() {
    assert_eq!(instruction_cycles(&[0x30]), 3); // TSX (6801)
    assert_eq!(instruction_cycles(&[0x32]), 4); // PULA (6801)
    assert_eq!(instruction_cycles(&[0x36]), 3); // PSHA (6801)
    assert_eq!(instruction_cycles(&[0x38]), 5); // PULX (6801)
    assert_eq!(instruction_cycles(&[0x39]), 5); // RTS
    assert_eq!(instruction_cycles(&[0x3A]), 3); // ABX (6801)
    assert_eq!(instruction_cycles(&[0x3B]), 10); // RTI
    assert_eq!(instruction_cycles(&[0x3C]), 4); // PSHX (6801)
    assert_eq!(instruction_cycles(&[0x3D]), 10); // MUL (6801)
    assert_eq!(instruction_cycles(&[0x3E]), 9); // WAI
    assert_eq!(instruction_cycles(&[0x3F]), 12); // SWI

    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x30]), 4); // TSX (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x32]), 4); // PULA (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x36]), 4); // PSHA (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x3C]), 1); // PSHX illegal on 6800
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x3D]), 1); // MUL illegal on 6800
}

// --- Immediate / Direct / Indexed / Extended ---

#[test]
fn addressing_mode_cycles_6801_vs_6800() {
    // Immediate
    assert_eq!(instruction_cycles(&[0x86]), 2); // LDAA imm
    assert_eq!(instruction_cycles(&[0xCE]), 3); // LDX imm
    assert_eq!(instruction_cycles(&[0x8E]), 3); // LDS imm
    assert_eq!(instruction_cycles(&[0x83]), 4); // SUBD imm (6801)
    assert_eq!(instruction_cycles(&[0x8C]), 4); // CPX imm (6801)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x8C]), 3); // CPX imm (6800)

    // Direct
    assert_eq!(instruction_cycles(&[0x96]), 3); // LDAA dir
    assert_eq!(instruction_cycles(&[0x97]), 3); // STAA dir (6801)
    assert_eq!(instruction_cycles(&[0x9C]), 5); // CPX dir (6801)
    assert_eq!(instruction_cycles(&[0x9D]), 5); // JSR dir (6801)
    assert_eq!(instruction_cycles(&[0xDE]), 4); // LDX dir
    assert_eq!(instruction_cycles(&[0xDF]), 4); // STX dir (6801)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x97]), 4); // STAA dir (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x9C]), 4); // CPX dir (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x9D]), 1); // JSR dir illegal on 6800
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0xDF]), 5); // STX dir (6800)

    // Indexed
    assert_eq!(instruction_cycles(&[0xA6]), 4); // LDAA idx (6801)
    assert_eq!(instruction_cycles(&[0xA7]), 4); // STAA idx (6801)
    assert_eq!(instruction_cycles(&[0x60]), 6); // NEG idx (6801)
    assert_eq!(instruction_cycles(&[0x6E]), 3); // JMP idx (6801)
    assert_eq!(instruction_cycles(&[0xAD]), 6); // JSR idx (6801)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0xA6]), 5); // LDAA idx (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0xA7]), 6); // STAA idx (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x60]), 7); // NEG idx (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x6E]), 4); // JMP idx (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0xAD]), 8); // JSR idx (6800)

    // Extended & BSR
    assert_eq!(instruction_cycles(&[0xB6]), 4); // LDAA ext
    assert_eq!(instruction_cycles(&[0xB7]), 4); // STAA ext (6801)
    assert_eq!(instruction_cycles(&[0x70]), 6); // NEG ext
    assert_eq!(instruction_cycles(&[0x8D]), 6); // BSR (6801)
    assert_eq!(instruction_cycles(&[0xBD]), 6); // JSR ext (6801)
    assert_eq!(instruction_cycles(&[0xBC]), 6); // CPX ext (6801)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0xB7]), 5); // STAA ext (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0x8D]), 8); // BSR (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0xBD]), 9); // JSR ext (6800)
    assert_eq!(instruction_cycles_for(CpuVariant::Mc6800, &[0xBC]), 5); // CPX ext (6800)
}

// --- Undefined opcodes ---

#[test]
fn undefined_opcode_returns_1() {
    assert_eq!(instruction_cycles(&[0x87]), 1); // STA imm (invalid)
    assert_eq!(instruction_cycles(&[0x02]), 1); // undefined
    assert_eq!(instruction_cycles(&[0x18]), 1); // HD6301 XGDX — undefined on MC6801
    assert_eq!(instruction_cycles(&[0x1A]), 1); // HD6301 SLP — undefined on MC6801
}
