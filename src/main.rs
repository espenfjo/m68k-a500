use std::fs;
use std::path::PathBuf;

use clap::Parser;
use m68k_emulator::devices::uart::Uart;
use m68k_emulator::memory::Ram;
use m68k_emulator::system_bus::SystemBus;
use m68k_emulator::{Cpu68000, StepResult};
use tracing::{error, info, trace};

const DEFAULT_RAM_SIZE: usize = 1024 * 1024;

#[derive(Debug, Parser)]
#[command(
    name = "m68k-emulator",
    about = "Minimal Motorola 68000 emulator runner",
    version
)]
struct Config {
    /// Path to raw m68k ROM/binary image
    #[arg(long)]
    rom: PathBuf,

    /// Load address in memory (hex like 0x1000 or decimal)
    #[arg(long, default_value = "0x000000", value_parser = parse_u32)]
    load_addr: u32,

    /// Maximum instruction steps (hex like 0x1000 or decimal)
    #[arg(long, default_value = "1000000", value_parser = parse_u64)]
    max_steps: u64,

    /// Print per-step trace
    #[arg(long, default_value_t = false)]
    trace: bool,
    /// Print per-step trace
    #[arg(long, default_value_t = false)]
    debug: bool,
}

fn parse_u32(s: &str) -> Result<u32, String> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).map_err(|e| format!("invalid hex value '{s}': {e}"))
    } else {
        s.parse::<u32>()
            .map_err(|e| format!("invalid numeric value '{s}': {e}"))
    }
}

fn parse_u64(s: &str) -> Result<u64, String> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|e| format!("invalid hex value '{s}': {e}"))
    } else {
        s.parse::<u64>()
            .map_err(|e| format!("invalid numeric value '{s}': {e}"))
    }
}

fn main() {
    if let Err(e) = run() {
        error!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let config = Config::parse();

    if config.trace {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .init();
    } else if config.debug {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .init();
    }

    let rom = fs::read(&config.rom)
        .map_err(|e| format!("failed to read ROM '{}': {e}", config.rom.display()))?;

    let ram = Ram::new(DEFAULT_RAM_SIZE);
    let uart = Uart::new();
    let mut system_bus = SystemBus { ram, uart };

    system_bus
        .load(config.load_addr, &rom)
        .map_err(|e| format!("failed to load ROM at 0x{:08X}: {e}", config.load_addr))?;

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut system_bus)
        .map_err(|e| format!("reset failed (check vector table at 0x000000): {e}"))?;
    info!("Starting CPU");
    for step in 0..config.max_steps {
        let before_pc = cpu.pc;
        let result = cpu
            .step(&mut system_bus)
            .map_err(|e| format!("execution failed at step {step}, PC=0x{before_pc:08X}: {e}"))?;

        trace!(
            "step={step} pc=0x{before_pc:08X} -> 0x{:08X} cycles={}",
            cpu.pc, cpu.cycles
        );

        if matches!(result, StepResult::Halt) {
            info!(
                "CPU halted at step={step}, pc=0x{:08X}, cycles={}",
                cpu.pc, cpu.cycles
            );
            return Ok(());
        }
    }

    info!(
        "Reached max steps ({}) at pc=0x{:08X}, cycles={}",
        config.max_steps, cpu.pc, cpu.cycles
    );
    Ok(())
}
