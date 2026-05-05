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

use crate::memory::Memory;
use crate::peripheral::BusSignals;
use crate::registers::Registers;

mod opcodes;

pub use opcodes::instruction_cycles;

// ---------------------------------------------------------------------------
// Interrupt vector addresses
// ---------------------------------------------------------------------------

pub const VEC_RESET: u16 = 0xFFFE;
pub const VEC_NMI: u16 = 0xFFFC;
pub const VEC_SWI: u16 = 0xFFFA;
pub const VEC_IRQ: u16 = 0xFFF8;
pub const VEC_TIMER_IC: u16 = 0xFFF6; // Timer Input Capture
pub const VEC_TIMER_OC: u16 = 0xFFF4; // Timer Output Compare
pub const VEC_TIMER_OV: u16 = 0xFFF2; // Timer Overflow
pub const VEC_SCI: u16 = 0xFFF0; // Serial Communications Interface

// ---------------------------------------------------------------------------
// CPU state
// ---------------------------------------------------------------------------

/// Motorola 6801 CPU emulator.
#[derive(Clone)]
pub struct Cpu {
    /// Programmer-visible registers.
    pub(super) reg: Registers,
    /// Total elapsed cycles since reset.
    cycles: u64,
    /// CPU execution has been explicitly halted by an instruction.
    halted: bool,
    /// Sticky status bit set when an illegal opcode is executed.
    illegal: bool,

    // ---- interrupt state ----
    /// Pending interrupt lines: `BusSignals::NMI | BusSignals::IRQ`.
    ///
    /// `NMI` is an edge latch (set externally, cleared when serviced).
    /// `IRQ` mirrors the physical pin level.
    int_lines: BusSignals,
    /// WAI: entire state already pushed, waiting for a serviceable interrupt.
    wai: bool,
    /// Pending real I-bit value after TAP instruction.
    ///
    /// When TAP executes, it forces I=1 for the rest of that instruction and
    /// stores the actual requested value here. At the start of the next step
    /// this value is applied to the CC register.
    itmp: Option<bool>,
}

impl Cpu {
    /// Create a new CPU with all state zeroed.
    pub fn new() -> Self {
        Self {
            reg: Registers::new(),
            cycles: 0,
            halted: false,
            illegal: false,
            int_lines: BusSignals::default(),
            wai: false,
            itmp: None,
        }
    }

    /// Hardware reset: read PC from reset vector, set I, clear state.
    pub fn reset(&mut self, mem: &mut impl Memory) {
        self.reg = Registers::new();
        self.reg.cc.set_irq_inhibit(true);
        self.reg.pc = mem.read_word(VEC_RESET);
        self.cycles = 0;
        self.halted = false;
        self.illegal = false;
        self.int_lines = BusSignals::default();
        self.wai = false;
        self.itmp = None;
    }

    /// Read-only access to the programmer-visible registers.
    pub fn registers(&self) -> &Registers {
        &self.reg
    }

    /// Mutable access to the programmer-visible registers.
    pub fn registers_mut(&mut self) -> &mut Registers {
        &mut self.reg
    }

    /// Total elapsed cycles since the last [`Self::reset`].
    pub fn cycles(&self) -> u64 {
        self.cycles
    }

    /// `true` if the CPU has been halted by a halt instruction.
    pub fn halted(&self) -> bool {
        self.halted
    }

    /// Assert or de-assert the halted state.
    pub fn set_halted(&mut self, active: bool) {
        self.halted = active;
    }

    /// Sticky flag set when an illegal opcode is executed.
    pub fn illegal(&self) -> bool {
        self.illegal
    }

    /// Clear the illegal opcode flag.
    pub fn clear_illegal(&mut self) {
        self.illegal = false;
    }

    /// Assert or de-assert the IRQ line (level-triggered).
    pub fn set_irq(&mut self, active: bool) {
        if active {
            self.int_lines.insert(BusSignals::IRQ);
        } else {
            self.int_lines.remove(BusSignals::IRQ);
        }
    }

