// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The oxide68 Contributors

use crate::internal::InternalPeripheral;
use crate::peripheral::{BusSignals, Clocked};

fn fresh() -> InternalPeripheral {
    InternalPeripheral::new()
}

// ---------------------------------------------------------------------------
// owns()
// ---------------------------------------------------------------------------

#[test]
fn owns_io_registers() {
    assert!(InternalPeripheral::owns(0x0000));
    assert!(InternalPeripheral::owns(0x001F));
    assert!(!InternalPeripheral::owns(0x0020));
}

#[test]
fn owns_internal_ram() {
    assert!(!InternalPeripheral::owns(0x007F));
    assert!(InternalPeripheral::owns(0x0080));
    assert!(InternalPeripheral::owns(0x00FF));
    assert!(!InternalPeripheral::owns(0x0100));
}

// ---------------------------------------------------------------------------
// Internal RAM
// ---------------------------------------------------------------------------

#[test]
fn ram_read_write() {
    let mut p = fresh();
    p.write(0x0080, 0xAB);
    assert_eq!(p.read(0x0080), 0xAB);
    p.write(0x00FF, 0x42);
    assert_eq!(p.read(0x00FF), 0x42);
}

#[test]
fn ram_initialises_to_zero() {
    let mut p = fresh();
    for addr in 0x0080u16..=0x00FF {
        assert_eq!(p.read(addr), 0x00, "addr={:#06X}", addr);
    }
}

#[test]
fn reset_restores_timer_and_control_state_and_preserves_ram() {
    let mut p = fresh();
    p.write(0x0080, 0xA5);
    p.write(0x00FF, 0x5A);
    p.write(0x0000, 0xFF); // P1DDR
    p.write(0x0002, 0xA7); // P1DR
    p.write(0x0011, 0xFF); // TRCSR
    p.write(0x000C, 0xFE); // OCR = 0xFFFE
    p.write(0x0008, 0x18); // Enable both timer interrupts.
    let both = BusSignals::TIMER_OC | BusSignals::TIMER_OV;
    assert_eq!(p.tick(0x10001), both);
    assert_eq!(p.read(0x0008), 0x78); // Arm both flag-clear sequences.

    p.reset();
    assert_eq!(p.frc(), 0);
    assert_eq!(p.ocr(), 0xFFFF);
    assert_eq!(p.tcsr(), 0);
    assert_eq!(p.tick(0), BusSignals::EMPTY);
    assert_eq!(p.peek(0x0080), 0xA5);
    assert_eq!(p.peek(0x00FF), 0x5A);
    assert_eq!(p.peek(0x0000), 0);
    assert_eq!(p.peek(0x0002), 0xA7);
    assert_eq!(p.peek(0x0011), 0x20);

    p.write(0x0008, 0x18);
    assert_eq!(p.tick(0x10000), both);
    p.write(0x000B, 0xFF);
    let _ = p.read(0x0009);
    assert_eq!(p.tick(0), both); // Neither timer flag was armed for clearing.
}

// ---------------------------------------------------------------------------
// Port register stubs
// ---------------------------------------------------------------------------

#[test]
fn port_register_read_write() {
    let mut p = fresh();
    p.write(0x0000, 0xFF); // P1DDR
    assert_eq!(p.read(0x0000), 0xFF);
    p.write(0x0002, 0x55); // P1DR
    assert_eq!(p.read(0x0002), 0x55);
}

#[test]
fn reserved_io_reads_0xff() {
    let mut p = fresh();
    assert_eq!(p.read(0x0006), 0xFF);
    assert_eq!(p.read(0x0007), 0xFF);
    assert_eq!(p.read(0x001F), 0xFF);
}

// ---------------------------------------------------------------------------
// FRC — Free-Running Counter
// ---------------------------------------------------------------------------

#[test]
fn frc_starts_at_zero() {
    let p = fresh();
    assert_eq!(p.frc(), 0x0000);
}

#[test]
fn frc_increments_on_tick() {
    let mut p = fresh();
    let _ = p.tick(1);
    assert_eq!(p.frc(), 0x0001);
    let _ = p.tick(4);
    assert_eq!(p.frc(), 0x0005);
}

#[test]
fn frc_high_low_bytes_readable() {
    let mut p = fresh();
    let _ = p.tick(0x0123); // FRC = 0x0123
    assert_eq!(p.read(0x0009), 0x01); // FRCH
    assert_eq!(p.read(0x000A), 0x23); // FRCL
}

