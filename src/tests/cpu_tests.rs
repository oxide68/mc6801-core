// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The oxide68 Contributors

//! Integration tests for the CPU — load short programs and verify behavior.

extern crate std;

use self::std::vec::Vec;
use crate::{
    BusSignals, Cpu, CpuVariant, Memory, VEC_IRQ, VEC_NMI, VEC_RESET, VEC_TIMER_OC, VEC_TIMER_OV,
};

/// Simple 64KB flat RAM mem for testing.
struct TestMem {
    mem: [u8; 65536],
    reads: Vec<u16>,
    writes: Vec<(u16, u8)>,
}

impl TestMem {
    fn new() -> Self {
        Self {
            mem: [0; 65536],
            reads: Vec::new(),
            writes: Vec::new(),
        }
    }

    fn set_reset_vector(&mut self, addr: u16) {
        self.mem[0xFFFE] = (addr >> 8) as u8;
        self.mem[0xFFFF] = addr as u8;
    }

    fn write_bytes(&mut self, addr: u16, bytes: &[u8]) {
        let start = addr as usize;
        self.mem[start..start + bytes.len()].copy_from_slice(bytes);
    }
}

impl Memory for TestMem {
    fn read(&mut self, addr: u16) -> u8 {
        self.reads.push(addr);
        self.peek(addr)
    }
    fn peek(&self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }

    fn write(&mut self, addr: u16, val: u8) {
        self.writes.push((addr, val));
        self.mem[addr as usize] = val;
    }
}

fn setup(program: &[u8], start: u16) -> (Cpu, TestMem) {
    let mut mem = TestMem::new();
    mem.set_reset_vector(start);
    mem.write_bytes(start, program);
    let mut cpu = Cpu::new();
    cpu.reset(&mut mem);
    (cpu, mem)
}

// ===========================================================================
// Basic instructions
// ===========================================================================

#[test]
fn nop_advances_pc() {
    let (mut cpu, mut mem) = setup(&[0x01], 0x0400); // NOP (6801)
    let cyc = cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x0401);
    assert_eq!(cyc, 2);
}

#[test]
fn lda_immediate() {
    let (mut cpu, mut mem) = setup(&[0x86, 0x42], 0x0400); // LDAA #$42
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x42);
    assert!(!cpu.registers().cc.zero());
    assert!(!cpu.registers().cc.negative());
}

#[test]
fn ldb_immediate() {
    let (mut cpu, mut mem) = setup(&[0xC6, 0xFF], 0x0400); // LDAB #$FF
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().b, 0xFF);
    assert!(cpu.registers().cc.negative());
}

#[test]
fn ldd_immediate() {
    let (mut cpu, mut mem) = setup(&[0xCC, 0x12, 0x34], 0x0400); // LDD #$1234
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().d(), 0x1234);
    assert_eq!(cpu.registers().a, 0x12);
    assert_eq!(cpu.registers().b, 0x34);
}

#[test]
fn ldx_immediate() {
    let (mut cpu, mut mem) = setup(&[0xCE, 0xAB, 0xCD], 0x0400); // LDX #$ABCD
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().x, 0xABCD);
}

#[test]
fn sta_direct() {
    // LDAA #$42, STAA <$10
    let (mut cpu, mut mem) = setup(&[0x86, 0x42, 0x97, 0x10], 0x0400);
    cpu.step(&mut mem); // LDAA
    cpu.step(&mut mem); // STAA
    assert_eq!(mem.mem[0x0010], 0x42);
}

#[test]
fn adda_immediate() {
    // LDAA #$10, ADDA #$20
    let (mut cpu, mut mem) = setup(&[0x86, 0x10, 0x8B, 0x20], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x30);
}

#[test]
fn suba_immediate() {
    // LDAA #$30, SUBA #$10
    let (mut cpu, mut mem) = setup(&[0x86, 0x30, 0x80, 0x10], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x20);
}

