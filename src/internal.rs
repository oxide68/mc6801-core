// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The oxide68 Contributors

//! MC6801 on-chip peripheral — internal RAM and I/O register block.
//!
//! The 6801 integrates two address regions that the CPU sees as normal memory
//! but that are handled internally rather than going out on the external bus:
//!
//! +-----------------+---------+--------------------------------+
//! |  Address range  | Size    | Contents                       |
//! |-----------------+---------+--------------------------------|
//! | `0x0000–0x001F` |    32 B | I/O register file              |
//! |-----------------+---------+--------------------------------|
//! | `0x0020–0x007F` |    96 B |                                |
//! |-----------------+---------+--------------------------------|
//! | `0x0080–0x00FF` |   128 B | Internal RAM                   |
//! |-----------------+---------+--------------------------------|
//! | `0x0100–0xFFFF` | 65280 B |                                |
//! +-----------------+---------+--------------------------------+
//!
//! ## Usage
//!
//! Place an [`InternalPeripheral`] inside your `Memory` implementation and
//! route the two address windows to it.  The remaining 64 KB is yours:
//!
//! ```rust,ignore
//! struct MyBus {
//!     internal: InternalPeripheral,
//!     ext: Box<[u8; 65536]>,
//! }
//!
//! impl Memory for MyBus {
//!     fn read(&mut self, addr: u16) -> u8 {
//!         if InternalPeripheral::owns(addr) {
//!             self.internal.read(addr)
//!         } else {
//!             self.ext[addr as usize]
//!         }
//!     }
//!     fn peek(&self, addr: u16) -> u8 {
//!         if InternalPeripheral::owns(addr) {
//!             self.internal.peek(addr)
//!         } else {
//!             self.ext[addr as usize]
//!         }
//!     }
//!     fn write(&mut self, addr: u16, val: u8) {
//!         if InternalPeripheral::owns(addr) {
//!             self.internal.write(addr, val)
//!         } else {
//!             self.ext[addr as usize] = val;
//!         }
//!     }
//! }
//! ```
//!
//! Call [`Clocked::tick`] after every CPU step and fold the returned
//! [`BusSignals`] into the overall bus signals passed to
//! [`Cpu::apply_signals`](crate::Cpu::apply_signals):
//!
//! ```rust,ignore
//! let cpu_signals = other_peripheral.tick(cycles);
//! let int_signals = bus.internal.tick(cycles);
//! cpu.apply_signals(cpu_signals | int_signals);
//! ```
//!
//! For a board-wide reset, call [`InternalPeripheral::reset`] before the
//! CPU fetches its reset vector.
//!
//! ## Implemented registers
//!
//! +-------------+--------+-----------------------------------------------+
//! |   Address   | Name   | Description                                   |
//! +-------------+--------+-----------------------------------------------+
//! | `0x00`      | P1DDR  | Port 1 Data Direction Register (stub)         |
//! | `0x01`      | P2DDR  | Port 2 Data Direction Register (stub)         |
//! | `0x02`      | P1DR   | Port 1 Data Register (stub)                   |
//! | `0x03`      | P2DR   | Port 2 Data Register (stub)                   |
//! | `0x04`      | P3DR   | Port 3 Data Register (stub)                   |
//! | `0x05`      | P4DR   | Port 4 Data Register (stub)                   |
//! | `0x08`      | TCSR   | Timer Control/Status Register                 |
//! | `0x09`      | FRCH   | Free-Running Counter (high byte, R/O)         |
//! | `0x0A`      | FRCL   | Free-Running Counter (low byte, R/O)          |
//! | `0x0B`      | OCRH   | Output Compare Register (high byte)           |
//! | `0x0C`      | OCRL   | Output Compare Register (low byte)            |
//! | `0x0D`      | ICRH   | Input Capture Register (high byte, R/O, stub) |
//! | `0x0E`      | ICRL   | Input Capture Register (low byte, R/O, stub)  |
//! | `0x0F–0x14` |        | P3CSR, RMCR, TRCSR, RDR, TDR, RCR (stubs)     |
//! +-------------+--------+-----------------------------------------------+
//!
//! Addresses `0x06–0x07` and `0x15–0x1F` are reserved; reads return `0xFF`,
//! writes are ignored.
//!
//! ## Timer behaviour
//!
//! The Free-Running Counter (`FRC`) increments by one for every E-clock cycle.
//! [`tick`](Clocked::tick) advances `FRC` by the number of cycles passed.
//!
//! **Output Compare (`OCF`):** set when `FRC == OCR` (after increment).
//! Cleared by the two-step sequence: (1) read `TCSR` while `OCF=1`;
//! (2) write to either `OCRH` (`0x0B`) or `OCRL` (`0x0C`). Writing `OCRH`
//! inhibits output compare for one E-clock cycle (cleared early by a write
//! to `OCRL`) so 16-bit updates do not trigger spurious matches mid-write.
//!
//! **Timer Overflow (`TOF`):** set when `FRC` wraps from `0xFFFF` to `0x0000`.
//! Cleared by: (1) read `TCSR` while `TOF=1`; (2) read `FRCH` (`0x09`).
//!
//! If the corresponding enable bit (`EOCI`/`ETOI`) is set in `TCSR`, the
//! peripheral asserts [`BusSignals::TIMER_OC`] or [`BusSignals::TIMER_OV`]
//! via [`Clocked::tick`] until the flag is cleared by software.

