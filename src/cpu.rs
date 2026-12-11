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

const RESET_VECTOR_CYCLES: u64 = 2;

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
    /// Last sampled input levels, also updated by the direct IRQ setter.
    input_pins: BusSignals,
    /// NMI edge latch, cleared when serviced or reset.
    nmi_pending: bool,
    /// RESET was sampled and the vector still needs to be fetched on release.
    reset_pending: bool,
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
    /// Create a new CPU with the registers and execution state initialized.
    pub fn new() -> Self {
        Self {
            reg: Registers::new(),
            cycles: 0,
            halted: false,
            illegal: false,
            input_pins: BusSignals::EMPTY,
            nmi_pending: false,
            reset_pending: false,
            wai: false,
            itmp: None,
        }
    }

    /// Immediately fetch the reset vector, set I, and zero the cycle counter.
    ///
    /// Sampled input levels are preserved. If RESET is held, subsequent steps
    /// idle until it is released and then fetch the vector again.
    pub fn reset(&mut self, mem: &mut impl Memory) {
        self.reg = Registers::new();
        self.reg.cc.set_irq_inhibit(true);
        self.reg.pc = mem.read_word(VEC_RESET);
        self.cycles = 0;
        self.halted = false;
        self.illegal = false;
        self.nmi_pending = false;
        self.reset_pending = self.input_pins.contains(BusSignals::RESET);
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
            self.input_pins.insert(BusSignals::IRQ);
        } else {
            self.input_pins.remove(BusSignals::IRQ);
        }
    }

    /// Trigger an NMI (edge-triggered).
    pub fn trigger_nmi(&mut self) {
        self.nmi_pending = true;
    }

    /// Apply a complete snapshot of bus signals. NMI latches on a rising edge.
    ///
    /// [`Self::step`] gives RESET priority over interrupts and halt. Reset the
    /// memory map and peripherals separately if emulating a board-wide reset.
    #[inline]
    pub fn apply_signals(&mut self, signals: BusSignals) {
        if signals != self.input_pins {
            if signals.contains(BusSignals::NMI) && !self.input_pins.contains(BusSignals::NMI) {
                self.trigger_nmi();
            }
            self.reset_pending |= signals.contains(BusSignals::RESET);
            self.input_pins = signals;
        }
    }

    /// Execute a single instruction, service an interrupt, or advance reset.
    ///
    /// A step idles for one cycle while RESET is held or WAI is waiting.
    /// When RESET is released, the two vector reads start a new cycle count.
    /// A halted CPU without a pending reset returns zero.
    pub fn step(&mut self, mem: &mut impl Memory) -> u64 {
        if self.reset_pending {
            if self.input_pins.contains(BusSignals::RESET) {
                self.cycles += 1;
                return 1;
            }
            self.reset(mem);
            self.cycles = RESET_VECTOR_CYCLES;
            return RESET_VECTOR_CYCLES;
        }
        if self.halted {
            return 0;
        }

        // Consume the deferred TAP I-bit update (applied at start of next step).
        if let Some(i) = self.itmp.take() {
            self.reg.cc.set_irq_inhibit(i);
        }

        let start_cycles = self.cycles;

        if self.check_interrupts(mem) {
            return self.cycles - start_cycles;
        }

        if self.wai {
            self.cycles += 1;
            return 1;
        }

        // Fetch and execute one instruction
        let opcode = self.fetch_byte(mem);
        self.execute(mem, opcode);

        self.cycles - start_cycles
    }

    /// Run until at least `cycle_budget` cycles have been consumed or the CPU
    /// halts with no reset pending. Returns elapsed cycles across any reset.
    ///
    /// Drive peripherals and sample pins between individual steps when
    /// emulating a system with clocked devices.
    pub fn run(&mut self, mem: &mut impl Memory, cycle_budget: u64) -> u64 {
        let mut elapsed = 0u64;
        while elapsed < cycle_budget {
            let cycles = self.step(mem);
            if cycles == 0 {
                break;
            }
            elapsed = elapsed.saturating_add(cycles);
        }
        elapsed
    }

    // ---- interrupt logic ----

    fn check_interrupts(&mut self, mem: &mut impl Memory) -> bool {
        let vector = if self.nmi_pending {
            self.nmi_pending = false;
            VEC_NMI
        } else if self.reg.cc.irq_inhibit() {
            return false;
        } else if self.input_pins.contains(BusSignals::IRQ) {
            VEC_IRQ
        } else if self.input_pins.contains(BusSignals::TIMER_OC) {
            VEC_TIMER_OC
        } else if self.input_pins.contains(BusSignals::TIMER_OV) {
            VEC_TIMER_OV
        } else {
            return false;
        };

        let cycles = if self.wai {
            self.wai = false;
            3
        } else {
            self.push_entire_state(mem);
            12
        };
        self.reg.cc.set_irq_inhibit(true);
        self.reg.pc = mem.read_word(vector);
        self.cycles += cycles;
        true
    }

    // ---- stack helpers (6800 convention) ----
    //
    // The 6800 SP points to the next free (empty) slot below the last pushed byte.
    //
    //   Push byte:  mem[SP] = val;  SP -= 1
    //   Pull byte:  SP += 1;  val = mem[SP]
    //   Push word:  push low byte, then high byte
    //   Pull word:  hi:lo = read_word(SP+1);  SP += 2

    /// Push a byte onto the hardware stack.
    pub(super) fn push_byte_s(&mut self, mem: &mut impl Memory, val: u8) {
        mem.write(self.reg.s, val);
        self.reg.s = self.reg.s.wrapping_sub(1);
    }

    /// Push a 16-bit word onto the hardware stack (big-endian: hi at lower address).
    pub(super) fn push_word_s(&mut self, mem: &mut impl Memory, val: u16) {
        let [hi, lo] = val.to_be_bytes();
        self.push_byte_s(mem, lo);
        self.push_byte_s(mem, hi);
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
