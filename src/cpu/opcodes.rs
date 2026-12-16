// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The oxide68 Contributors

//! Opcode dispatch and cycle tables for the Motorola 6800/6801 family.

// +-----+------+------+------+------+------+------+------+------+------+------+------+------+------+------+------+------+
// |     |                           | ACC  | ACC  | IND  | EXT  |        ACCA or SP         |         ACCB or X         |
// |     |                           |  A   |  B   |      |      | Imm  | Dir  | Ind  | Ext  | Imm  | Dir  | Ind  | Ext  |
// +-----+------+------+------+------+------+------+------+------+------+------+------+------+------+------+------+------+
// |MSB\L|   0  |   1  |   2  |   3  |   4  |   5  |   6  |   7  |   8  |   9  |   A  |   B  |   C  |   D  |   E  |   F  |
// +-----+------+------+------+------+------+------+------+------+------+------+------+------+------+------+------+------+
// | x0  |      | SBA  | BRA  | TSX  |            NEG            |                          SUB                          |
// | x1  | NOP  | CBA  | BRN  | INS  |                           |                          CMP                          |
// | x2  |      |      | BHI  | PULA |                           |                          SBC                          |
// | x3  |      |      | BLS  | PULB |            COM            |            SUBD           |            ADDD           |
// | x4  | LSRD |      | BCC  | DES  |            LSR            |                          AND                          |
// | x5  | ASLD |      | BCS  | TXS  |                           |                          BIT                          |
// | x6  | TAP  | TAB  | BNE  | PSHA |            ROR            |                          LDA                          |
// | x7  | TPA  | TBA  | BEQ  | PSHB |            ASR            |       |        STA        |      |        STA         |
// | x8  | INX  |      | BVC  | PULX |            ASL            |                          EOR                          |
// | x9  | DEX  | DAA  | BVS  | RTS  |            ROL            |                          ADC                          |
// | xA  | CLV  |      | BPL  | ABX  |            DEC            |                          ORA                          |
// | xB  | SEV  | ABA  | BMI  | RTI  |                           |                          ADD                          |
// | xC  | CLC  |      | BGE  | PSHX |            INC            |            CPX            |            LDD            |
// | xD  | SEC  |      | BLT  | MUL  |            TST            | BSR |      JSR            |      |     STD            |
// | xE  | CLI  |      | BGT  | WAI  |             |     JMP     |            LDS            |            LDX            |
// | xF  | SEI  |      | BLE  | SWI  |            CLR            |      |     STS            |      |     STX            |
// +-----+------+------+------+------+------+------+------+------+------+------+------+------+------+------+------+------+

use crate::alu;
use crate::cpu::{Cpu, CpuVariant, VEC_SWI};
use crate::memory::Memory;
use crate::registers::ConditionCodes;

/// Returns the base cycle count for a Motorola MC6801/MC6803 instruction.
///
/// Returns `0` for an empty slice or `1` for an unrecognised opcode.
pub fn instruction_cycles(bytes: &[u8]) -> u8 {
    instruction_cycles_for(CpuVariant::Mc6801, bytes)
}

/// Returns the base cycle count for an instruction on the given [`CpuVariant`].
///
/// Returns `0` for an empty slice or `1` for an unrecognised opcode.
pub fn instruction_cycles_for(variant: CpuVariant, bytes: &[u8]) -> u8 {
    match bytes.first().copied() {
        Some(op) => cycles(variant, op),
        None => 0,
    }
}

/// Base cycle counts for all MC6800 / MC6802 / MC6808 opcodes (0x00..0xFF).
/// `0` entries are undefined/illegal opcodes; `cycles()` normalises them to 1.
#[rustfmt::skip]
const CYCLES_6800: [u8; 256] = [
//  0   1   2   3   4   5   6   7   8   9   A   B   C   D   E   F
    0,  2,  0,  0,  0,  0,  2,  2,  4,  4,  2,  2,  2,  2,  2,  2, // 0x
    2,  2,  0,  0,  0,  0,  2,  2,  0,  2,  0,  2,  0,  0,  0,  0, // 1x
    4,  0,  4,  4,  4,  4,  4,  4,  4,  4,  4,  4,  4,  4,  4,  4, // 2x
    4,  4,  4,  4,  4,  4,  4,  4,  0,  5,  0, 10,  0,  0,  9, 12, // 3x
    2,  0,  0,  2,  2,  0,  2,  2,  2,  2,  2,  0,  2,  2,  0,  2, // 4x
    2,  0,  0,  2,  2,  0,  2,  2,  2,  2,  2,  0,  2,  2,  0,  2, // 5x
    7,  0,  0,  7,  7,  0,  7,  7,  7,  7,  7,  0,  7,  7,  4,  7, // 6x
    6,  0,  0,  6,  6,  0,  6,  6,  6,  6,  6,  0,  6,  6,  3,  6, // 7x
    2,  2,  2,  0,  2,  2,  2,  0,  2,  2,  2,  2,  3,  8,  3,  0, // 8x
    3,  3,  3,  0,  3,  3,  3,  4,  3,  3,  3,  3,  4,  0,  4,  5, // 9x
    5,  5,  5,  0,  5,  5,  5,  6,  5,  5,  5,  5,  6,  8,  6,  7, // Ax
    4,  4,  4,  0,  4,  4,  4,  5,  4,  4,  4,  4,  5,  9,  5,  6, // Bx
    2,  2,  2,  0,  2,  2,  2,  0,  2,  2,  2,  2,  0,  0,  3,  0, // Cx
    3,  3,  3,  0,  3,  3,  3,  4,  3,  3,  3,  3,  0,  0,  4,  5, // Dx
    5,  5,  5,  0,  5,  5,  5,  6,  5,  5,  5,  5,  0,  0,  6,  7, // Ex
    4,  4,  4,  0,  4,  4,  4,  5,  4,  4,  4,  4,  0,  0,  5,  6, // Fx
];

