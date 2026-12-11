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

//! Unit tests for the CPU registers.

use crate::registers::{ConditionCodes, Registers};
use core::mem;

// Field offsets into the `#[repr(C)]` Registers struct (JIT/FFI contract).
const OFF_A: usize = 0;
const OFF_B: usize = 1;
const OFF_X: usize = 2;
const OFF_S: usize = 4;
const OFF_PC: usize = 6;
const OFF_CC: usize = 8;

// ---------------------------------------------------------------------------
// ConditionCodes layout
// ---------------------------------------------------------------------------

/// `ConditionCodes` is `repr(transparent)` over `u8`.
#[test]
fn condition_codes_layout() {
    assert_eq!(mem::size_of::<ConditionCodes>(), mem::size_of::<u8>());
    assert_eq!(mem::align_of::<ConditionCodes>(), mem::align_of::<u8>());
}

// ---------------------------------------------------------------------------
// CC bit values
// ---------------------------------------------------------------------------

#[test]
fn cc_bit_values() {
    use crate::registers::{CC_C, CC_H, CC_I, CC_N, CC_V, CC_Z};
    assert_eq!(CC_C, 0x01);
    assert_eq!(CC_V, 0x02);
    assert_eq!(CC_Z, 0x04);
    assert_eq!(CC_N, 0x08);
    assert_eq!(CC_I, 0x10);
    assert_eq!(CC_H, 0x20);
}

#[test]
fn cc_flags_roundtrip() {
    let mut cc = ConditionCodes::new();
    assert_eq!(cc.to_byte(), 0xC0);
    assert_eq!(ConditionCodes::default(), cc);
    assert_eq!(Registers::default().cc, cc);
    cc.set_carry(true);
    cc.set_overflow(true);
    cc.set_zero(true);
    cc.set_negative(true);
    cc.set_irq_inhibit(true);
    cc.set_half_carry(true);
    assert_eq!(cc.to_byte(), 0xFF);
    assert_eq!(ConditionCodes::from_byte(0x3F), cc);
}

// ---------------------------------------------------------------------------
// Registers layout
// ---------------------------------------------------------------------------

/// Total size and alignment of the `repr(C)` register file.
#[test]
fn registers_size_and_align() {
    // Layout: a(1) + b(1) + x(2) + s(2) + pc(2) + cc(1) + padding(1) = 10 bytes
    assert_eq!(mem::size_of::<Registers>(), 10);
    assert_eq!(mem::align_of::<Registers>(), 2);
}

/// Each field offset must match the constants used by JIT/FFI callers.
#[test]
fn registers_field_offsets() {
    assert_eq!(mem::offset_of!(Registers, a), OFF_A);
    assert_eq!(mem::offset_of!(Registers, b), OFF_B);
    assert_eq!(mem::offset_of!(Registers, x), OFF_X);
    assert_eq!(mem::offset_of!(Registers, s), OFF_S);
    assert_eq!(mem::offset_of!(Registers, pc), OFF_PC);
    assert_eq!(mem::offset_of!(Registers, cc), OFF_CC);
}

// ---------------------------------------------------------------------------
// D accessor
// ---------------------------------------------------------------------------

#[test]
fn d_accessor_packs_a_b() {
    let mut reg = Registers::new();
    reg.a = 0x12;
    reg.b = 0x34;
    assert_eq!(reg.d(), 0x1234);
}

#[test]
fn set_d_splits_into_a_b() {
    let mut reg = Registers::new();
    reg.set_d(0xABCD);
    assert_eq!(reg.a, 0xAB);
    assert_eq!(reg.b, 0xCD);
}
