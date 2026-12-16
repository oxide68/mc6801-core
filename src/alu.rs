// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The oxide68 Contributors

//! ALU (Arithmetic Logic Unit) helpers for the Motorola 6800/6801 family.
//!
//! Each operation takes operand(s) and cc flags, performs the operation,
//! and returns the result with updated flags.

use crate::registers::ConditionCodes;

// ---------------------------------------------------------------------------
// 8-bit arithmetic
// ---------------------------------------------------------------------------

/// ADD: result = a + b. Sets H, N, Z, V, C.
pub fn add8(a: u8, b: u8, cc: &mut ConditionCodes) -> u8 {
    let r16 = a as u16 + b as u16;
    let result = r16 as u8;
    cc.set_half_carry((a ^ b ^ result) & 0x10 != 0);
    cc.set_nz8(result);
    cc.set_overflow((a ^ result) & (b ^ result) & 0x80 != 0);
    cc.set_carry(r16 > 0xFF);
    result
}

/// ADC: result = a + b + carry. Sets H, N, Z, V, C.
pub fn adc8(a: u8, b: u8, cc: &mut ConditionCodes) -> u8 {
    let c = cc.carry() as u8;
    let r16 = a as u16 + b as u16 + c as u16;
    let result = r16 as u8;
    cc.set_half_carry((a ^ b ^ result) & 0x10 != 0);
    cc.set_nz8(result);
    cc.set_overflow((a ^ result) & (b ^ result) & 0x80 != 0);
    cc.set_carry(r16 > 0xFF);
    result
}

/// SUB: result = a - b. Sets H (undefined per spec, we leave it), N, Z, V, C.
pub fn sub8(a: u8, b: u8, cc: &mut ConditionCodes) -> u8 {
    let r16 = (a as u16).wrapping_sub(b as u16);
    let result = r16 as u8;
    cc.set_nz8(result);
    cc.set_overflow((a ^ b) & (a ^ result) & 0x80 != 0);
    cc.set_carry(a < b);
    result
}

/// SBC: result = a - b - carry. Sets N, Z, V, C.
pub fn sbc8(a: u8, b: u8, cc: &mut ConditionCodes) -> u8 {
    let c = cc.carry() as u16;
    let r16 = (a as u16).wrapping_sub(b as u16).wrapping_sub(c);
    let result = r16 as u8;
    cc.set_nz8(result);
    cc.set_overflow((a ^ b) & (a ^ result) & 0x80 != 0);
    cc.set_carry(r16 > 0xFF);
    result
}

/// NEG: result = 0 - val. Sets N, Z, V, C.
pub fn neg8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let result = (val as i8).wrapping_neg() as u8;
    cc.set_nz8(result);
    cc.set_overflow(val == 0x80);
    cc.set_carry(val != 0x00);
    result
}

/// COM: result = !val. Sets N, Z, V=0, C=1.
pub fn com8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let result = !val;
    cc.set_nz8(result);
    cc.set_overflow(false);
    cc.set_carry(true);
    result
}

/// INC: result = val + 1. Sets N, Z, V. Does NOT affect C.
pub fn inc8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let result = val.wrapping_add(1);
    cc.set_nz8(result);
    cc.set_overflow(val == 0x7F);
    result
}

/// DEC: result = val - 1. Sets N, Z, V. Does NOT affect C.
pub fn dec8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let result = val.wrapping_sub(1);
    cc.set_nz8(result);
    cc.set_overflow(val == 0x80);
    result
}

/// CLR: result = 0. Sets N=0, Z=1, V=0, C=0.
pub fn clr8(cc: &mut ConditionCodes) -> u8 {
    cc.set_negative(false);
    cc.set_zero(true);
    cc.set_overflow(false);
    cc.set_carry(false);
    0
}

/// TST: test value. Sets N, Z, V=0, C=0.
pub fn tst8(val: u8, cc: &mut ConditionCodes) {
    cc.set_nz8(val);
    cc.set_overflow(false);
    cc.set_carry(false);
}

// ---------------------------------------------------------------------------
// 8-bit logical
// ---------------------------------------------------------------------------

/// AND: result = a & b. Sets N, Z, V=0.
pub fn and8(a: u8, b: u8, cc: &mut ConditionCodes) -> u8 {
    let result = a & b;
    cc.set_nz8(result);
    cc.set_overflow(false);
    result
}

/// OR: result = a | b. Sets N, Z, V=0.
pub fn or8(a: u8, b: u8, cc: &mut ConditionCodes) -> u8 {
    let result = a | b;
    cc.set_nz8(result);
    cc.set_overflow(false);
    result
}

/// EOR: result = a ^ b. Sets N, Z, V=0.
pub fn eor8(a: u8, b: u8, cc: &mut ConditionCodes) -> u8 {
    let result = a ^ b;
    cc.set_nz8(result);
    cc.set_overflow(false);
    result
}

// ---------------------------------------------------------------------------
// 8-bit shifts/rotates
// ---------------------------------------------------------------------------