    /// Trigger an NMI (edge-triggered).
    pub fn trigger_nmi(&mut self) {
        self.int_lines.insert(BusSignals::NMI);
    }

    /// Apply a snapshot of bus signals to the CPU, handling NMI edge detection.
    ///
    /// Call this from the host loop whenever [`BusSignals`] change. Passing the
    /// previous snapshot allows the CPU to detect the NMI rising edge internally.
    pub fn apply_signals(&mut self, signals: BusSignals, prev: BusSignals) {
        // NMI: edge-triggered — latch on rising edge only
        if signals.contains(BusSignals::NMI) && !prev.contains(BusSignals::NMI) {
            self.trigger_nmi();
        }
        // All maskable signals (IRQ, TIMER_OC, TIMER_OV): level-triggered, mirror current state.
        for sig in [BusSignals::IRQ, BusSignals::TIMER_OC, BusSignals::TIMER_OV] {
            if signals.contains(sig) {
                self.int_lines.insert(sig);
            } else {
                self.int_lines.remove(sig);
            }
        }
    }

    /// Execute a single instruction (or handle a pending interrupt).
    /// Returns the number of cycles consumed, or 1 if the CPU is halted/WAI.
    pub fn step(&mut self, mem: &mut impl Memory) -> u64 {
        if self.halted {
            return 1;
        }

        // Consume the deferred TAP I-bit update (applied at start of next step).
        if let Some(i) = self.itmp.take() {
            self.reg.cc.set_irq_inhibit(i);
        }

        let start_cycles = self.cycles;

        // WAI state: registers already pushed, waiting for a serviceable interrupt.
        if self.wai {
            let serviceable = self.int_lines.contains(BusSignals::NMI)
                || (!self.reg.cc.irq_inhibit() && self.int_lines.intersects(BusSignals::MASKABLE));
            if !serviceable {
                self.cycles += 1;
                return 1;
            }
        }

        // Check pending interrupts (priority: NMI > IRQ)
        if self.check_interrupts(mem) {
            return self.cycles - start_cycles;
        }

        // Fetch and execute one instruction
        let opcode = self.fetch_byte(mem);
        self.execute(mem, opcode);

        self.cycles - start_cycles
    }

    /// Run until at least `cycle_budget` cycles have been consumed.
    pub fn run(&mut self, mem: &mut impl Memory, cycle_budget: u64) -> u64 {
        let start_cycles = self.cycles;
        let target = self.cycles + cycle_budget;
        while self.cycles < target && !self.halted {
            self.step(mem);
        }
        self.cycles - start_cycles
    }

    // ---- interrupt logic ----

    fn check_interrupts(&mut self, mem: &mut impl Memory) -> bool {
        if self.int_lines.is_empty() {
            return false;
        }

        // NMI (edge-triggered, highest priority): clear the latch on service.
        if self.int_lines.contains(BusSignals::NMI) {
            self.int_lines.remove(BusSignals::NMI);
            if !self.wai {
                self.push_entire_state(mem);
            }
            self.wai = false;
            self.reg.cc.set_irq_inhibit(true);
            self.reg.pc = mem.read_word(VEC_NMI);
            self.cycles += 12;
            return true;
        }

        // All remaining interrupts are masked by the I bit.
        if self.reg.cc.irq_inhibit() {
            return false;
        }

        // Helper: take a maskable interrupt (level-triggered — do NOT clear from int_lines).
        macro_rules! take_maskable {
            ($vec:expr) => {{
                if !self.wai {
                    self.push_entire_state(mem);
                }
                self.wai = false;
                self.reg.cc.set_irq_inhibit(true);
                self.reg.pc = mem.read_word($vec);
                self.cycles += 12;
                return true;
            }};
        }

        // External IRQ (priority 1).
        if self.int_lines.contains(BusSignals::IRQ) {
            take_maskable!(VEC_IRQ);
        }
        // Timer Output Compare (priority 2).
        if self.int_lines.contains(BusSignals::TIMER_OC) {
            take_maskable!(VEC_TIMER_OC);
        }
        // Timer Overflow (priority 3).
        if self.int_lines.contains(BusSignals::TIMER_OV) {
            take_maskable!(VEC_TIMER_OV);
        }

        false
    }