#[test]
fn cmpa_immediate_flags() {
    // LDAA #$42, CMPA #$42 → Z set
    let (mut cpu, mut mem) = setup(&[0x86, 0x42, 0x81, 0x42], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert!(cpu.registers().cc.zero());
    assert_eq!(cpu.registers().a, 0x42); // CMP doesn't change A
}

#[test]
fn anda_immediate() {
    // LDAA #$FF, ANDA #$0F
    let (mut cpu, mut mem) = setup(&[0x86, 0xFF, 0x84, 0x0F], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x0F);
    assert!(!cpu.registers().cc.overflow());
}

#[test]
fn ora_immediate() {
    // LDAA #$F0, ORAA #$0F
    let (mut cpu, mut mem) = setup(&[0x86, 0xF0, 0x8A, 0x0F], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0xFF);
}

#[test]
fn eora_immediate() {
    // LDAA #$FF, EORA #$0F
    let (mut cpu, mut mem) = setup(&[0x86, 0xFF, 0x88, 0x0F], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0xF0);
}

#[test]
fn nega() {
    // LDAA #$01, NEGA
    let (mut cpu, mut mem) = setup(&[0x86, 0x01, 0x40], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0xFF);
}

#[test]
fn coma() {
    // LDAA #$55, COMA
    let (mut cpu, mut mem) = setup(&[0x86, 0x55, 0x43], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0xAA);
}

#[test]
fn inca_deca() {
    // LDAA #$7F, INCA (overflow), DECA (back to 7F)
    let (mut cpu, mut mem) = setup(&[0x86, 0x7F, 0x4C, 0x4A], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem); // INCA
    assert_eq!(cpu.registers().a, 0x80);
    assert!(cpu.registers().cc.overflow());
    cpu.step(&mut mem); // DECA
    assert_eq!(cpu.registers().a, 0x7F);
}

#[test]
fn clra() {
    let (mut cpu, mut mem) = setup(&[0x86, 0x42, 0x4F], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x00);
    assert!(cpu.registers().cc.zero());
    assert!(!cpu.registers().cc.carry());
}

#[test]
fn lsla() {
    // LDAA #$81, LSLA → $02, C=1
    let (mut cpu, mut mem) = setup(&[0x86, 0x81, 0x48], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x02);
    assert!(cpu.registers().cc.carry());
}

#[test]
fn lsra() {
    // LDAA #$03, LSRA → $01, C=1
    let (mut cpu, mut mem) = setup(&[0x86, 0x03, 0x44], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x01);
    assert!(cpu.registers().cc.carry());
}

// ===========================================================================
// Jump instructions
// ===========================================================================

#[test]
fn jmp_extended() {
    // JMP $1234 (extended)
    let (mut cpu, mut mem) = setup(&[0x7E, 0x12, 0x34], 0x0400);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x1234);
}

#[test]
fn jmp_indexed_zero_offset() {
    // LDX #$1234, JMP 0,X → PC = $1234
    let (mut cpu, mut mem) = setup(
        &[
            0xCE, 0x12, 0x34, // LDX #$1234
            0x6E, 0x00, // JMP 0,X
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x1234);
}

// ===========================================================================
// Branch instructions
// ===========================================================================

#[test]
fn bra_always() {
    // BRA +2 (skip 2 bytes)
    let (mut cpu, mut mem) = setup(&[0x20, 0x02, 0xFF, 0xFF, 0x01], 0x0400);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x0404);
}

#[test]
fn beq_taken() {
    // LDAA #$00, BEQ +2
    let (mut cpu, mut mem) = setup(&[0x86, 0x00, 0x27, 0x02, 0xFF, 0xFF, 0x01], 0x0400);
    cpu.step(&mut mem); // LDAA #0 → Z set
    cpu.step(&mut mem); // BEQ +2
    assert_eq!(cpu.registers().pc, 0x0406);
}

#[test]
fn beq_not_taken() {
    let (mut cpu, mut mem) = setup(&[0x86, 0x01, 0x27, 0x02, 0x01], 0x0400);
    cpu.step(&mut mem); // LDAA #1 → Z clear
    cpu.step(&mut mem); // BEQ +2 (not taken)
    assert_eq!(cpu.registers().pc, 0x0404);
}

#[test]
fn bne_taken() {
    let (mut cpu, mut mem) = setup(&[0x86, 0x01, 0x26, 0x02, 0xFF, 0xFF, 0x01], 0x0400);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x0406);
}

#[test]
fn bra_backward() {
    // Two NOPs, then BRA -2 (loop back to BRA)
    let (mut cpu, mut mem) = setup(&[0x01, 0x01, 0x20, 0xFE], 0x0400);
    cpu.step(&mut mem); // NOP → PC=0x0401
    cpu.step(&mut mem); // NOP → PC=0x0402
    cpu.step(&mut mem); // BRA -2 → PC=0x0402
    assert_eq!(cpu.registers().pc, 0x0402);
}

// ===========================================================================
// Subroutine instructions
// ===========================================================================

#[test]
fn bsr_rts() {
    // BSR +2 → call subroutine at 0x0404, which has RTS
    let (mut cpu, mut mem) = setup(
        &[
            0x8D, 0x02, // BSR +2 → subroutine at 0x0404
            0x01, // NOP (return point 0x0402)
            0x01, // NOP (0x0403)
            0x39, // RTS (0x0404)
        ],
        0x0400,
    );
    cpu.registers_mut().s = 0x8000;
    cpu.step(&mut mem); // BSR
    assert_eq!(cpu.registers().pc, 0x0404);
    cpu.step(&mut mem); // RTS
    assert_eq!(cpu.registers().pc, 0x0402);
}

