// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The oxide68 Contributors

//! Indexed addressing mode decoder for the Motorola 6800/6801 family.
//!
//! The 6801 has a single indexed addressing mode: EA = X + 8-bit unsigned offset.

use crate::cpu::Cpu;
use crate::memory::Memory;

/// Decode the indexed post-byte and return the effective address.
///
/// The post-byte is an unsigned 8-bit offset added to the X register.
pub fn indexed(cpu: &mut Cpu, mem: &mut impl Memory) -> u16 {
    let offset = cpu.fetch_byte(mem) as u16;
    cpu.reg.x.wrapping_add(offset)
}