    // ---- stack helpers (6800 convention) ----
    //
    // The 6800 SP points to the next free (empty) slot below the last pushed byte.
    //
    //   Push byte:  mem[SP] = val;  SP -= 1
    //   Pull byte:  SP += 1;  val = mem[SP]
    //   Push word:  write_word(SP-1, val);  SP -= 2  → hi at [SP-1], lo at [SP]
    //   Pull word:  hi:lo = read_word(SP+1);  SP += 2

    /// Push a byte onto the hardware stack.
    pub(super) fn push_byte_s(&mut self, mem: &mut impl Memory, val: u8) {
        mem.write(self.reg.s, val);
        self.reg.s = self.reg.s.wrapping_sub(1);
    }

    /// Push a 16-bit word onto the hardware stack (big-endian: hi at lower address).
    pub(super) fn push_word_s(&mut self, mem: &mut impl Memory, val: u16) {
        mem.write_word(self.reg.s.wrapping_sub(1), val);
        self.reg.s = self.reg.s.wrapping_sub(2);
    }

    /// Pull a byte from the hardware stack.
    pub(super) fn pull_byte_s(&mut self, mem: &mut impl Memory) -> u8 {
        self.reg.s = self.reg.s.wrapping_add(1);
        mem.read(self.reg.s)
    }

    /// Pull a 16-bit word from the hardware stack.
    pub(super) fn pull_word_s(&mut self, mem: &mut impl Memory) -> u16 {
        let val = mem.read_word(self.reg.s.wrapping_add(1));
        self.reg.s = self.reg.s.wrapping_add(2);
        val
    }

    /// Push the entire register state onto S (used by NMI, IRQ, SWI, WAI).
    ///
    /// Stack layout (high address to low address after push):
    /// PC_lo, PC_hi, X_lo, X_hi, A, B, CC
    pub(super) fn push_entire_state(&mut self, mem: &mut impl Memory) {
        self.push_word_s(mem, self.reg.pc);
        self.push_word_s(mem, self.reg.x);
        self.push_byte_s(mem, self.reg.a);
        self.push_byte_s(mem, self.reg.b);
        self.push_byte_s(mem, self.reg.cc.to_byte());
    }

    // ---- instruction fetch helpers ----

    /// Fetch a byte from [PC] and advance PC.
    pub(super) fn fetch_byte(&mut self, mem: &mut impl Memory) -> u8 {
        let val = mem.read(self.reg.pc);
        self.reg.pc = self.reg.pc.wrapping_add(1);
        val
    }

    /// Fetch a big-endian 16-bit word from [PC] and advance PC by 2.
    pub(super) fn fetch_word(&mut self, mem: &mut impl Memory) -> u16 {
        let val = mem.read_word(self.reg.pc);
        self.reg.pc = self.reg.pc.wrapping_add(2);
        val
    }

    // ---- addressing mode helpers ----

    /// Direct addressing: fetch u8 zero-page offset → effective address (0x00..0xFF).
    pub(super) fn addr_direct(&mut self, mem: &mut impl Memory) -> u16 {
        self.fetch_byte(mem) as u16
    }

    /// Extended addressing: fetch 16-bit absolute address.
    pub(super) fn addr_extended(&mut self, mem: &mut impl Memory) -> u16 {
        self.fetch_word(mem)
    }

    /// Indexed addressing: EA = X + 8-bit unsigned post-byte.
    pub(super) fn addr_indexed(&mut self, mem: &mut impl Memory) -> u16 {
        crate::addressing::indexed(self, mem)
    }

    /// Relative 8-bit: signed offset from current PC.
    pub(super) fn addr_relative8(&mut self, mem: &mut impl Memory) -> u16 {
        let offset = self.fetch_byte(mem) as i8 as i16 as u16;
        self.reg.pc.wrapping_add(offset)
    }
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Cpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} cyc={}", self.reg, self.cycles)
    }
}

use std::fmt;