use crate::peripheral::{BusSignals, Clocked};

// ---------------------------------------------------------------------------
// TCSR bit positions
// ---------------------------------------------------------------------------

/// Input Capture Flag (read-only hardware flag, set on pin edge — stubbed).
#[allow(dead_code)]
const TCSR_ICF: u8 = 0x80;
/// Output Compare Flag.
const TCSR_OCF: u8 = 0x40;
/// Timer Overflow Flag.
const TCSR_TOF: u8 = 0x20;
/// Enable Timer Overflow Interrupt.
const TCSR_ETOI: u8 = 0x10;
/// Enable Output Compare Interrupt.
const TCSR_EOCI: u8 = 0x08;
/// Input Capture Interrupt Enable.
const TCSR_ICIE: u8 = 0x04;
/// Input Edge select (0=falling, 1=rising) — stubbed.
const TCSR_IEDG: u8 = 0x02;
/// Output Level — stubbed.
const TCSR_OLVL: u8 = 0x01;

/// Mask of writable control bits in TCSR (bits 4–0).
const TCSR_WRITABLE: u8 = TCSR_ETOI | TCSR_EOCI | TCSR_ICIE | TCSR_IEDG | TCSR_OLVL;

// ---------------------------------------------------------------------------
// InternalPeripheral
// ---------------------------------------------------------------------------

/// MC6801 on-chip RAM and I/O registers.
///
/// Handles addresses `0x0000–0x001F` (I/O register file) and
/// `0x0080–0x00FF` (128 bytes of internal RAM).
///
/// See the [module documentation](self) for integration details.
pub struct InternalPeripheral {
    /// Internal RAM: addresses `0x0080–0x00FF`.
    ram: [u8; 128],
    /// Stubbed I/O registers (ports, SCI) — 32 raw bytes indexed by address.
    regs: [u8; 32],
    /// Free-Running Counter — increments every E-clock.
    frc: u16,
    /// Output Compare Register.
    ocr: u16,
    /// Input Capture Register (read-only, stub — no actual pin capture).
    icr: u16,
    /// Timer Control/Status Register.
    tcsr: u8,
    /// First half of the OCF clear sequence: TCSR was read while OCF=1.
    ocf_read: bool,
    /// First half of the TOF clear sequence: TCSR was read while TOF=1.
    tof_read: bool,
    /// One-cycle output compare inhibit armed by writing OCRH (`0x0B`).
    ocr_inhibit: bool,
}

impl InternalPeripheral {
    /// Create a new peripheral in the power-on reset state.
    ///
    /// `FRC` starts at `0`, `OCR` at `0xFFFF` (so no spurious early compare
    /// match), and `TCSR` at `0` (all interrupts disabled).
    pub fn new() -> Self {
        let mut peripheral = Self {
            ram: [0; 128],
            regs: [0; 32],
            frc: 0,
            ocr: 0,
            icr: 0,
            tcsr: 0,
            ocf_read: false,
            tof_read: false,
            ocr_inhibit: false,
        };
        peripheral.reset();
        peripheral
    }

    /// Reset the timer and modeled I/O control state while preserving internal RAM.
    /// Call this before releasing a board-wide RESET.
    pub fn reset(&mut self) {
        self.frc = 0;
        self.ocr = 0xFFFF;
        self.tcsr = 0;
        self.ocf_read = false;
        self.tof_read = false;
        self.ocr_inhibit = false;

        self.regs[0x00..=0x01].fill(0); // Port data direction registers.
        self.regs[0x0F..=0x12].copy_from_slice(&[0, 0, 0x20, 0]); // P3CSR, RMCR, TRCSR, RDR.
    }

    /// Returns `true` if this peripheral owns `addr`.
    ///
    /// The two owned windows are `0x0000–0x001F` and `0x0080–0x00FF`.
    #[inline]
    pub fn owns(addr: u16) -> bool {
        addr <= 0x001F || matches!(addr, 0x0080..=0x00FF)
    }

    /// Read a byte.  Only call for addresses where [`owns`](Self::owns) is `true`.
    pub fn read(&mut self, addr: u16) -> u8 {
        match addr {
            // TCSR arms the two-step flag clear sequences.
            0x0008 => {
                self.ocf_read |= self.tcsr & TCSR_OCF != 0;
                self.tof_read |= self.tcsr & TCSR_TOF != 0;
            }
            // Reading FRCH completes the TOF clear sequence.
            0x0009 if self.tof_read => {
                self.tcsr &= !TCSR_TOF;
                self.tof_read = false;
            }
            _ => {}
        }
        self.peek(addr)
    }