#[test]
fn frc_is_read_only() {
    let mut p = fresh();
    let _ = p.tick(10);
    p.write(0x0009, 0xAA); // ignored
    p.write(0x000A, 0xBB); // ignored
    assert_eq!(p.frc(), 10);
}

// ---------------------------------------------------------------------------
// OCR — Output Compare Register
// ---------------------------------------------------------------------------

#[test]
fn ocr_default_is_0xffff() {
    let p = fresh();
    assert_eq!(p.ocr(), 0xFFFF);
}

#[test]
fn ocr_write_read_roundtrip() {
    let mut p = fresh();
    p.write(0x000B, 0x12); // OCRH
    p.write(0x000C, 0x34); // OCRL
    assert_eq!(p.read(0x000B), 0x12);
    assert_eq!(p.read(0x000C), 0x34);
    assert_eq!(p.ocr(), 0x1234);
}

// ---------------------------------------------------------------------------
// OCF — Output Compare Flag
// ---------------------------------------------------------------------------

#[test]
fn ocf_set_when_frc_equals_ocr() {
    let mut p = fresh();
    // Set OCR = 5; FRC starts at 0, so OCF fires after 5 ticks.
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x05);
    let _ = p.tick(5); // FRC: 0→5, matches OCR=5 on last tick
    assert_eq!(p.tcsr() & 0x40, 0x40, "OCF should be set");
}

#[test]
fn ocf_not_set_before_match() {
    let mut p = fresh();
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x05);
    let _ = p.tick(4);
    assert_eq!(p.tcsr() & 0x40, 0x00, "OCF should not be set before match");
}

#[test]
fn ocf_cleared_by_two_step_sequence() {
    let mut p = fresh();
    // Set OCR = 3, tick to match
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x03);
    let _ = p.tick(3); // OCF set
    assert_eq!(p.tcsr() & 0x40, 0x40);

    // Step 1: read TCSR while OCF=1
    let _ = p.read(0x0008);
    // OCF still set after just reading TCSR
    assert_eq!(p.tcsr() & 0x40, 0x40);

    // Step 2: write OCR high byte → clears OCF
    p.write(0x000B, 0x00);
    assert_eq!(p.tcsr() & 0x40, 0x00, "OCF should be cleared");
}

#[test]
fn ocf_cleared_by_writing_ocr_low_byte() {
    let mut p = fresh();
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x03);
    let _ = p.tick(3); // OCF set
    assert_eq!(p.tcsr() & 0x40, 0x40);

    let _ = p.read(0x0008);
    p.write(0x000C, 0x10);
    assert_eq!(p.tcsr() & 0x40, 0x00, "writing OCRL should also clear OCF");
}

#[test]
fn writing_ocrh_inhibits_compare_for_one_cycle() {
    let mut p = fresh();
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x05);
    let _ = p.tick(4); // FRC = 4

    // Writing OCRH inhibits output compare on the immediately following cycle (FRC -> 5).
    p.write(0x000B, 0x00);
    let _ = p.tick(1); // FRC = 5, inhibited
    assert_eq!(
        p.tcsr() & 0x40,
        0x00,
        "compare must be inhibited for 1 cycle"
    );

    // Inhibit expires automatically after one cycle, so a subsequent match fires normally.
    let _ = p.tick(0xFFFF); // wraps to FRC = 4
    let _ = p.tick(1); // FRC = 5, not inhibited
    assert_eq!(p.tcsr() & 0x40, 0x40, "compare must resume after 1 cycle");
}

#[test]
fn ocf_not_cleared_without_prior_tcsr_read() {
    let mut p = fresh();
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x02);
    let _ = p.tick(2); // OCF set
    // Write OCR high without reading TCSR first — should NOT clear OCF
    p.write(0x000B, 0x00);
    assert_eq!(p.tcsr() & 0x40, 0x40, "OCF should still be set");
}

// ---------------------------------------------------------------------------
// TOF — Timer Overflow Flag
// ---------------------------------------------------------------------------

#[test]
fn tof_set_on_frc_wrap() {
    let mut p = fresh();
    let _ = p.tick(0xFFFF); // FRC = 0xFFFF
    let _ = p.tick(1); // FRC wraps to 0x0000 → TOF set
    assert_eq!(p.tcsr() & 0x20, 0x20, "TOF should be set");
    assert_eq!(p.frc(), 0x0000);
}