/// LSR: logical shift right. Bit 0 → C, 0 → bit 7. Sets N=0, Z, V=N^C (=C), C.
pub fn lsr8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let c = val & 0x01 != 0;
    let result = val >> 1;
    cc.set_carry(c);
    cc.set_negative(false);
    cc.set_zero(result == 0);
    cc.set_overflow(c);
    result
}

/// ASR: arithmetic shift right. Bit 0 → C, bit 7 preserved. Sets N, Z, V=N^C, C.
pub fn asr8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let c = val & 0x01 != 0;
    let result = ((val as i8) >> 1) as u8;
    cc.set_carry(c);
    cc.set_nz8(result);
    cc.set_overflow(cc.negative() ^ c);
    result
}

/// ASL/LSL: arithmetic/logical shift left. Bit 7 → C, 0 → bit 0. Sets N, Z, V=N^C, C.
pub fn asl8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let c = val & 0x80 != 0;
    let result = val << 1;
    cc.set_carry(c);
    cc.set_nz8(result);
    cc.set_overflow(cc.negative() ^ c);
    result
}

/// ROL: rotate left through carry. Old C → bit 0, bit 7 → new C. Sets N, Z, V=N^C, C.
pub fn rol8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let old_c = cc.carry() as u8;
    let c = val & 0x80 != 0;
    let result = (val << 1) | old_c;
    cc.set_carry(c);
    cc.set_nz8(result);
    cc.set_overflow(cc.negative() ^ c);
    result
}

/// ROR: rotate right through carry. Old C → bit 7, bit 0 → new C. Sets N, Z, V=N^C, C.
pub fn ror8(val: u8, cc: &mut ConditionCodes) -> u8 {
    let old_c = cc.carry() as u8;
    let c = val & 0x01 != 0;
    let result = (val >> 1) | (old_c << 7);
    cc.set_carry(c);
    cc.set_nz8(result);
    cc.set_overflow(cc.negative() ^ c);
    result
}

// ---------------------------------------------------------------------------
// 16-bit arithmetic
// ---------------------------------------------------------------------------

/// ADD16: result = a + b. Sets N, Z, V, C. (No half-carry for 16-bit.)
pub fn add16(a: u16, b: u16, cc: &mut ConditionCodes) -> u16 {
    let r32 = a as u32 + b as u32;
    let result = r32 as u16;
    cc.set_nz16(result);
    cc.set_overflow((a ^ result) & (b ^ result) & 0x8000 != 0);
    cc.set_carry(r32 > 0xFFFF);
    result
}

/// SUB16: result = a - b. Sets N, Z, V, C.
pub fn sub16(a: u16, b: u16, cc: &mut ConditionCodes) -> u16 {
    let r32 = (a as u32).wrapping_sub(b as u32);
    let result = r32 as u16;
    cc.set_nz16(result);
    cc.set_overflow((a ^ b) & (a ^ result) & 0x8000 != 0);
    cc.set_carry(a < b);
    result
}

/// CPX for MC6800/6802/6808: sets 16-bit Z, high-byte-only N and V, and leaves C unchanged.
pub fn cpx_6800(x: u16, op: u16, cc: &mut ConditionCodes) {
    let xh = (x >> 8) as u8;
    let mh = (op >> 8) as u8;
    let rh = xh.wrapping_sub(mh);
    cc.set_negative(rh & 0x80 != 0);
    cc.set_zero(x == op);
    cc.set_overflow((xh ^ mh) & (xh ^ rh) & 0x80 != 0);
}

// ---------------------------------------------------------------------------
// 16-bit load/store flag helpers
// ---------------------------------------------------------------------------

/// Set flags for a 16-bit load result. Sets N, Z, V=0.
pub fn ld16_flags(val: u16, cc: &mut ConditionCodes) {
    cc.set_nz16(val);
    cc.set_overflow(false);
}

/// Set flags for an 8-bit load result. Sets N, Z, V=0.
pub fn ld8_flags(val: u8, cc: &mut ConditionCodes) {
    cc.set_nz8(val);
    cc.set_overflow(false);
}

// ---------------------------------------------------------------------------
// Special operations
// ---------------------------------------------------------------------------

/// DAA: Decimal Adjust Accumulator. Adjusts A after BCD addition.
/// Sets N, Z, C (V is undefined).
pub fn daa(a: u8, cc: &mut ConditionCodes) -> u8 {
    let mut correction: u8 = 0;
    let mut carry = cc.carry();

    // Lower nibble
    if cc.half_carry() || (a & 0x0F) > 9 {
        correction |= 0x06;
    }

    // Upper nibble
    if carry || a > 0x99 {
        correction |= 0x60;
        carry = true;
    }

    let result = a.wrapping_add(correction);
    cc.set_nz8(result);
    cc.set_carry(carry);
    // V is undefined per spec
    result
}

/// MUL: unsigned multiply A × B → D.
///
/// On the MC6801, `MUL` sets `C` from bit 7 of accumulator B (bit 7 of the
/// 16-bit result) and leaves `N`, `Z`, and `V` unchanged.
pub fn mul(a: u8, b: u8, cc: &mut ConditionCodes) -> u16 {
    let result = (a as u16) * (b as u16);
    cc.set_carry(result & 0x0080 != 0); // bit 7 of low byte (B)
    result
}
