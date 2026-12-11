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

use core::fmt;

// ---------------------------------------------------------------------------
// Condition Code Register
// ---------------------------------------------------------------------------

/// Bit positions in the CC register (6801 hardware layout: H I N Z V C).
pub(crate) const CC_C: u8 = 0x01; // Carry
pub(crate) const CC_V: u8 = 0x02; // Overflow
pub(crate) const CC_Z: u8 = 0x04; // Zero
pub(crate) const CC_N: u8 = 0x08; // Negative
pub(crate) const CC_I: u8 = 0x10; // IRQ inhibit
pub(crate) const CC_H: u8 = 0x20; // Half-carry
const CC_FIXED: u8 = 0xC0; // Bits 7 and 6 read as ones.

/// The 6801 Condition Code register, stored as a packed byte.
///
/// `#[repr(transparent)]` guarantees that this type has exactly the same
/// memory layout as a `u8`, making it safe to use in `#[repr(C)]` structs
/// and directly accessible from JIT-emitted code.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ConditionCodes(pub(crate) u8);
impl ConditionCodes {
    pub const fn new() -> Self {
        Self::from_byte(0)
    }

    pub const fn from_byte(b: u8) -> Self {
        Self(b | CC_FIXED)
    }

    pub const fn to_byte(self) -> u8 {
        self.0 | CC_FIXED
    }

    // ---- flag readers ----

    pub const fn carry(self) -> bool {
        self.0 & CC_C != 0
    }
    pub const fn overflow(self) -> bool {
        self.0 & CC_V != 0
    }
    pub const fn zero(self) -> bool {
        self.0 & CC_Z != 0
    }
    pub const fn negative(self) -> bool {
        self.0 & CC_N != 0
    }
    pub const fn irq_inhibit(self) -> bool {
        self.0 & CC_I != 0
    }
    pub const fn half_carry(self) -> bool {
        self.0 & CC_H != 0
    }

    // ---- flag writers ----

    pub fn set_carry(&mut self, v: bool) {
        self.set_bit(CC_C, v);
    }
    pub fn set_overflow(&mut self, v: bool) {
        self.set_bit(CC_V, v);
    }
    pub fn set_zero(&mut self, v: bool) {
        self.set_bit(CC_Z, v);
    }
    pub fn set_negative(&mut self, v: bool) {
        self.set_bit(CC_N, v);
    }
    pub fn set_irq_inhibit(&mut self, v: bool) {
        self.set_bit(CC_I, v);
    }
    pub fn set_half_carry(&mut self, v: bool) {
        self.set_bit(CC_H, v);
    }

    /// Set N and Z based on an 8-bit result.
    pub fn set_nz8(&mut self, val: u8) {
        self.set_negative(val & 0x80 != 0);
        self.set_zero(val == 0);
    }

    /// Set N and Z based on a 16-bit result.
    pub fn set_nz16(&mut self, val: u16) {
        self.set_negative(val & 0x8000 != 0);
        self.set_zero(val == 0);
    }

    fn set_bit(&mut self, mask: u8, v: bool) {
        if v {
            self.0 |= mask;
        } else {
            self.0 &= !mask;
        }
    }
}

impl Default for ConditionCodes {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for ConditionCodes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Display for ConditionCodes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CC({:02X} {}{}{}{}{}{})",
            self.to_byte(),
            if self.half_carry() { 'H' } else { '.' },
            if self.irq_inhibit() { 'I' } else { '.' },
            if self.negative() { 'N' } else { '.' },
            if self.zero() { 'Z' } else { '.' },
            if self.overflow() { 'V' } else { '.' },
            if self.carry() { 'C' } else { '.' },
        )
    }
}

// ---------------------------------------------------------------------------
// Register file
// ---------------------------------------------------------------------------

/// The 6801 programmer-visible register set.
///
/// Accumulator D is the 16-bit concatenation of A (high byte) and B (low byte).
/// Access D as a 16-bit value via the [`d`](Registers::d) / [`set_d`](Registers::set_d) methods.
///
/// `#[repr(C)]` guarantees a stable, predictable memory layout for use in
/// JIT-compiled code and FFI contexts. Field offsets (bytes):
/// `a`=0, `b`=1, `x`=2, `s`=4, `pc`=6, `cc`=8. Total size: 10 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Registers {
    /// Accumulator A
    pub a: u8,
    /// Accumulator B
    pub b: u8,
    /// Index register X
    pub x: u16,
    /// Stack pointer S
    pub s: u16,
    /// Program counter
    pub pc: u16,
    /// Condition codes
    pub cc: ConditionCodes,
}

impl Registers {
    pub const fn new() -> Self {
        Self {
            a: 0,
            b: 0,
            x: 0,
            s: 0,
            pc: 0,
            cc: ConditionCodes::new(),
        }
    }

    /// Read accumulator D (A:B as a 16-bit value).
    pub const fn d(self) -> u16 {
        ((self.a as u16) << 8) | (self.b as u16)
    }

    /// Write accumulator D (sets both A and B).
    pub fn set_d(&mut self, val: u16) {
        self.a = (val >> 8) as u8;
        self.b = val as u8;
    }
}

impl fmt::Display for Registers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PC={:04X} A={:02X} B={:02X} X={:04X} S={:04X} {}",
            self.pc, self.a, self.b, self.x, self.s, self.cc,
        )
    }
}