#[test]
fn tof_cleared_by_two_step_sequence() {
    let mut p = fresh();
    let _ = p.tick(0x10000); // wrap once
    assert_eq!(p.tcsr() & 0x20, 0x20);

    // Step 1: read TCSR while TOF=1
    let _ = p.read(0x0008);
    assert_eq!(p.tcsr() & 0x20, 0x20, "TOF still set after TCSR read");

    // Step 2: read FRCH → clears TOF
    let _ = p.read(0x0009);
    assert_eq!(p.tcsr() & 0x20, 0x00, "TOF should be cleared");
}

#[test]
fn peek_preserves_timer_flag_clear_sequences() {
    let mut p = fresh();
    p.write(0x0008, 0x18); // Enable both timer interrupts.
    let signals = BusSignals::TIMER_OC | BusSignals::TIMER_OV;
    assert_eq!(p.tick(0x1_1234), signals);

    assert_eq!(p.peek(0x0008), 0x78);
    p.write(0x000B, 0);
    assert_eq!(p.read(0x0009), 0x12);
    assert_eq!(p.tick(0), signals);

    assert_eq!(p.read(0x0008), 0x78);
    assert_eq!(p.peek(0x0009), 0x12);
    assert_eq!(p.tick(0), signals);

    p.write(0x000B, 0);
    assert_eq!(p.read(0x0009), 0x12);
    assert_eq!(p.tick(0), BusSignals::EMPTY);
}

// ---------------------------------------------------------------------------
// Interrupt signals from tick()
// ---------------------------------------------------------------------------

#[test]
fn timer_oc_signal_requires_eoci() {
    let mut p = fresh();
    // OCR = 5, EOCI disabled (bit 3 of TCSR = 0)
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x05);
    let signals = p.tick(5); // OCF set, but EOCI=0
    assert!(
        !signals.contains(BusSignals::TIMER_OC),
        "TIMER_OC should not fire without EOCI"
    );
}

#[test]
fn timer_oc_signal_fires_when_eoci_set() {
    let mut p = fresh();
    p.write(0x0008, 0x08); // TCSR: set EOCI
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x05);
    let signals = p.tick(5);
    assert!(
        signals.contains(BusSignals::TIMER_OC),
        "TIMER_OC should fire with EOCI set"
    );
}

#[test]
fn timer_ov_signal_requires_etoi() {
    let mut p = fresh();
    // No ETOI set
    let _ = p.tick(0x10000); // wrap
    let signals = p.tick(0); // check signals without advancing
    assert!(!signals.contains(BusSignals::TIMER_OV));
}

#[test]
fn timer_ov_signal_fires_when_etoi_set() {
    let mut p = fresh();
    p.write(0x0008, 0x10); // TCSR: set ETOI
    let signals = p.tick(0x10000); // wraps → TOF set
    assert!(
        signals.contains(BusSignals::TIMER_OV),
        "TIMER_OV should fire with ETOI set"
    );
}

#[test]
fn timer_oc_stays_asserted_until_flag_cleared() {
    let mut p = fresh();
    p.write(0x0008, 0x08); // EOCI
    p.write(0x000B, 0x00);
    p.write(0x000C, 0x03);
    let _ = p.tick(3); // OCF set
    // Signal should still be asserted on subsequent ticks (level-triggered)
    let s1 = p.tick(1);
    let s2 = p.tick(1);
    assert!(s1.contains(BusSignals::TIMER_OC));
    assert!(s2.contains(BusSignals::TIMER_OC));

    // Clear: read TCSR then write OCRH
    let _ = p.read(0x0008);
    p.write(0x000B, 0x00);
    let s3 = p.tick(1);
    assert!(
        !s3.contains(BusSignals::TIMER_OC),
        "TIMER_OC should stop after OCF cleared"
    );
}

// ---------------------------------------------------------------------------
// TCSR write: only control bits writable (flags are hardware-set)
// ---------------------------------------------------------------------------

#[test]
fn tcsr_flags_not_writable() {
    let mut p = fresh();
    // Try to set flags (bits 7-5) via write — should be ignored
    p.write(0x0008, 0xE0); // attempt to set ICF|OCF|TOF
    assert_eq!(p.tcsr() & 0xE0, 0x00, "hardware flags must not be writable");
}

#[test]
fn tcsr_control_bits_writable() {
    let mut p = fresh();
    p.write(0x0008, 0x1F); // all control bits (ETOI|EOCI|ICIE|IEDG|OLVL)
    assert_eq!(p.tcsr() & 0x1F, 0x1F);
}