#[test]
fn jsr_extended_rts() {
    let (mut cpu, mut mem) = setup(
        &[
            0xBD, 0x04, 0x10, // JSR $0410
        ],
        0x0400,
    );
    mem.mem[0x0410] = 0x39; // RTS
    cpu.registers_mut().s = 0x8000;
    cpu.step(&mut mem); // JSR
    assert_eq!(cpu.registers().pc, 0x0410);
    cpu.step(&mut mem); // RTS
    assert_eq!(cpu.registers().pc, 0x0403);
}

// ===========================================================================
// Stack instructions (6800/6801 style: PSHA, PULA, PSHB, PULB, PSHX, PULX)
// ===========================================================================

#[test]
fn psha_pula() {
    // LDAA #$42, PSHA, LDAA #$00, PULA
    let (mut cpu, mut mem) = setup(
        &[
            0x86, 0x42, // LDAA #$42
            0x36, // PSHA
            0x86, 0x00, // LDAA #$00
            0x32, // PULA
        ],
        0x0400,
    );
    cpu.registers_mut().s = 0x8000;
    cpu.step(&mut mem); // LDAA #$42
    cpu.step(&mut mem); // PSHA
    assert_eq!(cpu.registers().s, 0x7FFF); // S decremented by 1
    cpu.step(&mut mem); // LDAA #$00
    assert_eq!(cpu.registers().a, 0x00);
    cpu.step(&mut mem); // PULA
    assert_eq!(cpu.registers().a, 0x42);
    assert_eq!(cpu.registers().s, 0x8000);
}

#[test]
fn pshb_pulb() {
    let (mut cpu, mut mem) = setup(
        &[
            0xC6, 0x77, // LDAB #$77
            0x37, // PSHB
            0xC6, 0x00, // LDAB #$00
            0x33, // PULB
        ],
        0x0400,
    );
    cpu.registers_mut().s = 0x8000;
    cpu.step(&mut mem);
    cpu.step(&mut mem); // PSHB
    assert_eq!(cpu.registers().s, 0x7FFF);
    cpu.step(&mut mem);
    cpu.step(&mut mem); // PULB
    assert_eq!(cpu.registers().b, 0x77);
    assert_eq!(cpu.registers().s, 0x8000);
}

#[test]
fn pshx_pulx() {
    // PSHX pushes X (2 bytes), PULX recovers it
    let (mut cpu, mut mem) = setup(
        &[
            0x3C, // PSHX (0x3C = PSHX in 6801)
            0x38, // PULX (0x38 = PULX in 6801)
        ],
        0x0400,
    );
    cpu.registers_mut().s = 0x8000;
    cpu.registers_mut().x = 0xABCD;
    cpu.step(&mut mem); // PSHX
    assert_eq!(cpu.registers().s, 0x7FFE); // S decremented by 2
    cpu.registers_mut().x = 0x0000; // clobber X
    cpu.step(&mut mem); // PULX
    assert_eq!(cpu.registers().x, 0xABCD);
    assert_eq!(cpu.registers().s, 0x8000);
}

// ===========================================================================
// Register transfer instructions (6801)
// ===========================================================================

