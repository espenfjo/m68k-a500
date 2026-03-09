# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
# Build
cargo build

# Run all tests (integration + unit)
cargo test

# Run a single test by name
cargo test <test_name>

# Run only unit tests inside a module (e.g. alu)
cargo test --lib alu

# Run only integration tests
cargo test --test cpu_smoke

# Run the NOP example
cargo run --example run_nop

# Run a ROM image
cargo run -- --rom rom.bin
cargo run -- --rom rom.bin --load-addr 0x000000 --max-steps 500000 --trace
```

The `--trace` flag enables `TRACE`-level logging via `tracing-subscriber`. Without it only `INFO` and above are shown.

## Architecture

This is a Motorola 68000 emulator written as a Rust library (`src/lib.rs`) with a thin CLI binary (`src/main.rs`).

### Module layout

| File | Role |
|------|------|
| `src/cpu.rs` | `Cpu68000` struct (registers, SR flags, `reset`, `step`), `CpuError`, `StepResult` |
| `src/bus.rs` | `Bus` trait with `read_byte`/`write_byte` primitives; word/long built on top |
| `src/memory.rs` | `Ram` — flat byte-array implementing `Bus` |
| `src/helpers.rs` | `EffectiveAddress`, `EaMode`, `EaModeExtended`, `EaSize`; EA read/write dispatch |
| `src/alu.rs` | Pure arithmetic helpers (`add_8/16/32`, `sub_8/16/32`) with correct NZCVX flags |
| `src/instructions/mod.rs` | `Opcode` enum (full 68k surface), `Instruction` struct, top-level `decode()` chain |
| `src/instructions/decode.rs` | `DecodeCtx` — wraps bus reference + opword + PC cursor for extension-word reads |
| `src/instructions/<name>.rs` | Per-instruction `try_decode` (returns `Option<Instruction>`) and `execute` |

### Fetch → Decode → Execute flow

`Cpu68000::step` in `cpu.rs`:
1. **Fetch** opword via `bus.read_word(pc)`.
2. Build a `DecodeCtx` (holds `&bus`, `opword`, `start_pc`, `next_pc`).
3. Call the top-level `decode()` chain in `instructions/mod.rs`, which tries each instruction module's `try_decode` in order. Each decoder may call `ctx.read_ext_word()`/`read_ext_long()` to consume extension words and advance `next_pc`.
4. Set `cpu.pc = ctx.next_pc` (accounts for all extension words consumed).
5. **Execute** via `Cpu68000::execute`, which dispatches on `Opcode` variant to the corresponding module's `execute` function.

### Adding a new instruction

1. Create `src/instructions/<name>.rs` with:
   - `pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError>`
   - `pub fn execute<B: Bus>(cpu: &mut Cpu68000, bus: &mut B, instr: Instruction) -> Result<StepResult, CpuError>`
2. Declare the variant in the `Opcode` enum in `src/instructions/mod.rs`.
3. Add `pub mod <name>;` and a `try_decode` call in the `decode()` chain.
4. Add an `execute` dispatch arm in `Cpu68000::execute` in `cpu.rs`.
5. Add at least one integration test in `tests/`.

### Testing pattern

Integration tests wire up `Ram`, write a vector table (`0x0000`=SSP, `0x0004`=PC), place opcodes at the initial PC, reset and step the CPU, then assert register/SR state. Unit tests for arithmetic live inline in `src/alu.rs`.

### Known simplifications / TODOs

- `AddressIndirectDisplacement`, `AddressIndirectIndex`, and `Extended` EA modes return `UnimplementedInstruction` in `helpers.rs`.
- `A7` byte post-increment/pre-decrement is word-aligned (68000 spec behaviour, documented in `helpers.rs`).
- Unaligned access is not trapped; `BusError` is returned only on out-of-range addresses.
- No exception/interrupt model yet; `STOP` sets `cpu.halted = true` and returns `StepResult::Halt`.

See `AGENTS.md` for project goals, non-goals, milestones, and design philosophy.
