//   Copyright 2026 Martin Åkesson
//
//   Licensed under the Apache License, Version 2.0 (the "License");
//   you may not use this file except in compliance with the License.
//   You may obtain a copy of the License at
//
//       http://www.apache.org/licenses/LICENSE-2.0
//
//   Unless required by applicable law or agreed to in writing, software
//   distributed under the License is distributed on an "AS IS" BASIS,
//   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//   See the License for the specific language governing permissions and
//   limitations under the License.

//! Unit tests for `instruction_cycles` — verifies the 6801 cycle table.

use crate::instruction_cycles;

#[test]
fn empty_slice_returns_zero() {
    assert_eq!(instruction_cycles(&[]), 0);
}

// --- Inherent / single-byte ---

#[test]
fn nop_is_2_cycles() {
    assert_eq!(instruction_cycles(&[0x01]), 2);
}

#[test]
fn tap_is_2_cycles() {
    assert_eq!(instruction_cycles(&[0x06]), 2);
}

#[test]
fn inx_is_4_cycles() {
    assert_eq!(instruction_cycles(&[0x08]), 4);
}

#[test]
fn nega_is_2_cycles() {
    assert_eq!(instruction_cycles(&[0x40]), 2);
}

#[test]
fn negb_is_2_cycles() {
    assert_eq!(instruction_cycles(&[0x50]), 2);
}

// --- Branches (all 4) ---

#[test]
fn bra_is_4_cycles() {
    assert_eq!(instruction_cycles(&[0x20]), 4);
}

#[test]
fn beq_is_4_cycles() {
    assert_eq!(instruction_cycles(&[0x27]), 4);
}

// --- Stack / control ---

#[test]
fn psha_is_4_cycles() {
    assert_eq!(instruction_cycles(&[0x36]), 4);
}

#[test]
fn rts_is_5_cycles() {
    assert_eq!(instruction_cycles(&[0x39]), 5);
}

#[test]
fn rti_is_10_cycles() {
    assert_eq!(instruction_cycles(&[0x3B]), 10);
}

#[test]
fn swi_is_12_cycles() {
    assert_eq!(instruction_cycles(&[0x3F]), 12);
}

#[test]
fn mul_is_10_cycles() {
    assert_eq!(instruction_cycles(&[0x3D]), 10);
}

// --- Immediate ---

#[test]
fn lda_imm_is_2_cycles() {
    assert_eq!(instruction_cycles(&[0x86]), 2);
}

#[test]
fn ldx_imm_is_3_cycles() {
    assert_eq!(instruction_cycles(&[0xCE]), 3);
}

#[test]
fn lds_imm_is_3_cycles() {
    assert_eq!(instruction_cycles(&[0x8E]), 3);
}

#[test]
fn subd_imm_is_4_cycles() {
    assert_eq!(instruction_cycles(&[0x83]), 4);
}

// --- Direct ---

#[test]
fn lda_dir_is_3_cycles() {
    assert_eq!(instruction_cycles(&[0x96]), 3);
}

#[test]
fn sta_dir_is_4_cycles() {
    assert_eq!(instruction_cycles(&[0x97]), 4);
}

#[test]
fn ldx_dir_is_4_cycles() {
    assert_eq!(instruction_cycles(&[0xDE]), 4);
}

// --- Indexed ---

#[test]
fn lda_idx_is_5_cycles() {
    assert_eq!(instruction_cycles(&[0xA6]), 5);
}

#[test]
fn sta_idx_is_6_cycles() {
    assert_eq!(instruction_cycles(&[0xA7]), 6);
}

#[test]
fn neg_idx_is_7_cycles() {
    assert_eq!(instruction_cycles(&[0x60]), 7);
}

// --- Extended ---

#[test]
fn lda_ext_is_4_cycles() {
    assert_eq!(instruction_cycles(&[0xB6]), 4);
}

#[test]
fn sta_ext_is_5_cycles() {
    assert_eq!(instruction_cycles(&[0xB7]), 5);
}

#[test]
fn neg_ext_is_6_cycles() {
    assert_eq!(instruction_cycles(&[0x70]), 6);
}

// --- Undefined opcode ---

#[test]
fn undefined_opcode_returns_1() {
    assert_eq!(instruction_cycles(&[0x87]), 1); // STA imm (invalid)
    assert_eq!(instruction_cycles(&[0x02]), 1); // undefined
}
