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

//! Indexed addressing mode decoder for the 6801.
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
