# AGENTS.md

This repository contains a hobby 68000 emulator written on a Linux host. The focus is the CPU core and the immediate machinery around it, not a full historical machine and not a full OS target.

If you are working on this codebase, optimize for clarity, debuggability, and incremental bring-up.

## Project goal

Build a small Motorola 68000 emulator that can:

- boot from a ROM image
- read the initial reset vectors
- fetch, decode, and execute instructions
- expose a minimal bus / memory map
- support a few simple MMIO devices such as a fake UART and timer
- provide good tracing and debugging output

The emulator runs as a normal Linux userspace process. It is not meant to require rebooting the host, kernel modules, VMs, or system emulation infrastructure.

## Non-goals

Unless explicitly requested, do not expand scope into these areas:

- Linux boot support
- full workstation / console emulation
- cycle-accurate timing
- GUI frontends
- JIT compilation / dynamic recompilation
- MMU / PMMU / virtual memory
- FPU support
- precise prefetch behavior
- full exception model from day one
- complete instruction set before basic bring-up works

A small, correct-ish bring-up path is more important than broad ISA coverage.

## Target CPU

Start with the plain Motorola 68000.

Assumptions:

- big-endian memory layout
- 16-bit instruction fetch granularity
- 32-bit programmer-visible registers
- reset vector table at address 0x000000
- initial SSP read from 0x000000
- initial PC read from 0x000004

Do not silently drift into 68020+, ColdFire, or Linux/m68k-specific behavior unless the task explicitly asks for it.

## Host environment

- Host OS: Linux
- Preferred implementation language: Rust
- Guest programs: start with hand-written 68000 assembly
- Guest binary format: prefer ELF during development, with optional conversion to flat binary later

Rust is preferred for the emulator implementation because safety and refactoring matter here. Guest code does not need to be Rust.

## Design priorities

In order of importance:

1. Correct and readable core state transitions
2. Excellent tracing / observability
3. Clean separation of CPU, decode, execute, and bus logic
4. Small incremental milestones
5. Performance only after correctness and tooling are decent

Avoid cleverness that makes the emulator harder to reason about.

## Architecture guidance

Use a structure roughly like this:

- `cpu.rs` - CPU registers, status register, reset logic, stepping entry point
- `decode.rs` - instruction decoding from fetched opwords / extension words
- `execute.rs` - semantic execution of decoded instructions
- `bus.rs` - memory and MMIO abstraction
- `memory.rs` - backing RAM / ROM implementation
- `devices/` - fake UART, timer, interrupt controller later
- `main.rs` or `lib.rs` - CLI / wiring

Keep fetch, decode, and execute logically separate.

Preferred pattern:

1. fetch opword(s)
2. decode into a structured instruction enum
3. execute against CPU + bus
4. emit trace information

Do not bury instruction semantics directly inside an unreadable giant decode match if it can be avoided.

## CPU state

The CPU model should at minimum contain:

- `d[8]` data registers
- `a[8]` address registers
- `pc`
- `sr`
- a halted / stopped state
- enough internal helpers to read / write condition codes later

When convenient, treat `A7` as the active stack pointer and keep the implementation simple initially.

## Bus and memory

Use an explicit bus abstraction early.

Minimum operations:

- `read8(addr)`
- `read16(addr)`
- `read32(addr)`
- `write8(addr, value)`
- `write16(addr, value)`
- `write32(addr, value)`

Rules:

- 68000 memory is big-endian
- unaligned access behavior may initially be simplified, but the simplification must be documented
- MMIO should not be hard-coded all over the codebase; keep device dispatch centralized

A very small early memory map is fine, for example:

- `0x000000 - 0x00FFFF` ROM
- `0x010000 - 0x01FFFF` RAM
- `0x00F000` UART data register
- `0x00F002` UART status register
- `0x00F100` timer register block

This is a fantasy machine. It does not need to match real hardware.

## Bring-up plan

Always prefer the smallest milestone that produces visible progress.

### Milestone 1 - Reset and fetch

Implement:

- memory backing store
- reset vector load
- PC initialization
- fetch of first opword
- trace output showing PC and raw opcode

Success means the emulator can load a ROM image and start decoding from the reset PC.

### Milestone 2 - Tiny decode / execute loop

Implement a very small subset first, for example:

- `NOP`
- `BRA` short displacement
- a temporary fake halt opcode for bring-up if useful

Success means the emulator can execute a tiny ROM and visibly change control flow.

### Milestone 3 - Useful integer subset

Then add only a few genuinely useful instructions:

- `MOVEQ`
- `MOVE` small subset
- `ADDQ`
- `SUBQ`
- `CMP`
- `BNE` / `BEQ`
- `JSR`
- `RTS`

Do not attempt full addressing mode coverage immediately.

### Milestone 4 - Fake UART output

Add a fake UART MMIO device so guest code can print characters to host stdout.

Success means a ROM can print `HELLO` and loop forever.

### Milestone 5 - Exceptions and interrupts

Only after the above works:

- illegal instruction trap skeleton
- address / bus fault strategy
- timer-triggered interrupt path

Keep this minimal and documented.

## Testing strategy

Testing matters. This project will be miserable without it.

### Required testing layers

1. **Unit tests** for helpers
   - big-endian reads / writes
   - sign extension helpers
   - condition code helpers
   - effective address helper logic

2. **Instruction tests**
   - load CPU and memory state
   - execute one instruction
   - assert resulting CPU and memory state

3. **Tiny ROM tests**
   - boot a tiny binary
   - step N instructions
   - assert final state or UART output

4. **Trace-based debugging**
   - every step should be easy to inspect

### Trace output

Keep trace output human-friendly. A useful default format is something like:

`00000100: 4E71  NOP        D0=00000000 D1=00000000 A7=0001FFFC SR=2700`

Good observability is more valuable than pretty architecture diagrams.

## Coding style

- prefer small explicit functions
- prefer named helper functions over repeated bit-twiddling expressions
- prefer enums / structs for decoded instructions instead of opaque tuples
- document temporary shortcuts clearly
- do not silently implement incorrect behavior if a `todo!()` or explicit error would be clearer

When making a simplification, state it in code comments and in commit messages.

## Performance guidance

Do not optimize prematurely.

Specifically, avoid these until the core is stable:

- giant precomputed decode tables unless they clearly improve maintainability
- unsafe code for speed
- threaded execution
- JIT / dynamic recompilation
- micro-optimizing memory access paths before tests exist

A slow emulator with excellent traces is currently better than a fast opaque one.

## Tooling guidance

Useful project features to add early:

- CLI argument for ROM path
- `--trace` flag
- `--max-steps N`
- register dump on exit
- optional disassembly of the current instruction

Useful future features:

- breakpoints
- watchpoints
- memory dump commands
- step / continue debugger loop

## Guest software guidance

Guest code should start as tiny hand-written assembly programs.

Recommended first examples:

1. reset -> `NOP` -> infinite `BRA`
2. set register values and branch
3. write one character to UART MMIO
4. print a short string
5. simple subroutine call and return

Do not pull in a libc, startup runtime, or an OS expectation before the emulator can already boot and run hand-written programs.

## What to avoid when proposing changes

Avoid suggestions that assume this project needs:

- QEMU as a required runtime
- a real board model
- Linux boot support
- complete ISA coverage immediately
- a GUI before the CLI and traces are solid
- a giant framework or plugin system

If a task can be completed with a simple local change, prefer that.

## Expected workflow for implementation agents

When implementing features:

1. restate the exact narrow goal
2. identify the smallest change set that advances bring-up
3. implement the change cleanly
4. add or update tests
5. show how to run it
6. note any simplifications or known inaccuracies

Prefer incremental PR-sized progress over sweeping rewrites.

## First concrete target

The first meaningful target for this repository is:

> Boot a tiny 68000 ROM, read the reset vectors, execute a few instructions, and print a short message through a fake UART.

Everything should be in service of that.

## Suggested initial instruction subset

A minimal but useful early subset is:

- `NOP`
- `BRA`
- `MOVEQ`
- `MOVE` limited forms
- `ADDQ`
- `SUBQ`
- `CMP`
- `BEQ`
- `BNE`
- `JSR`
- `RTS`

This subset is enough to make the emulator feel alive without drowning in full 68000 complexity.

## Final note

Keep the project fun.

This repository is meant to explore CPU emulation, decoding, state transitions, and simple machine bring-up. If a proposed change drags the project toward “full historical computer emulator” or “boot a real OS” too early, push back and return to the smallest useful milestone until we are ready to boot something real.