# mc6801-core

- Keep the library dependency-free and compatible with `#![no_std]`.
- Keep board memory maps and reset orchestration in the host. This crate owns CPU execution and the MC6801's on-chip RAM and peripherals.
- Keep `Memory::peek` free of side effects. Preserve byte access order for memory-mapped I/O, including low-byte-first stack word pushes.
- Keep `Clocked::tick(0)` as a pin sample that leaves peripheral time unchanged.
- Run `cargo test` in the crate and `cargo test --workspace` from the parent workspace after code changes.
