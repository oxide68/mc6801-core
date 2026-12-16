# Changelog

## 0.2.0 (unreleased)

### Migrating from 0.1.0

- Implement `Memory::peek(&self, addr: u16) -> u8` on every bus. Inspection
  must leave device state unchanged. For on-chip addresses, delegate to
  `InternalPeripheral::peek`.
- Replace `cpu.apply_signals(current, previous)` with
  `cpu.apply_signals(current)`. Pass the complete set of asserted signals,
  including levels that have stayed high. The CPU tracks NMI edges internally.
- Handle a zero return from `Cpu::step` when the CPU is halted. Hosts that
  need peripherals to keep running during halt must clock them separately.
  `Cpu::run` now returns early on halt. Waiting in `WAI` still takes one
  cycle per idle step.

### Added

- Select MC6800, MC6802 or MC6808 execution with `Cpu::with_variant`.
  `Cpu::new()` retains MC6801 behavior, also used for MC6803.
- Query timing for a specific CPU with `instruction_cycles_for`. The two
  CPU families differ in instruction availability, timing and `CPX` flags.
- Use the dependency-free library in `no_std` environments.
- Reset on-chip timer and I/O state with `InternalPeripheral::reset` while
  preserving RAM. The host coordinates board-wide resets.

### Fixed

- Corrected MC6801 instruction timing and interrupt handling, including
  the one-instruction delay after `CLI` or `TAP` clears the interrupt mask.
- Kept IRQ asserted until the host lowers the line and prevented a second
  stack frame when an interrupt wakes the CPU from `WAI`.
- Preserved sampled RESET pulses between steps. A held RESET idles the CPU
  until release, when the CPU fetches the reset vector.
- Preserved low-byte-first stack word writes across address wraparound.
- Corrected timer flag clearing and output compare inhibition after writes
  to the high byte of the output compare register.