/// Base cycle counts for all MC6801 / MC6803 opcodes (0x00..0xFF).
/// `0` entries are undefined/illegal opcodes; `cycles()` normalises them to 1.
#[rustfmt::skip]
const CYCLES_6801: [u8; 256] = [
//  0   1   2   3   4   5   6   7   8   9   A   B   C   D   E   F
    0,  2,  0,  0,  3,  3,  2,  2,  3,  3,  2,  2,  2,  2,  2,  2, // 0x
    2,  2,  0,  0,  0,  0,  2,  2,  0,  2,  0,  2,  0,  0,  0,  0, // 1x
    3,  3,  3,  3,  3,  3,  3,  3,  3,  3,  3,  3,  3,  3,  3,  3, // 2x
    3,  3,  4,  4,  3,  3,  3,  3,  5,  5,  3, 10,  4, 10,  9, 12, // 3x
    2,  0,  0,  2,  2,  0,  2,  2,  2,  2,  2,  0,  2,  2,  0,  2, // 4x
    2,  0,  0,  2,  2,  0,  2,  2,  2,  2,  2,  0,  2,  2,  0,  2, // 5x
    6,  0,  0,  6,  6,  0,  6,  6,  6,  6,  6,  0,  6,  6,  3,  6, // 6x
    6,  0,  0,  6,  6,  0,  6,  6,  6,  6,  6,  0,  6,  6,  3,  6, // 7x
    2,  2,  2,  4,  2,  2,  2,  0,  2,  2,  2,  2,  4,  6,  3,  0, // 8x
    3,  3,  3,  5,  3,  3,  3,  3,  3,  3,  3,  3,  5,  5,  4,  4, // 9x
    4,  4,  4,  6,  4,  4,  4,  4,  4,  4,  4,  4,  6,  6,  5,  5, // Ax
    4,  4,  4,  6,  4,  4,  4,  4,  4,  4,  4,  4,  6,  6,  5,  5, // Bx
    2,  2,  2,  4,  2,  2,  2,  0,  2,  2,  2,  2,  3,  0,  3,  0, // Cx
    3,  3,  3,  5,  3,  3,  3,  3,  3,  3,  3,  3,  4,  4,  4,  4, // Dx
    4,  4,  4,  6,  4,  4,  4,  4,  4,  4,  4,  4,  5,  5,  5,  5, // Ex
    4,  4,  4,  6,  4,  4,  4,  4,  4,  4,  4,  4,  5,  5,  5,  5, // Fx
];

/// Returns the base cycle count for an opcode, normalising undefined (0) to 1.
pub(super) fn cycles(variant: CpuVariant, opcode: u8) -> u8 {
    let table = match variant {
        CpuVariant::Mc6800 => &CYCLES_6800,
        CpuVariant::Mc6801 => &CYCLES_6801,
    };
    let c = table[opcode as usize];
    if c == 0 { 1 } else { c }
}

