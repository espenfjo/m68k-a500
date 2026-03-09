# m68k-emulator (Motorola 68000 skeleton)

A starter Rust project for building a Motorola 68000 (m68k) emulator.

## What is included

- `Cpu68000` core structure with registers and status register
- A `Bus` trait (byte/word/long big-endian helpers)
- Simple in-memory `Ram` implementation
- Minimal instruction decoder/executor with:
  - `NOP` (`0x4E71`)
  - `STOP` (`0x4E72`)
- Integration tests (`tests/cpu_smoke.rs`)
- Small runnable example (`examples/run_nop.rs`)
- CLI binary (`src/main.rs`) that loads a ROM and runs the CPU

## Quick start

```bash
cargo test
cargo run --example run_nop
```

Run ROM with the CLI:

```bash
cargo run -- --rom path/to/rom.bin
cargo run -- --rom path/to/rom.bin --load-addr 0x000000 --max-steps 500000 --trace
```

> Note: reset vectors are read from address `0x000000`:
> - long @ `0x000000` = initial SSP
> - long @ `0x000004` = initial PC

## Project layout

- `src/cpu.rs` – CPU state, reset, step loop, execute dispatch
- `src/instruction.rs` – instruction model + decode stub
- `src/bus.rs` – bus trait + bus errors + helpers
- `src/memory.rs` – RAM bus implementation
- `src/main.rs` – CLI runner for ROM loading/execution
- `tests/cpu_smoke.rs` – baseline harness

## Next suggested steps

1. Add effective addressing mode decoder.
2. Split instruction decode from execute micro-ops.
3. Add exception/interrupt handling and vector dispatch.
4. Enforce alignment checks for word/long access.
5. Add per-instruction cycle-accurate timing tables.
6. Add reference tests from known 68000 test ROMs.