#[test]
fn tab_transfer_a_to_b() {
    // LDAA #$42, TAB → B = $42
    let (mut cpu, mut mem) = setup(
        &[
            0x86, 0x42, // LDAA #$42
            0x16, // TAB
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().b, 0x42);
    assert_eq!(cpu.registers().a, 0x42); // A unchanged
}

#[test]
fn tba_transfer_b_to_a() {
    let (mut cpu, mut mem) = setup(
        &[
            0xC6, 0x55, // LDAB #$55
            0x17, // TBA
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x55);
    assert_eq!(cpu.registers().b, 0x55); // B unchanged
}

#[test]
fn hd6301_opcodes_are_illegal_on_mc6801() {
    for opcode in [0x18u8, 0x1A] {
        let (mut cpu, mut mem) = setup(&[opcode, 0x01], 0x0400);
        assert_eq!(cpu.step(&mut mem), 1);
        assert!(
            cpu.illegal(),
            "opcode {opcode:#04X} must be illegal on MC6801"
        );
        assert_eq!(cpu.registers().pc, 0x0401);
    }
}

#[test]
fn tsx_txs() {
    // TXS: S = X - 1. TSX: X = S + 1.
    let (mut cpu, mut mem) = setup(
        &[
            0xCE, 0x10, 0x00, // LDX #$1000
            0x35, // TXS  → S = $0FFF
            0x30, // TSX  → X = S+1 = $1000
        ],
        0x0400,
    );
    cpu.step(&mut mem); // LDX
    cpu.step(&mut mem); // TXS
    assert_eq!(cpu.registers().s, 0x0FFF);
    cpu.step(&mut mem); // TSX
    assert_eq!(cpu.registers().x, 0x1000);
}

#[test]
fn tap_tpa() {
    // TPA exposes the interrupt mask and fixed bits. TAP updates writable flags immediately,
    // while deferring maskable IRQ recognition by one instruction when clearing I.
    let (mut cpu, mut mem) = setup(
        &[
            0x0F, // SEI → I=1
            0x07, // TPA → A = CC
            0x16, // TAB (save CC in B)
            0x86, 0x00, // LDAA #$00
            0x06, // TAP clears writable flags including I
            0x07, // TPA reads updated CCR
        ],
        0x0400,
    );
    cpu.step(&mut mem); // SEI
    assert!(cpu.registers().cc.irq_inhibit());
    cpu.step(&mut mem); // TPA → A = CC (with I=1 → bit 4 set)
    assert_eq!(cpu.registers().a, 0xD0);
    cpu.step(&mut mem); // TAB (save CC in B)
    cpu.step(&mut mem); // LDAA #$00
    cpu.step(&mut mem); // TAP
    assert!(!cpu.registers().cc.irq_inhibit());
    cpu.step(&mut mem); // TPA
    assert_eq!(cpu.registers().a, 0xC0);
    assert!(!cpu.registers().cc.irq_inhibit());
}

#[test]
fn cli_and_tap_defer_maskable_irq_by_one_instruction() {
    // CLI; NOP; NOP with IRQ already asserted: first NOP runs before IRQ is taken.
    let (mut cpu, mut mem) = setup(&[0x0E, 0x01, 0x01], 0x0400);
    cpu.registers_mut().s = 0x0C00;
    mem.write_bytes(VEC_IRQ, &[0x05, 0x00]);
    cpu.set_irq(true);

    cpu.step(&mut mem); // CLI (I: 1 -> 0)
    assert!(!cpu.registers().cc.irq_inhibit());
    assert_eq!(cpu.registers().pc, 0x0401);

    cpu.step(&mut mem); // NOP executes before pending IRQ
    assert_eq!(cpu.registers().pc, 0x0402);

    cpu.step(&mut mem); // IRQ fires now
    assert_eq!(cpu.registers().pc, 0x0500);

    // Same for TAP clearing I: LDAA #$00; TAP; NOP; NOP
    let (mut cpu, mut mem) = setup(&[0x86, 0x00, 0x06, 0x01, 0x01], 0x0400);
    cpu.registers_mut().s = 0x0C00;
    mem.write_bytes(VEC_IRQ, &[0x05, 0x00]);
    cpu.set_irq(true);

    cpu.step(&mut mem); // LDAA #$00
    cpu.step(&mut mem); // TAP (I: 1 -> 0)
    assert!(!cpu.registers().cc.irq_inhibit());

    cpu.step(&mut mem); // NOP executes before pending IRQ
    assert_eq!(cpu.registers().pc, 0x0404);

    cpu.step(&mut mem); // IRQ fires now
    assert_eq!(cpu.registers().pc, 0x0500);

    // NMI is NOT delayed by CLI.
    let (mut cpu, mut mem) = setup(&[0x0E, 0x01], 0x0400);
    cpu.registers_mut().s = 0x0C00;
    mem.write_bytes(VEC_NMI, &[0x06, 0x00]);
    cpu.step(&mut mem); // CLI
    cpu.trigger_nmi();
    cpu.step(&mut mem); // NMI fires immediately
    assert_eq!(cpu.registers().pc, 0x0600);
}

#[test]
fn lsrd_sets_overflow_equal_to_carry() {
    let (mut cpu, mut mem) = setup(&[0xCC, 0x00, 0x01, 0x04], 0x0400); // LDD #$0001; LSRD
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().d(), 0x0000);
    assert!(cpu.registers().cc.zero());
    assert!(!cpu.registers().cc.negative());
    assert!(cpu.registers().cc.carry());
    assert!(cpu.registers().cc.overflow());
}

#[test]
fn mc6800_variant_cycles_cpx_opcodes_and_timers() {
    assert_eq!(CpuVariant::MC6802, CpuVariant::Mc6800);
    assert_eq!(CpuVariant::MC6808, CpuVariant::Mc6800);
    assert_eq!(CpuVariant::MC6803, CpuVariant::Mc6801);

    // MC6800 timings: BRA takes 4 cycles (vs 3 on MC6801), reset preserves variant.
    let mut mem = TestMem::new();
    mem.set_reset_vector(0x0400);
    mem.write_bytes(0x0400, &[0x20, 0x00]); // BRA +0
    let mut cpu = Cpu::with_variant(CpuVariant::MC6808);
    cpu.reset(&mut mem);
    assert_eq!(cpu.variant(), CpuVariant::Mc6800);
    assert_eq!(cpu.step(&mut mem), 4);

    // MC6800 CPX leaves C unchanged and computes N/V from the high byte only.
    mem.write_bytes(0x0400, &[0x0D, 0xCE, 0x01, 0x00, 0x8C, 0x01, 0x01]); // SEC; LDX #$0100; CPX #$0101
    cpu.reset(&mut mem);
    cpu.step(&mut mem); // SEC
    cpu.step(&mut mem); // LDX
    assert_eq!(cpu.step(&mut mem), 3); // CPX imm is 3 cycles on MC6800
    assert!(!cpu.registers().cc.zero());
    assert!(!cpu.registers().cc.negative());
    assert!(cpu.registers().cc.carry()); // C preserved on MC6800

    // Same sequence on MC6801: CPX imm is 4 cycles and sets full 16-bit N and C.
    let mut cpu6801 = Cpu::with_variant(CpuVariant::Mc6801);
    cpu6801.reset(&mut mem);
    cpu6801.step(&mut mem); // SEC
    cpu6801.step(&mut mem); // LDX
    assert_eq!(cpu6801.step(&mut mem), 4);
    assert!(!cpu6801.registers().cc.zero());
    assert!(cpu6801.registers().cc.negative());
    assert!(cpu6801.registers().cc.carry());

    // 6801-only opcodes are illegal on MC6800/6808.
    for opcode in [
        0x04u8, 0x05, 0x21, 0x38, 0x3A, 0x3C, 0x3D, 0x83, 0x93, 0x9D, 0xA3, 0xB3, 0xC3, 0xCC, 0xD3,
        0xDC, 0xDD, 0xE3, 0xEC, 0xED, 0xF3, 0xFC, 0xFD,
    ] {
        mem.write_bytes(0x0400, &[opcode]);
        cpu.reset(&mut mem);
        assert_eq!(cpu.step(&mut mem), 1);
        assert!(
            cpu.illegal(),
            "opcode {opcode:#04X} must be illegal on MC6800"
        );
    }

    // MC6800 ignores MC6801 internal timer interrupts.
    mem.write_bytes(0x0400, &[0x01]); // NOP
    mem.write_bytes(VEC_TIMER_OC, &[0x06, 0x00]);
    mem.write_bytes(VEC_TIMER_OV, &[0x07, 0x00]);
    cpu.reset(&mut mem);
    cpu.registers_mut().cc.set_irq_inhibit(false);
    cpu.apply_signals(BusSignals::TIMER_OC | BusSignals::TIMER_OV);
    assert_eq!(cpu.step(&mut mem), 2);
    assert_eq!(cpu.registers().pc, 0x0401);
}

// ===========================================================================
// 6801-specific instructions
// ===========================================================================

#[test]
fn mul_instruction() {
    // LDAA #10, LDAB #20, MUL → D = 200
    let (mut cpu, mut mem) = setup(
        &[
            0x86, 0x0A, // LDAA #10
            0xC6, 0x14, // LDAB #20
            0x3D, // MUL
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().d(), 200);
}

#[test]
fn abx_instruction() {
    // LDX #$1000, LDAB #$42, ABX → X = $1042
    let (mut cpu, mut mem) = setup(
        &[
            0xCE, 0x10, 0x00, // LDX #$1000
            0xC6, 0x42, // LDAB #$42
            0x3A, // ABX
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().x, 0x1042);
}

#[test]
fn subd_immediate() {
    // LDD #$1000, SUBD #$0001 → D = $0FFF
    let (mut cpu, mut mem) = setup(
        &[
            0xCC, 0x10, 0x00, // LDD #$1000
            0x83, 0x00, 0x01, // SUBD #$0001
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().d(), 0x0FFF);
}

#[test]
fn addd_immediate() {
    // LDD #$1000, ADDD #$0234 → D = $1234
    let (mut cpu, mut mem) = setup(
        &[
            0xCC, 0x10, 0x00, // LDD #$1000
            0xC3, 0x02, 0x34, // ADDD #$0234
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().d(), 0x1234);
}

#[test]
fn std_direct() {
    // LDD #$AABB, STD <$20
    let (mut cpu, mut mem) = setup(
        &[
            0xCC, 0xAA, 0xBB, // LDD #$AABB
            0xDD, 0x20, // STD <$20
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(mem.mem[0x0020], 0xAA);
    assert_eq!(mem.mem[0x0021], 0xBB);
}

// ===========================================================================
// Indexed addressing
// ===========================================================================

#[test]
fn lda_indexed_zero_offset() {
    // LDX #$0500, LDAA 0,X
    let (mut cpu, mut mem) = setup(
        &[
            0xCE, 0x05, 0x00, // LDX #$0500
            0xA6, 0x00, // LDAA 0,X
        ],
        0x0400,
    );
    mem.mem[0x0500] = 0x42;
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x42);
}

#[test]
fn lda_indexed_nonzero_offset() {
    // LDX #$0500, LDAA 3,X → reads from $0503
    let (mut cpu, mut mem) = setup(
        &[
            0xCE, 0x05, 0x00, // LDX #$0500
            0xA6, 0x03, // LDAA 3,X
        ],
        0x0400,
    );
    mem.mem[0x0503] = 0x99;
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0x99);
}

#[test]
fn sta_indexed() {
    // LDX #$0500, LDAA #$77, STAA 5,X → writes $77 to $0505
    let (mut cpu, mut mem) = setup(
        &[
            0xCE, 0x05, 0x00, // LDX #$0500
            0x86, 0x77, // LDAA #$77
            0xA7, 0x05, // STAA 5,X
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert_eq!(mem.mem[0x0505], 0x77);
}

// ===========================================================================
// Extended addressing
// ===========================================================================

#[test]
fn lda_extended() {
    let (mut cpu, mut mem) = setup(&[0xB6, 0x12, 0x34], 0x0400); // LDAA $1234
    mem.mem[0x1234] = 0xEE;
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().a, 0xEE);
}

#[test]
fn cmpa_extended() {
    let (mut cpu, mut mem) = setup(
        &[
            0x86, 0x42, // LDAA #$42
            0xB1, 0x04, 0x10, // CMPA $0410
        ],
        0x0400,
    );
    mem.mem[0x0410] = 0x42;
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert!(cpu.registers().cc.zero());
}

// ===========================================================================
// Compare instructions
// ===========================================================================

#[test]
fn cmpa_immediate() {
    let (mut cpu, mut mem) = setup(
        &[
            0x86, 0x42, // LDAA #$42
            0x81, 0x42, // CMPA #$42
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert!(cpu.registers().cc.zero());
}

#[test]
fn cmpx_immediate() {
    let (mut cpu, mut mem) = setup(
        &[
            0xCE, 0x10, 0x00, // LDX #$1000
            0x8C, 0x10, 0x00, // CPX #$1000
        ],
        0x0400,
    );
    cpu.step(&mut mem);
    cpu.step(&mut mem);
    assert!(cpu.registers().cc.zero());
    assert_eq!(cpu.registers().x, 0x1000); // unchanged
}

// ===========================================================================
// Memory read-modify-write
// ===========================================================================

#[test]
fn inc_extended() {
    // INC $0050 — opcode 0x7C, address high=$00, low=$50
    let (mut cpu, mut mem) = setup(&[0x7C, 0x00, 0x50], 0x0400);
    mem.mem[0x0050] = 0x41;
    cpu.step(&mut mem);
    assert_eq!(mem.mem[0x0050], 0x42);
}

// ===========================================================================
// SWI
// ===========================================================================

#[test]
fn swi_instruction() {
    let (mut cpu, mut mem) = setup(&[0x3F], 0x0400); // SWI
    cpu.registers_mut().s = 0x8000;
    // 6801 SWI vector at $FFFA/$FFFB
    mem.mem[0xFFFA] = 0x10;
    mem.mem[0xFFFB] = 0x00;

    cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x1000);
    assert!(cpu.registers().cc.irq_inhibit());
    // push_entire_state pushes 7 bytes (PC=2, X=2, A=1, B=1, CC=1)
    assert_eq!(cpu.registers().s, 0x8000u16.wrapping_sub(7));
    assert_eq!(mem.peek(0x7FFA), 0xD0); // Stacked CCR includes the fixed bits.
}

// ===========================================================================
// Illegal opcodes
// ===========================================================================

#[test]
fn illegal_opcode_sets_flag_but_execution_continues() {
    // 0x87 = STA A imm (invalid addressing mode) → undefined, 1 cycle
    // 0x01 = NOP, 2 cycles
    let (mut cpu, mut mem) = setup(&[0x87, 0x01], 0x0400);

    let first_cycles = cpu.step(&mut mem);
    assert_eq!(first_cycles, 1);
    assert!(cpu.illegal());
    assert!(!cpu.halted());
    assert_eq!(cpu.registers().pc, 0x0401);

    let second_cycles = cpu.step(&mut mem);
    assert_eq!(second_cycles, 2);
    assert_eq!(cpu.registers().pc, 0x0402);
    assert!(!cpu.halted());
}

// ===========================================================================
// Counting loop integration test
// ===========================================================================

#[test]
fn counting_loop() {
    // CLRB; loop: INCB; CMPB #10; BNE loop; SWI
    let program: &[u8] = &[
        0x5F, // CLRB
        0x5C, // INCB
        0xC1, 0x0A, // CMPB #10
        0x26, 0xFB, // BNE -5 (back to INCB)
        0x3F, // SWI (halt-like)
    ];
    let (mut cpu, mut mem) = setup(program, 0x0400);
    cpu.registers_mut().s = 0x8000;
    mem.mem[0xFFFA] = 0xFF;
    mem.mem[0xFFFB] = 0x00;

    for _ in 0..200 {
        cpu.step(&mut mem);
        if cpu.registers().pc == 0xFF00 {
            break;
        }
    }
    assert_eq!(cpu.registers().b, 10);
    assert_eq!(cpu.registers().pc, 0xFF00);
}

// ===========================================================================
// Interrupt line handling
// ===========================================================================

fn setup_irq_test() -> (Cpu, TestMem) {
    let (mut cpu, mut mem) = setup(&[0x01], 0x0400); // NOP at program entry
    cpu.registers_mut().s = 0x0C00;
    cpu.registers_mut().cc.set_irq_inhibit(false);
    // 6801 IRQ vector at $FFF8/$FFF9
    mem.mem[0xFFF8] = 0x05;
    mem.mem[0xFFF9] = 0x00;
    // RTI at the IRQ handler address
    mem.mem[0x0500] = 0x3B; // RTI
    (cpu, mem)
}

#[test]
fn irq_line_stays_asserted_after_handler_entry() {
    let (mut cpu, mut mem) = setup_irq_test();
    cpu.set_irq(true);

    // Step 1: takes IRQ, jumps to handler
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x0500, "should be in IRQ handler");
    assert!(
        cpu.registers().cc.irq_inhibit(),
        "I bit set by handler entry"
    );

    // Step 2: RTI — restores saved CC (I=0), returns to 0x0400
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x0400);
    assert!(!cpu.registers().cc.irq_inhibit(), "I bit restored by RTI");

    // Step 3: IRQ still asserted → fires again immediately
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().pc, 0x0500, "IRQ should re-fire after RTI");
}

#[test]
fn irq_masked_while_handler_runs() {
    let (mut cpu, mut mem) = setup_irq_test();
    // Two-NOP handler before RTI
    mem.mem[0x0500] = 0x01; // NOP
    mem.mem[0x0501] = 0x01; // NOP
    mem.mem[0x0502] = 0x3B; // RTI

    cpu.set_irq(true);
    cpu.step(&mut mem); // takes IRQ → 0x0500
    assert_eq!(cpu.registers().pc, 0x0500);

    cpu.step(&mut mem); // NOP — I bit set, IRQ masked
    assert_eq!(cpu.registers().pc, 0x0501, "should advance through handler");

    cpu.step(&mut mem); // NOP
    assert_eq!(cpu.registers().pc, 0x0502);
}

#[test]
fn set_irq_false_de_asserts_line() {
    let (mut cpu, mut mem) = setup_irq_test();
    cpu.set_irq(true);
    cpu.step(&mut mem); // takes IRQ → 0x0500
    assert_eq!(cpu.registers().pc, 0x0500);

    cpu.set_irq(false); // peripheral de-asserts
    cpu.step(&mut mem); // RTI → back to 0x0400
    cpu.step(&mut mem); // NOP — IRQ de-asserted, should not re-fire
    assert_eq!(cpu.registers().pc, 0x0401, "IRQ de-asserted, run program");
}

#[test]
fn wai_wakes_in_three_cycles_without_stacking_again() {
    for (signal, vector) in [
        (BusSignals::NMI, VEC_NMI),
        (BusSignals::IRQ, VEC_IRQ),
        (BusSignals::TIMER_OC, VEC_TIMER_OC),
        (BusSignals::TIMER_OV, VEC_TIMER_OV),
    ] {
        let (mut cpu, mut mem) = setup(&[0x3E], 0x0400); // WAI
        let regs = cpu.registers_mut();
        regs.s = 0x0C00;
        regs.x = 0x1234;
        regs.a = 0x56;
        regs.b = 0x78;
        regs.cc.set_irq_inhibit(signal == BusSignals::NMI);
        let saved_cc = regs.cc;
        mem.write_bytes(vector, &[0x05, 0x00]);
        mem.mem[0x0500] = 0x3B; // RTI

        assert_eq!(cpu.step(&mut mem), 9);
        assert_eq!(cpu.registers().s, 0x0BF9);
        assert_eq!(mem.writes.len(), 7);

        if signal == BusSignals::NMI {
            cpu.apply_signals(BusSignals::MASKABLE); // I is set.
        }
        for _ in 0..3 {
            assert_eq!(cpu.step(&mut mem), 1);
            assert_eq!(cpu.registers().pc, 0x0401);
        }

        cpu.apply_signals(signal);
        assert_eq!(cpu.step(&mut mem), 3);
        assert_eq!(cpu.cycles(), 15);
        assert_eq!(cpu.registers().pc, 0x0500);
        assert_eq!(cpu.registers().s, 0x0BF9);
        assert_eq!(mem.writes.len(), 7);

        cpu.apply_signals(BusSignals::EMPTY);
        cpu.step(&mut mem); // RTI
        let regs = cpu.registers();
        assert_eq!(regs.pc, 0x0401);
        assert_eq!(regs.s, 0x0C00);
        assert_eq!(regs.x, 0x1234);
        assert_eq!(regs.a, 0x56);
        assert_eq!(regs.b, 0x78);
        assert_eq!(regs.cc, saved_cc);
    }
}

#[test]
fn push_word_writes_low_byte_first_across_stack_wrap() {
    let (mut cpu, mut mem) = setup(&[0x3C, 0x38], 0x0400); // PSHX, PULX
    cpu.registers_mut().s = 0;
    cpu.registers_mut().x = 0x1234;

    cpu.step(&mut mem);
    assert_eq!(mem.writes, [(0, 0x34), (0xFFFF, 0x12)]);
    assert_eq!(cpu.registers().s, 0xFFFE);

    cpu.registers_mut().x = 0;
    cpu.step(&mut mem);
    assert_eq!(cpu.registers().x, 0x1234);
    assert_eq!(cpu.registers().s, 0);
}

#[test]
fn apply_signals_nmi_edge_detection() {
    // NMI must only trigger on the rising edge, not while held.
    let (mut cpu, mut mem) = setup(&[0x01], 0x0400); // NOP at entry
    cpu.registers_mut().s = 0x0C00;
    // NMI vector at $FFFC/$FFFD
    mem.mem[0xFFFC] = 0x05;
    mem.mem[0xFFFD] = 0x00;
    mem.mem[0x0500] = 0x3B; // RTI

    cpu.apply_signals(BusSignals::NMI);
    cpu.step(&mut mem); // takes NMI
    assert_eq!(cpu.registers().pc, 0x0500);

    cpu.step(&mut mem); // RTI
    assert_eq!(cpu.registers().pc, 0x0400);

    cpu.apply_signals(BusSignals::NMI);
    cpu.step(&mut mem); // must NOT re-trigger NMI
    assert_eq!(cpu.registers().pc, 0x0401, "held NMI must not re-trigger");

    cpu.apply_signals(BusSignals::EMPTY);
    cpu.apply_signals(BusSignals::NMI);
    assert_eq!(cpu.step(&mut mem), 12);
    assert_eq!(cpu.registers().pc, 0x0500);
}

#[test]
fn held_reset_idles_and_run_counts_cycles_across_release() {
    let (mut cpu, mut mem) = setup(&[0x3E], 0x0400); // WAI
    cpu.step(&mut mem);
    cpu.set_halted(true);
    mem.reads.clear();
    mem.writes.clear();

    assert_eq!(cpu.step(&mut mem), 0);
    assert_eq!(cpu.run(&mut mem, 3), 0);
    assert_eq!(cpu.cycles(), 9);

    let signals = BusSignals::NMI | BusSignals::TIMER_OC;
    cpu.apply_signals(signals | BusSignals::RESET);
    assert_eq!(cpu.run(&mut mem, 3), 3);
    assert_eq!(cpu.cycles(), 12);
    assert_eq!(cpu.registers().pc, 0x0401);
    assert!(mem.reads.is_empty());
    assert!(mem.writes.is_empty());

    mem.set_reset_vector(0x0500);
    mem.write_bytes(0x0500, &[0x01, 0x01]); // NOP, NOP
    mem.write_bytes(VEC_TIMER_OC, &[0x06, 0x00]);
    cpu.apply_signals(signals);
    assert_eq!(cpu.run(&mut mem, 4), 4); // Reset vector and first NOP
    assert_eq!(cpu.cycles(), 4);
    assert_eq!(mem.reads, [VEC_RESET, VEC_RESET + 1, 0x0500]);
    assert!(mem.writes.is_empty());
    assert_eq!(cpu.registers().pc, 0x0501);
    assert!(!cpu.halted());
    assert!(cpu.registers().cc.irq_inhibit());

    cpu.registers_mut().cc.set_irq_inhibit(false);
    assert_eq!(cpu.step(&mut mem), 12);
    assert_eq!(cpu.registers().pc, 0x0600); // Held timer interrupt survives reset.
}

#[test]
fn reset_pulse_between_steps_is_latched() {
    let (mut cpu, mut mem) = setup(&[0x01], 0x0400);
    cpu.apply_signals(BusSignals::RESET);
    cpu.apply_signals(BusSignals::EMPTY);
    assert_eq!(cpu.step(&mut mem), 2);
    assert_eq!(cpu.registers().pc, 0x0400);
}
