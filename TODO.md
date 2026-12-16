# CPU testing

## Assembly workloads

Keep the 28 existing MC6801 cases. Use new assembly programs to exercise
instructions together and check final memory and register values from Rust.

- [ ] Nest `JSR` and `BSR` calls. Check the return path and verify that the
      stack pointer returns to its starting value.
- [ ] Trigger an interrupt inside a nested subroutine. Verify that `RTI`
      resumes at the expected instruction and both callers return correctly.
- [ ] Add and subtract multi-byte values with `ADC` and `SBC`. Include carry
      and borrow propagation across several bytes.
- [ ] Add packed BCD values across multiple bytes using `DAA`. Include
      9999 + 0001 and check the final carry.
- [ ] Wake from `WAI` with an interrupt. Verify that the CPU stacks only one
      frame and resumes after `WAI` following `RTI`.
- [ ] Copy a buffer across a page boundary and compute a checksum. Check the
      destination, adjacent guard bytes and checksum from Rust.
- [ ] Run a small MC6800 program with `CpuVariant::Mc6800` covering the
      shared instruction set and variant-specific `CPX` flags.

## Timer firmware

- [ ] Map `InternalPeripheral` in a test bus. Have the host reset the peripheral
      before the CPU and sample pins with `tick(0)` without advancing time.
- [ ] Configure output compare in firmware, wait in `WAI`, then acknowledge
      the interrupt, increment a counter and schedule the next compare in
      the handler.
- [ ] Advance the peripheral by each `Cpu::step` cycle count and feed the
      complete signal snapshot back through `Cpu::apply_signals`. Run through
      a timer wrap and check the interrupt count, checksum and cycle budget.

## Assembly harness

- [ ] Fail on unexpected illegal instructions. Report the opcode, pre-step
      PC and cycle count. Use `Memory::peek` for side-effect-free inspection.
- [ ] Require `HaltReason::Pass(28)` for the current suite and update the
      expected value when adding cases.
- [ ] Reassemble the checked-in binaries in CI and compare them byte for
      byte with the fixtures. Keep local `cargo test` assembler-free.

## Independent Rust checks

- [ ] Exhaustively test 8-bit arithmetic, comparisons, multiply, unary
      operations, shifts and rotates. Include both carry inputs where relevant.
      Check results, defined flags and preserved flags with independent formulas.
- [ ] Exercise `DAA` across accumulator, H and C inputs. Check documented
      behavior and exhaustively verify valid packed BCD additions.
- [ ] Test 16-bit arithmetic with boundary values and reproducible random inputs.
- [ ] Check all 256 opcodes on each CPU variant against expectations derived
      from Motorola manuals. Cover legality, length, cycles, control flow,
      register and flag changes, and memory effects.
- [ ] Record ordered bus reads and writes for stack operations, interrupts,
      read-modify-write instructions and word accesses crossing `$FFFF`.
      Verify low-byte-first stack pushes and that `peek` has no side effects.

## Release checks

- [ ] Run debug and release tests in CI, build for a `no_std` target and
      verify the packaged crate includes the test binaries.
- [ ] Document tested variants, timing precision, peripheral limitations
      and the extent of real firmware validation in the README.

## Longer-term validation

- [ ] Compare seeded instruction sequences with an independent emulator.
      Investigate differences against Motorola documentation and save small
      reproductions as regression tests.
- [ ] Run real firmware when available and record reproducible checkpoints.
