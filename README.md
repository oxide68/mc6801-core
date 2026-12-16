# mc6801-core

A dependency-free, `no_std` Rust library for emulating the Motorola **MC6801 / MC6803** and **MC6800 / MC6802 / MC6808** microprocessor family. The CPU executes one instruction or handles one interrupt at a time and reports the elapsed E-clock cycles. The host supplies the memory map and advances peripherals between steps.

## Supported CPU variants

- **`CpuVariant::Mc6801`** (default; alias `CpuVariant::MC6803`): full MC6801/MC6803 instruction set (`LDD`, `STD`, `ADDD`, `SUBD`, `LSRD`, `ASLD`, `MUL`, `ABX`, `PSHX`, `PULX`, `BRN`, direct `JSR`), MC6801 cycle timings, full 16-bit `CPX` flags, and internal timer interrupts.
- **`CpuVariant::Mc6800`** (aliases `CpuVariant::MC6802`, `CpuVariant::MC6808`): MC6800/MC6802/MC6808 instruction set, MC6800 cycle timings, and MC6800 `CPX` flags (16-bit `Z`, high-byte `N`/`V`, `C` unchanged). Select with `Cpu::with_variant(CpuVariant::MC6808)` and omit `InternalPeripheral` on boards without on-chip 6801 I/O.

## Run an instruction

Implement `Memory` for your bus. The CPU uses `read` and `write` for execution. Debuggers and disassemblers can use `peek` to inspect memory-mapped registers without triggering read side effects.

```rust
use mc6801_core::{Cpu, Memory, VEC_RESET};

struct FlatRam([u8; 65536]);

impl Memory for FlatRam {
    fn read(&mut self, addr: u16) -> u8 {
        self.peek(addr)
    }

    fn peek(&self, addr: u16) -> u8 {
        self.0[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.0[addr as usize] = value;
    }
}

fn main() {
    let mut ram = FlatRam([0; 65536]);
    ram.write_word(VEC_RESET, 0x0400);
    ram.write(0x0400, 0x01); // MC6801 NOP

    let mut cpu = Cpu::new();
    cpu.reset(&mut ram);
    assert_eq!(cpu.step(&mut ram), 2);
    assert_eq!(cpu.registers().pc, 0x0401);
}
```

## Interrupts and peripherals

Use `Clocked::tick(0)` to sample signals before the first CPU step. After each step, pass its cycle count to the clocked devices, combine their returned `BusSignals` with `|`, and pass the full snapshot to `Cpu::apply_signals(signals)`. The CPU detects NMI edges internally and samples IRQ and timer interrupts as levels.

`Cpu::step` returns one idle cycle while waiting in `WAI` or while RESET is held. When RESET is released, it fetches the reset vector. A halted CPU returns zero cycles. A board with a watchdog or other devices that run during halt can advance those devices separately and continue sampling pins. For memory-only execution, `Cpu::run` runs to a cycle budget or halt. Undefined opcodes set the sticky `Cpu::illegal()` flag, and the host decides whether to stop.

### On-chip RAM and I/O

Add an `InternalPeripheral` to your bus and route `read`, `peek`, and `write` to it for addresses accepted by `InternalPeripheral::owns`.

| Address range | Contents |
| --- | --- |
| `0x0000–0x001F` | On-chip I/O register window |
| `0x0080–0x00FF` | 128 bytes of internal RAM |

The peripheral models the 16-bit free-running timer, output compare, overflow, and their interrupt flags. Input capture, parallel ports, and the serial interface (SCI) are register stubs. For a board-wide reset, call `InternalPeripheral::reset` before the CPU fetches its reset vector. This resets the timer and modeled I/O control state while preserving internal RAM.

## Build and test

```sh
cargo build
cargo test
```

The test suite includes unit tests, documentation examples, and a checked-in MC6801 assembly test binary. To trace a raw program using the included flat-memory example, give its path and hexadecimal load address.

```sh
cargo run --example flat_bus -- program.bin 0400 --trace --max-cycles 1000
```

## License

Licensed under the Apache License, Version 2.0 ([LICENSE](LICENSE)). See
[NOTICE](NOTICE) for attribution details.