    /// Inspect RAM or an I/O register without triggering read side effects.
    /// Reserved and unmapped addresses return `0xFF`.
    pub fn peek(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x001F => self.peek_io(addr as u8),
            0x0080..=0x00FF => self.ram[(addr - 0x0080) as usize],
            _ => 0xFF,
        }
    }

    /// Write a byte.  Only call for addresses where [`owns`](Self::owns) is `true`.
    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x001F => self.write_io(addr as u8, val),
            0x0080..=0x00FF => self.ram[(addr - 0x0080) as usize] = val,
            _ => {}
        }
    }

    // ---- I/O register access -----------------------------------------------

    fn peek_io(&self, reg: u8) -> u8 {
        match reg {
            // Port DDR / data registers (stubbed pass-through)
            0x00..=0x05 => self.regs[reg as usize],
            // Reserved
            0x06..=0x07 => 0xFF,
            0x08 => self.tcsr,
            0x09 => (self.frc >> 8) as u8,
            // FRC low byte (read-only)
            0x0A => (self.frc & 0xFF) as u8,
            // OCR (readable)
            0x0B => (self.ocr >> 8) as u8,
            0x0C => (self.ocr & 0xFF) as u8,
            // ICR (read-only, stub)
            0x0D => (self.icr >> 8) as u8,
            0x0E => (self.icr & 0xFF) as u8,
            // P3CSR, RMCR, TRCSR, RDR, TDR, RCR (stubbed pass-through)
            0x0F..=0x14 => self.regs[reg as usize],
            // Reserved
            _ => 0xFF,
        }
    }

    fn write_io(&mut self, reg: u8, val: u8) {
        match reg {
            // Port DDR / data registers (stubbed)
            0x00..=0x05 => self.regs[reg as usize] = val,
            // Reserved — ignore
            0x06..=0x07 => {}
            // TCSR: flags (bits 7–5) are hardware-set, only bits 4–0 are writable.
            0x08 => {
                self.tcsr = (self.tcsr & !TCSR_WRITABLE) | (val & TCSR_WRITABLE);
            }
            // FRC (read-only) — ignore writes
            0x09 | 0x0A => {}
            // OCR high byte: inhibits compare for one cycle and completes OCF clear if armed.
            0x0B => {
                self.ocr = (self.ocr & 0x00FF) | ((val as u16) << 8);
                self.ocr_inhibit = true;
                if self.ocf_read {
                    self.tcsr &= !TCSR_OCF;
                    self.ocf_read = false;
                }
            }
            // OCR low byte: lifts compare inhibit and completes OCF clear if armed.
            0x0C => {
                self.ocr = (self.ocr & 0xFF00) | val as u16;
                self.ocr_inhibit = false;
                if self.ocf_read {
                    self.tcsr &= !TCSR_OCF;
                    self.ocf_read = false;
                }
            }
            // ICR and RDR (read-only) — ignore writes
            0x0D | 0x0E | 0x12 => {}
            // P3CSR, RMCR, TRCSR, TDR, RCR (stubbed)
            0x0F..=0x11 | 0x13..=0x14 => self.regs[reg as usize] = val,
            // Reserved — ignore
            _ => {}
        }
    }

    // ---- direct register accessors (for testing) ---------------------------

    /// Current value of the Free-Running Counter.
    #[inline]
    pub fn frc(&self) -> u16 {
        self.frc
    }

    /// Current value of the Output Compare Register.
    #[inline]
    pub fn ocr(&self) -> u16 {
        self.ocr
    }

    /// Current value of the Timer Control/Status Register.
    #[inline]
    pub fn tcsr(&self) -> u8 {
        self.tcsr
    }
}

impl Default for InternalPeripheral {
    fn default() -> Self {
        Self::new()
    }
}

impl Clocked for InternalPeripheral {
    /// Advance the Free-Running Counter by `cycles` ticks and return any
    /// pending timer interrupt signals. Passing zero only samples the signals.
    ///
    /// Sets `OCF` when `FRC` reaches `OCR`, and `TOF` when `FRC` wraps from
    /// `0xFFFF` to `0x0000`.  Asserts [`BusSignals::TIMER_OC`] if `OCF` and
    /// `EOCI` are both set, and [`BusSignals::TIMER_OV`] if `TOF` and `ETOI`
    /// are both set.
    fn tick(&mut self, cycles: u64) -> BusSignals {
        for _ in 0..cycles {
            if self.frc == 0xFFFF {
                self.tcsr |= TCSR_TOF;
            }
            self.frc = self.frc.wrapping_add(1);
            if self.ocr_inhibit {
                self.ocr_inhibit = false;
            } else if self.frc == self.ocr {
                self.tcsr |= TCSR_OCF;
            }
        }

        let mut signals = BusSignals::EMPTY;
        if self.tcsr & TCSR_OCF != 0 && self.tcsr & TCSR_EOCI != 0 {
            signals |= BusSignals::TIMER_OC;
        }
        if self.tcsr & TCSR_TOF != 0 && self.tcsr & TCSR_ETOI != 0 {
            signals |= BusSignals::TIMER_OV;
        }
        signals
    }
}