impl Cpu {
    /// Execute a single opcode (already fetched from memory).
    pub(super) fn execute(&mut self, mem: &mut impl Memory, opcode: u8) {
        self.cycles += cycles(self.variant, opcode) as u64;

        match opcode {
            // =================================================================
            // 0x00-0x0F: Inherent — shifts and flag control
            // =================================================================
            0x01 => {} // NOP

            0x04 if self.variant == CpuVariant::Mc6801 => {
                // LSRD: logical shift right D (6801)
                let d = self.reg.d();
                let c = d & 0x0001 != 0;
                let result = d >> 1;
                self.reg.set_d(result);
                self.reg.cc.set_carry(c);
                self.reg.cc.set_negative(false);
                self.reg.cc.set_zero(result == 0);
                self.reg.cc.set_overflow(c);
            }
            0x05 if self.variant == CpuVariant::Mc6801 => {
                // ASLD: arithmetic shift left D (6801)
                let d = self.reg.d();
                let c = d & 0x8000 != 0;
                let result = d << 1;
                self.reg.set_d(result);
                self.reg.cc.set_carry(c);
                self.reg.cc.set_nz16(result);
                self.reg.cc.set_overflow(self.reg.cc.negative() ^ c);
            }
            0x06 => {
                // TAP: Transfer A to CC. Clearing I inhibits IRQ for one instruction.
                let was_masked = self.reg.cc.irq_inhibit();
                self.reg.cc = ConditionCodes::from_byte(self.reg.a);
                if was_masked && !self.reg.cc.irq_inhibit() {
                    self.irq_inhibit_next = true;
                }
            }
            0x07 => {
                // TPA: Transfer CC to A
                self.reg.a = self.reg.cc.to_byte();
            }
            0x08 => {
                // INX: X = X + 1. Sets Z only.
                self.reg.x = self.reg.x.wrapping_add(1);
                self.reg.cc.set_zero(self.reg.x == 0);
            }
            0x09 => {
                // DEX: X = X - 1. Sets Z only.
                self.reg.x = self.reg.x.wrapping_sub(1);
                self.reg.cc.set_zero(self.reg.x == 0);
            }
            0x0A => self.reg.cc.set_overflow(false), // CLV
            0x0B => self.reg.cc.set_overflow(true),  // SEV
            0x0C => self.reg.cc.set_carry(false),    // CLC
            0x0D => self.reg.cc.set_carry(true),     // SEC
            0x0E => {
                // CLI: Clear interrupt mask. Inhibits IRQ for one instruction.
                let was_masked = self.reg.cc.irq_inhibit();
                self.reg.cc.set_irq_inhibit(false);
                if was_masked {
                    self.irq_inhibit_next = true;
                }
            }
            0x0F => self.reg.cc.set_irq_inhibit(true), // SEI

            // =================================================================
            // 0x10-0x1F: Inherent — accumulator-to-accumulator operations
            // =================================================================
            0x10 => {
                // SBA: A = A - B
                self.reg.a = alu::sub8(self.reg.a, self.reg.b, &mut self.reg.cc);
            }
            0x11 => {
                // CBA: compare A and B (A - B, discard result)
                alu::sub8(self.reg.a, self.reg.b, &mut self.reg.cc);
            }
            0x16 => {
                // TAB: B = A. Sets N, Z, V=0.
                self.reg.b = self.reg.a;
                alu::ld8_flags(self.reg.b, &mut self.reg.cc);
            }
            0x17 => {
                // TBA: A = B. Sets N, Z, V=0.
                self.reg.a = self.reg.b;
                alu::ld8_flags(self.reg.a, &mut self.reg.cc);
            }
            0x19 => {
                // DAA: Decimal Adjust Accumulator A
                self.reg.a = alu::daa(self.reg.a, &mut self.reg.cc);
            }
            0x1B => {
                // ABA: A = A + B
                self.reg.a = alu::add8(self.reg.a, self.reg.b, &mut self.reg.cc);
            }

            // =================================================================
            // 0x20-0x2F: Branches (4 cycles on 6800, 3 cycles on 6801)
            // =================================================================
            0x20 => {
                // BRA
                let ea = self.addr_relative8(mem);
                self.reg.pc = ea;
            }
            0x21 if self.variant == CpuVariant::Mc6801 => {
                // BRN: branch never — consume offset but don't branch (6801)
                self.addr_relative8(mem);
            }
            0x22 => {
                // BHI: Z=0 and C=0
                let ea = self.addr_relative8(mem);
                if !self.reg.cc.zero() && !self.reg.cc.carry() {
                    self.reg.pc = ea;
                }
            }
            0x23 => {
                // BLS: Z=1 or C=1
                let ea = self.addr_relative8(mem);
                if self.reg.cc.zero() || self.reg.cc.carry() {
                    self.reg.pc = ea;
                }
            }
            0x24 => {
                // BCC/BHS: C=0
                let ea = self.addr_relative8(mem);
                if !self.reg.cc.carry() {
                    self.reg.pc = ea;
                }
            }
            0x25 => {
                // BCS/BLO: C=1
                let ea = self.addr_relative8(mem);
                if self.reg.cc.carry() {
                    self.reg.pc = ea;
                }
            }
            0x26 => {
                // BNE: Z=0
                let ea = self.addr_relative8(mem);
                if !self.reg.cc.zero() {
                    self.reg.pc = ea;
                }
            }
            0x27 => {
                // BEQ: Z=1
                let ea = self.addr_relative8(mem);
                if self.reg.cc.zero() {
                    self.reg.pc = ea;
                }
            }
            0x28 => {
                // BVC: V=0
                let ea = self.addr_relative8(mem);
                if !self.reg.cc.overflow() {
                    self.reg.pc = ea;
                }
            }
            0x29 => {
                // BVS: V=1
                let ea = self.addr_relative8(mem);
                if self.reg.cc.overflow() {
                    self.reg.pc = ea;
                }
            }
            0x2A => {
                // BPL: N=0
                let ea = self.addr_relative8(mem);
                if !self.reg.cc.negative() {
                    self.reg.pc = ea;
                }
            }
            0x2B => {
                // BMI: N=1
                let ea = self.addr_relative8(mem);
                if self.reg.cc.negative() {
                    self.reg.pc = ea;
                }
            }
            0x2C => {
                // BGE: N xor V = 0
                let ea = self.addr_relative8(mem);
                if self.reg.cc.negative() == self.reg.cc.overflow() {
                    self.reg.pc = ea;
                }
            }
            0x2D => {
                // BLT: N xor V = 1
                let ea = self.addr_relative8(mem);
                if self.reg.cc.negative() != self.reg.cc.overflow() {
                    self.reg.pc = ea;
                }
            }
            0x2E => {
                // BGT: Z=0 and (N xor V)=0
                let ea = self.addr_relative8(mem);
                if !self.reg.cc.zero() && (self.reg.cc.negative() == self.reg.cc.overflow()) {
                    self.reg.pc = ea;
                }
            }
            0x2F => {
                // BLE: Z=1 or (N xor V)=1
                let ea = self.addr_relative8(mem);
                if self.reg.cc.zero() || (self.reg.cc.negative() != self.reg.cc.overflow()) {
                    self.reg.pc = ea;
                }
            }

            // =================================================================
            // 0x30-0x3F: Stack and control instructions
            // =================================================================
            0x30 => {
                // TSX: X = S + 1
                self.reg.x = self.reg.s.wrapping_add(1);
            }
            0x31 => {
                // INS: S = S + 1
                self.reg.s = self.reg.s.wrapping_add(1);
            }
            0x32 => {
                // PULA: A = pull from S
                self.reg.a = self.pull_byte_s(mem);
            }
            0x33 => {
                // PULB: B = pull from S
                self.reg.b = self.pull_byte_s(mem);
            }
            0x34 => {
                // DES: S = S - 1
                self.reg.s = self.reg.s.wrapping_sub(1);
            }
            0x35 => {
                // TXS: S = X - 1
                self.reg.s = self.reg.x.wrapping_sub(1);
            }
            0x36 => {
                // PSHA: push A onto S
                self.push_byte_s(mem, self.reg.a);
            }
            0x37 => {
                // PSHB: push B onto S
                self.push_byte_s(mem, self.reg.b);
            }
            0x38 if self.variant == CpuVariant::Mc6801 => {
                // PULX: X = pull word from S (6801 specific)
                self.reg.x = self.pull_word_s(mem);
            }
            0x39 => {
                // RTS: PC = pull word from S
                self.reg.pc = self.pull_word_s(mem);
            }
            0x3A if self.variant == CpuVariant::Mc6801 => {
                // ABX: X = X + B (unsigned) (6801 specific)
                self.reg.x = self.reg.x.wrapping_add(self.reg.b as u16);
            }
            0x3B => {
                // RTI: restore CC, B, A, X, PC from stack
                let cc = self.pull_byte_s(mem);
                self.reg.cc = ConditionCodes::from_byte(cc);
                self.reg.b = self.pull_byte_s(mem);
                self.reg.a = self.pull_byte_s(mem);
                self.reg.x = self.pull_word_s(mem);
                self.reg.pc = self.pull_word_s(mem);
            }
            0x3C if self.variant == CpuVariant::Mc6801 => {
                // PSHX: push X onto S (6801 specific)
                self.push_word_s(mem, self.reg.x);
            }
            0x3D if self.variant == CpuVariant::Mc6801 => {
                // MUL: D = A * B (unsigned) (6801 specific)
                let result = alu::mul(self.reg.a, self.reg.b, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0x3E => {
                // WAI: push state, wait for interrupt.
                // The I bit is NOT changed; it is set only when the interrupt is
                // actually taken (just like a normal IRQ/NMI entry).
                self.push_entire_state(mem);
                self.wai = true;
            }
            0x3F => {
                // SWI: push state, set I, jump to SWI vector
                self.push_entire_state(mem);
                self.reg.cc.set_irq_inhibit(true);
                self.reg.pc = mem.read_word(VEC_SWI);
            }

            // =================================================================
            // 0x40-0x4F: A-register inherent operations
            // =================================================================
            0x40 => {
                self.reg.a = alu::neg8(self.reg.a, &mut self.reg.cc);
            } // NEGA
            0x43 => {
                self.reg.a = alu::com8(self.reg.a, &mut self.reg.cc);
            } // COMA
            0x44 => {
                self.reg.a = alu::lsr8(self.reg.a, &mut self.reg.cc);
            } // LSRA
            0x46 => {
                self.reg.a = alu::ror8(self.reg.a, &mut self.reg.cc);
            } // RORA
            0x47 => {
                self.reg.a = alu::asr8(self.reg.a, &mut self.reg.cc);
            } // ASRA
            0x48 => {
                self.reg.a = alu::asl8(self.reg.a, &mut self.reg.cc);
            } // ASLA
            0x49 => {
                self.reg.a = alu::rol8(self.reg.a, &mut self.reg.cc);
            } // ROLA
            0x4A => {
                self.reg.a = alu::dec8(self.reg.a, &mut self.reg.cc);
            } // DECA
            0x4C => {
                self.reg.a = alu::inc8(self.reg.a, &mut self.reg.cc);
            } // INCA
            0x4D => {
                alu::tst8(self.reg.a, &mut self.reg.cc);
            } // TSTA
            0x4F => {
                self.reg.a = alu::clr8(&mut self.reg.cc);
            } // CLRA

            // =================================================================
            // 0x50-0x5F: B-register inherent operations
            // =================================================================
            0x50 => {
                self.reg.b = alu::neg8(self.reg.b, &mut self.reg.cc);
            } // NEGB
            0x53 => {
                self.reg.b = alu::com8(self.reg.b, &mut self.reg.cc);
            } // COMB
            0x54 => {
                self.reg.b = alu::lsr8(self.reg.b, &mut self.reg.cc);
            } // LSRB
            0x56 => {
                self.reg.b = alu::ror8(self.reg.b, &mut self.reg.cc);
            } // RORB
            0x57 => {
                self.reg.b = alu::asr8(self.reg.b, &mut self.reg.cc);
            } // ASRB
            0x58 => {
                self.reg.b = alu::asl8(self.reg.b, &mut self.reg.cc);
            } // ASLB
            0x59 => {
                self.reg.b = alu::rol8(self.reg.b, &mut self.reg.cc);
            } // ROLB
            0x5A => {
                self.reg.b = alu::dec8(self.reg.b, &mut self.reg.cc);
            } // DECB
            0x5C => {
                self.reg.b = alu::inc8(self.reg.b, &mut self.reg.cc);
            } // INCB
            0x5D => {
                alu::tst8(self.reg.b, &mut self.reg.cc);
            } // TSTB
            0x5F => {
                self.reg.b = alu::clr8(&mut self.reg.cc);
            } // CLRB

            // =================================================================
            // 0x60-0x6F: Indexed read-modify-write and JMP
            // =================================================================
            0x60 => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::neg8);
            } // NEG idx
            0x63 => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::com8);
            } // COM idx
            0x64 => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::lsr8);
            } // LSR idx
            0x66 => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::ror8);
            } // ROR idx
            0x67 => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::asr8);
            } // ASR idx
            0x68 => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::asl8);
            } // ASL idx
            0x69 => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::rol8);
            } // ROL idx
            0x6A => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::dec8);
            } // DEC idx
            0x6C => {
                let ea = self.addr_indexed(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::inc8);
            } // INC idx
            0x6D => {
                let ea = self.addr_indexed(mem);
                let v = mem.read(ea);
                alu::tst8(v, &mut self.reg.cc);
            } // TST idx
            0x6E => {
                let ea = self.addr_indexed(mem);
                self.reg.pc = ea;
            } // JMP idx
            0x6F => {
                let ea = self.addr_indexed(mem);
                let r = alu::clr8(&mut self.reg.cc);
                mem.write(ea, r);
            } // CLR idx

            // =================================================================
            // 0x70-0x7F: Extended read-modify-write and JMP
            // =================================================================
            0x70 => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::neg8);
            } // NEG ext
            0x73 => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::com8);
            } // COM ext
            0x74 => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::lsr8);
            } // LSR ext
            0x76 => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::ror8);
            } // ROR ext
            0x77 => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::asr8);
            } // ASR ext
            0x78 => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::asl8);
            } // ASL ext
            0x79 => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::rol8);
            } // ROL ext
            0x7A => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::dec8);
            } // DEC ext
            0x7C => {
                let ea = self.addr_extended(mem);
                rmw8(mem, ea, &mut self.reg.cc, alu::inc8);
            } // INC ext
            0x7D => {
                let ea = self.addr_extended(mem);
                let v = mem.read(ea);
                alu::tst8(v, &mut self.reg.cc);
            } // TST ext
            0x7E => {
                let ea = self.addr_extended(mem);
                self.reg.pc = ea;
            } // JMP ext
            0x7F => {
                let ea = self.addr_extended(mem);
                let r = alu::clr8(&mut self.reg.cc);
                mem.write(ea, r);
            } // CLR ext

            // =================================================================
            // 0x80-0x8F: A-register immediate
            // =================================================================
            0x80 => {
                let op = self.fetch_byte(mem);
                self.reg.a = alu::sub8(self.reg.a, op, &mut self.reg.cc);
            } // SUBA imm
            0x81 => {
                let op = self.fetch_byte(mem);
                alu::sub8(self.reg.a, op, &mut self.reg.cc);
            } // CMPA imm
            0x82 => {
                let op = self.fetch_byte(mem);
                self.reg.a = alu::sbc8(self.reg.a, op, &mut self.reg.cc);
            } // SBCA imm
            0x83 if self.variant == CpuVariant::Mc6801 => {
                // SUBD imm (6801)
                let op = self.fetch_word(mem);
                let result = alu::sub16(self.reg.d(), op, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0x84 => {
                let op = self.fetch_byte(mem);
                self.reg.a = alu::and8(self.reg.a, op, &mut self.reg.cc);
            } // ANDA imm
            0x85 => {
                let op = self.fetch_byte(mem);
                alu::and8(self.reg.a, op, &mut self.reg.cc);
            } // BITA imm
            0x86 => {
                // LDA imm
                let op = self.fetch_byte(mem);
                self.reg.a = op;
                alu::ld8_flags(op, &mut self.reg.cc);
            }
            0x88 => {
                let op = self.fetch_byte(mem);
                self.reg.a = alu::eor8(self.reg.a, op, &mut self.reg.cc);
            } // EORA imm
            0x89 => {
                let op = self.fetch_byte(mem);
                self.reg.a = alu::adc8(self.reg.a, op, &mut self.reg.cc);
            } // ADCA imm
            0x8A => {
                let op = self.fetch_byte(mem);
                self.reg.a = alu::or8(self.reg.a, op, &mut self.reg.cc);
            } // ORA imm
            0x8B => {
                let op = self.fetch_byte(mem);
                self.reg.a = alu::add8(self.reg.a, op, &mut self.reg.cc);
            } // ADDA imm
            0x8C => {
                // CPX imm
                let op = self.fetch_word(mem);
                self.cpx(op);
            }
            0x8D => {
                // BSR rel
                let ea = self.addr_relative8(mem);
                self.push_word_s(mem, self.reg.pc);
                self.reg.pc = ea;
            }
            0x8E => {
                // LDS imm
                let op = self.fetch_word(mem);
                self.reg.s = op;
                alu::ld16_flags(op, &mut self.reg.cc);
            }

            // =================================================================
            // 0x90-0x9F: A-register direct
            // =================================================================
            0x90 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.a = alu::sub8(self.reg.a, op, &mut self.reg.cc);
            } // SUBA dir
            0x91 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                alu::sub8(self.reg.a, op, &mut self.reg.cc);
            } // CMPA dir
            0x92 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.a = alu::sbc8(self.reg.a, op, &mut self.reg.cc);
            } // SBCA dir
            0x93 if self.variant == CpuVariant::Mc6801 => {
                // SUBD dir (6801)
                let ea = self.addr_direct(mem);
                let op = mem.read_word(ea);
                let result = alu::sub16(self.reg.d(), op, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0x94 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.a = alu::and8(self.reg.a, op, &mut self.reg.cc);
            } // ANDA dir
            0x95 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                alu::and8(self.reg.a, op, &mut self.reg.cc);
            } // BITA dir
            0x96 => {
                // LDA dir
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.a = op;
                alu::ld8_flags(op, &mut self.reg.cc);
            }
            0x97 => {
                // STA dir
                let ea = self.addr_direct(mem);
                mem.write(ea, self.reg.a);
                alu::ld8_flags(self.reg.a, &mut self.reg.cc);
            }
            0x98 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.a = alu::eor8(self.reg.a, op, &mut self.reg.cc);
            } // EORA dir
            0x99 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.a = alu::adc8(self.reg.a, op, &mut self.reg.cc);
            } // ADCA dir
            0x9A => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.a = alu::or8(self.reg.a, op, &mut self.reg.cc);
            } // ORA dir
            0x9B => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.a = alu::add8(self.reg.a, op, &mut self.reg.cc);
            } // ADDA dir
            0x9C => {
                // CPX dir
                let ea = self.addr_direct(mem);
                let op = mem.read_word(ea);
                self.cpx(op);
            }
            0x9D if self.variant == CpuVariant::Mc6801 => {
                // JSR dir (6801)
                let ea = self.addr_direct(mem);
                self.push_word_s(mem, self.reg.pc);
                self.reg.pc = ea;
            }
            0x9E => {
                // LDS dir
                let ea = self.addr_direct(mem);
                let op = mem.read_word(ea);
                self.reg.s = op;
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0x9F => {
                // STS dir
                let ea = self.addr_direct(mem);
                mem.write_word(ea, self.reg.s);
                alu::ld16_flags(self.reg.s, &mut self.reg.cc);
            }

            // =================================================================
            // 0xA0-0xAF: A-register indexed
            // =================================================================
            0xA0 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.a = alu::sub8(self.reg.a, op, &mut self.reg.cc);
            } // SUBA idx
            0xA1 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                alu::sub8(self.reg.a, op, &mut self.reg.cc);
            } // CMPA idx
            0xA2 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.a = alu::sbc8(self.reg.a, op, &mut self.reg.cc);
            } // SBCA idx
            0xA3 if self.variant == CpuVariant::Mc6801 => {
                // SUBD idx (6801)
                let ea = self.addr_indexed(mem);
                let op = mem.read_word(ea);
                let result = alu::sub16(self.reg.d(), op, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0xA4 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.a = alu::and8(self.reg.a, op, &mut self.reg.cc);
            } // ANDA idx
            0xA5 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                alu::and8(self.reg.a, op, &mut self.reg.cc);
            } // BITA idx
            0xA6 => {
                // LDA idx
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.a = op;
                alu::ld8_flags(op, &mut self.reg.cc);
            }
            0xA7 => {
                // STA idx
                let ea = self.addr_indexed(mem);
                mem.write(ea, self.reg.a);
                alu::ld8_flags(self.reg.a, &mut self.reg.cc);
            }
            0xA8 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.a = alu::eor8(self.reg.a, op, &mut self.reg.cc);
            } // EORA idx
            0xA9 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.a = alu::adc8(self.reg.a, op, &mut self.reg.cc);
            } // ADCA idx
            0xAA => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.a = alu::or8(self.reg.a, op, &mut self.reg.cc);
            } // ORA idx
            0xAB => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.a = alu::add8(self.reg.a, op, &mut self.reg.cc);
            } // ADDA idx
            0xAC => {
                // CPX idx
                let ea = self.addr_indexed(mem);
                let op = mem.read_word(ea);
                self.cpx(op);
            }
            0xAD => {
                // JSR idx
                let ea = self.addr_indexed(mem);
                self.push_word_s(mem, self.reg.pc);
                self.reg.pc = ea;
            }
            0xAE => {
                // LDS idx
                let ea = self.addr_indexed(mem);
                let op = mem.read_word(ea);
                self.reg.s = op;
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xAF => {
                // STS idx
                let ea = self.addr_indexed(mem);
                mem.write_word(ea, self.reg.s);
                alu::ld16_flags(self.reg.s, &mut self.reg.cc);
            }

            // =================================================================
            // 0xB0-0xBF: A-register extended
            // =================================================================
            0xB0 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.a = alu::sub8(self.reg.a, op, &mut self.reg.cc);
            } // SUBA ext
            0xB1 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                alu::sub8(self.reg.a, op, &mut self.reg.cc);
            } // CMPA ext
            0xB2 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.a = alu::sbc8(self.reg.a, op, &mut self.reg.cc);
            } // SBCA ext
            0xB3 if self.variant == CpuVariant::Mc6801 => {
                // SUBD ext (6801)
                let ea = self.addr_extended(mem);
                let op = mem.read_word(ea);
                let result = alu::sub16(self.reg.d(), op, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0xB4 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.a = alu::and8(self.reg.a, op, &mut self.reg.cc);
            } // ANDA ext
            0xB5 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                alu::and8(self.reg.a, op, &mut self.reg.cc);
            } // BITA ext
            0xB6 => {
                // LDA ext
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.a = op;
                alu::ld8_flags(op, &mut self.reg.cc);
            }
            0xB7 => {
                // STA ext
                let ea = self.addr_extended(mem);
                mem.write(ea, self.reg.a);
                alu::ld8_flags(self.reg.a, &mut self.reg.cc);
            }
            0xB8 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.a = alu::eor8(self.reg.a, op, &mut self.reg.cc);
            } // EORA ext
            0xB9 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.a = alu::adc8(self.reg.a, op, &mut self.reg.cc);
            } // ADCA ext
            0xBA => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.a = alu::or8(self.reg.a, op, &mut self.reg.cc);
            } // ORA ext
            0xBB => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.a = alu::add8(self.reg.a, op, &mut self.reg.cc);
            } // ADDA ext
            0xBC => {
                // CPX ext
                let ea = self.addr_extended(mem);
                let op = mem.read_word(ea);
                self.cpx(op);
            }
            0xBD => {
                // JSR ext
                let ea = self.addr_extended(mem);
                self.push_word_s(mem, self.reg.pc);
                self.reg.pc = ea;
            }
            0xBE => {
                // LDS ext
                let ea = self.addr_extended(mem);
                let op = mem.read_word(ea);
                self.reg.s = op;
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xBF => {
                // STS ext
                let ea = self.addr_extended(mem);
                mem.write_word(ea, self.reg.s);
                alu::ld16_flags(self.reg.s, &mut self.reg.cc);
            }

            // =================================================================
            // 0xC0-0xCF: B-register immediate
            // =================================================================
            0xC0 => {
                let op = self.fetch_byte(mem);
                self.reg.b = alu::sub8(self.reg.b, op, &mut self.reg.cc);
            } // SUBB imm
            0xC1 => {
                let op = self.fetch_byte(mem);
                alu::sub8(self.reg.b, op, &mut self.reg.cc);
            } // CMPB imm
            0xC2 => {
                let op = self.fetch_byte(mem);
                self.reg.b = alu::sbc8(self.reg.b, op, &mut self.reg.cc);
            } // SBCB imm
            0xC3 if self.variant == CpuVariant::Mc6801 => {
                // ADDD imm (6801)
                let op = self.fetch_word(mem);
                let result = alu::add16(self.reg.d(), op, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0xC4 => {
                let op = self.fetch_byte(mem);
                self.reg.b = alu::and8(self.reg.b, op, &mut self.reg.cc);
            } // ANDB imm
            0xC5 => {
                let op = self.fetch_byte(mem);
                alu::and8(self.reg.b, op, &mut self.reg.cc);
            } // BITB imm
            0xC6 => {
                // LDB imm
                let op = self.fetch_byte(mem);
                self.reg.b = op;
                alu::ld8_flags(op, &mut self.reg.cc);
            }
            0xC8 => {
                let op = self.fetch_byte(mem);
                self.reg.b = alu::eor8(self.reg.b, op, &mut self.reg.cc);
            } // EORB imm
            0xC9 => {
                let op = self.fetch_byte(mem);
                self.reg.b = alu::adc8(self.reg.b, op, &mut self.reg.cc);
            } // ADCB imm
            0xCA => {
                let op = self.fetch_byte(mem);
                self.reg.b = alu::or8(self.reg.b, op, &mut self.reg.cc);
            } // ORB imm
            0xCB => {
                let op = self.fetch_byte(mem);
                self.reg.b = alu::add8(self.reg.b, op, &mut self.reg.cc);
            } // ADDB imm
            0xCC if self.variant == CpuVariant::Mc6801 => {
                // LDD imm (6801)
                let op = self.fetch_word(mem);
                self.reg.set_d(op);
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xCE => {
                // LDX imm
                let op = self.fetch_word(mem);
                self.reg.x = op;
                alu::ld16_flags(op, &mut self.reg.cc);
            }

            // =================================================================
            // 0xD0-0xDF: B-register direct
            // =================================================================
            0xD0 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.b = alu::sub8(self.reg.b, op, &mut self.reg.cc);
            } // SUBB dir
            0xD1 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                alu::sub8(self.reg.b, op, &mut self.reg.cc);
            } // CMPB dir
            0xD2 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.b = alu::sbc8(self.reg.b, op, &mut self.reg.cc);
            } // SBCB dir
            0xD3 if self.variant == CpuVariant::Mc6801 => {
                // ADDD dir (6801)
                let ea = self.addr_direct(mem);
                let op = mem.read_word(ea);
                let result = alu::add16(self.reg.d(), op, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0xD4 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.b = alu::and8(self.reg.b, op, &mut self.reg.cc);
            } // ANDB dir
            0xD5 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                alu::and8(self.reg.b, op, &mut self.reg.cc);
            } // BITB dir
            0xD6 => {
                // LDB dir
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.b = op;
                alu::ld8_flags(op, &mut self.reg.cc);
            }
            0xD7 => {
                // STB dir
                let ea = self.addr_direct(mem);
                mem.write(ea, self.reg.b);
                alu::ld8_flags(self.reg.b, &mut self.reg.cc);
            }
            0xD8 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.b = alu::eor8(self.reg.b, op, &mut self.reg.cc);
            } // EORB dir
            0xD9 => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.b = alu::adc8(self.reg.b, op, &mut self.reg.cc);
            } // ADCB dir
            0xDA => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.b = alu::or8(self.reg.b, op, &mut self.reg.cc);
            } // ORB dir
            0xDB => {
                let ea = self.addr_direct(mem);
                let op = mem.read(ea);
                self.reg.b = alu::add8(self.reg.b, op, &mut self.reg.cc);
            } // ADDB dir
            0xDC if self.variant == CpuVariant::Mc6801 => {
                // LDD dir (6801)
                let ea = self.addr_direct(mem);
                let op = mem.read_word(ea);
                self.reg.set_d(op);
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xDD if self.variant == CpuVariant::Mc6801 => {
                // STD dir (6801)
                let ea = self.addr_direct(mem);
                let d = self.reg.d();
                mem.write_word(ea, d);
                alu::ld16_flags(d, &mut self.reg.cc);
            }
            0xDE => {
                // LDX dir
                let ea = self.addr_direct(mem);
                let op = mem.read_word(ea);
                self.reg.x = op;
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xDF => {
                // STX dir
                let ea = self.addr_direct(mem);
                mem.write_word(ea, self.reg.x);
                alu::ld16_flags(self.reg.x, &mut self.reg.cc);
            }

            // =================================================================
            // 0xE0-0xEF: B-register indexed
            // =================================================================
            0xE0 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.b = alu::sub8(self.reg.b, op, &mut self.reg.cc);
            } // SUBB idx
            0xE1 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                alu::sub8(self.reg.b, op, &mut self.reg.cc);
            } // CMPB idx
            0xE2 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.b = alu::sbc8(self.reg.b, op, &mut self.reg.cc);
            } // SBCB idx
            0xE3 if self.variant == CpuVariant::Mc6801 => {
                // ADDD idx (6801)
                let ea = self.addr_indexed(mem);
                let op = mem.read_word(ea);
                let result = alu::add16(self.reg.d(), op, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0xE4 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.b = alu::and8(self.reg.b, op, &mut self.reg.cc);
            } // ANDB idx
            0xE5 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                alu::and8(self.reg.b, op, &mut self.reg.cc);
            } // BITB idx
            0xE6 => {
                // LDB idx
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.b = op;
                alu::ld8_flags(op, &mut self.reg.cc);
            }
            0xE7 => {
                // STB idx
                let ea = self.addr_indexed(mem);
                mem.write(ea, self.reg.b);
                alu::ld8_flags(self.reg.b, &mut self.reg.cc);
            }
            0xE8 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.b = alu::eor8(self.reg.b, op, &mut self.reg.cc);
            } // EORB idx
            0xE9 => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.b = alu::adc8(self.reg.b, op, &mut self.reg.cc);
            } // ADCB idx
            0xEA => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.b = alu::or8(self.reg.b, op, &mut self.reg.cc);
            } // ORB idx
            0xEB => {
                let ea = self.addr_indexed(mem);
                let op = mem.read(ea);
                self.reg.b = alu::add8(self.reg.b, op, &mut self.reg.cc);
            } // ADDB idx
            0xEC if self.variant == CpuVariant::Mc6801 => {
                // LDD idx (6801)
                let ea = self.addr_indexed(mem);
                let op = mem.read_word(ea);
                self.reg.set_d(op);
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xED if self.variant == CpuVariant::Mc6801 => {
                // STD idx (6801)
                let ea = self.addr_indexed(mem);
                let d = self.reg.d();
                mem.write_word(ea, d);
                alu::ld16_flags(d, &mut self.reg.cc);
            }
            0xEE => {
                // LDX idx
                let ea = self.addr_indexed(mem);
                let op = mem.read_word(ea);
                self.reg.x = op;
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xEF => {
                // STX idx
                let ea = self.addr_indexed(mem);
                mem.write_word(ea, self.reg.x);
                alu::ld16_flags(self.reg.x, &mut self.reg.cc);
            }

            // =================================================================
            // 0xF0-0xFF: B-register extended
            // =================================================================
            0xF0 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.b = alu::sub8(self.reg.b, op, &mut self.reg.cc);
            } // SUBB ext
            0xF1 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                alu::sub8(self.reg.b, op, &mut self.reg.cc);
            } // CMPB ext
            0xF2 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.b = alu::sbc8(self.reg.b, op, &mut self.reg.cc);
            } // SBCB ext
            0xF3 if self.variant == CpuVariant::Mc6801 => {
                // ADDD ext (6801)
                let ea = self.addr_extended(mem);
                let op = mem.read_word(ea);
                let result = alu::add16(self.reg.d(), op, &mut self.reg.cc);
                self.reg.set_d(result);
            }
            0xF4 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.b = alu::and8(self.reg.b, op, &mut self.reg.cc);
            } // ANDB ext
            0xF5 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                alu::and8(self.reg.b, op, &mut self.reg.cc);
            } // BITB ext
            0xF6 => {
                // LDB ext
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.b = op;
                alu::ld8_flags(op, &mut self.reg.cc);
            }
            0xF7 => {
                // STB ext
                let ea = self.addr_extended(mem);
                mem.write(ea, self.reg.b);
                alu::ld8_flags(self.reg.b, &mut self.reg.cc);
            }
            0xF8 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.b = alu::eor8(self.reg.b, op, &mut self.reg.cc);
            } // EORB ext
            0xF9 => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.b = alu::adc8(self.reg.b, op, &mut self.reg.cc);
            } // ADCB ext
            0xFA => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.b = alu::or8(self.reg.b, op, &mut self.reg.cc);
            } // ORB ext
            0xFB => {
                let ea = self.addr_extended(mem);
                let op = mem.read(ea);
                self.reg.b = alu::add8(self.reg.b, op, &mut self.reg.cc);
            } // ADDB ext
            0xFC if self.variant == CpuVariant::Mc6801 => {
                // LDD ext (6801)
                let ea = self.addr_extended(mem);
                let op = mem.read_word(ea);
                self.reg.set_d(op);
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xFD if self.variant == CpuVariant::Mc6801 => {
                // STD ext (6801)
                let ea = self.addr_extended(mem);
                let d = self.reg.d();
                mem.write_word(ea, d);
                alu::ld16_flags(d, &mut self.reg.cc);
            }
            0xFE => {
                // LDX ext
                let ea = self.addr_extended(mem);
                let op = mem.read_word(ea);
                self.reg.x = op;
                alu::ld16_flags(op, &mut self.reg.cc);
            }
            0xFF => {
                // STX ext
                let ea = self.addr_extended(mem);
                mem.write_word(ea, self.reg.x);
                alu::ld16_flags(self.reg.x, &mut self.reg.cc);
            }

            _ => {
                // Undefined/illegal opcode: mark illegal flag
                self.illegal = true;
            }
        }
    }

    fn cpx(&mut self, op: u16) {
        match self.variant {
            CpuVariant::Mc6800 => alu::cpx_6800(self.reg.x, op, &mut self.reg.cc),
            CpuVariant::Mc6801 => {
                alu::sub16(self.reg.x, op, &mut self.reg.cc);
            }
        }
    }
}

fn rmw8(
    mem: &mut impl Memory,
    addr: u16,
    cc: &mut ConditionCodes,
    op: impl FnOnce(u8, &mut ConditionCodes) -> u8,
) {
    let value = mem.read(addr);
    mem.write(addr, op(value, cc));
}
