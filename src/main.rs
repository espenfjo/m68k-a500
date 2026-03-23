use std::fs;
use std::path::PathBuf;

use clap::Parser;
use tracing::{error, info, trace};

use m68k_emulator::bus::Bus;
pub use m68k_emulator::cpu::{Cpu68000, CpuError, StepResult};
use m68k_emulator::machine::{self, MachineBus, MachineKind};
use m68k_emulator::memory::WatchRange;

const DEFAULT_RAM_SIZE: usize = 1024 * 1024;

#[derive(Debug, Parser)]
#[command(
    name = "m68k-emulator",
    about = "Minimal Motorola 68000 emulator runner",
    version
)]
pub struct Config {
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

    #[arg(long, default_value = "fantasy")]
    machine: MachineKind,
    /// Enable a stdin serial console for the machine
    #[arg(long, default_value_t = false)]
    serial_console: bool,

    /// Enable a framebuffer for video output
    #[arg(long, default_value_t = false)]
    video: bool,

    /// Log RAM writes that overlap the inclusive address range START:END
    #[arg(long = "watch-write", value_parser = parse_watch_range)]
    watch_write: Vec<WatchRange>,

    /// Log RAM reads that overlap the inclusive address range START:END
    #[arg(long = "watch-read", value_parser = parse_watch_range)]
    watch_read: Vec<WatchRange>,

    /// Dump memory bytes for the inclusive address range START:END on exit
    #[arg(long = "dump-range", value_parser = parse_watch_range)]
    dump_range: Vec<WatchRange>,

    /// Let the serial device own the keyboard
    #[arg(long, default_value_t = false)]
    serial_keyboard: bool,

    /// Log Kickstart late blit-descriptor loop progress near 0xFC7C3E
    #[arg(long, default_value_t = false)]
    kick_blit_log: bool,

    /// Log updates to the late Kickstart blit descriptor block at 0x0007FD36
    #[arg(long, default_value_t = false)]
    kick_desc_log: bool,

    /// Log the Kickstart descriptor producer inputs at 0xFC7B36
    #[arg(long, default_value_t = false)]
    kick_producer_log: bool,

    /// Log writes to the Kickstart source blocks that feed the late blit producer
    #[arg(long, default_value_t = false)]
    kick_source_log: bool,

    /// Log Kickstart interrupt transitions for the level-1 and level-3 paths
    #[arg(long, default_value_t = false)]
    kick_irq_log: bool,

    /// Log every entry into FC7C3E (inner blit loop) up to --kick-inner-log-max calls
    #[arg(long, default_value_t = false)]
    kick_inner_log: bool,

    /// Maximum number of FC7C3E entries to log (default 200)
    #[arg(long, default_value_t = 200u64)]
    kick_inner_log_max: u64,

    /// Dump one-shot screen state when Kickstart reaches the FD4242 disk loop
    #[arg(long, default_value_t = false)]
    kick_screen_log: bool,

    /// Log exact BPLCON0/BPLxPT writes with PC, size, addr, and old/new values
    #[arg(long, default_value_t = false)]
    kick_bpl_log: bool,

    /// Inject a keystroke at the given PAL frame number (format: FRAME:ASCII_BYTE).
    /// Can be specified multiple times. The ASCII byte is converted to an Amiga keyboard
    /// scan code and delivered via CIA-A, bypassing the serial port.
    /// Example: --key-script 3000:52 --key-script 3200:53 (52='4', 53='5', navigates
    /// DiagROM to GFX -> RGB test; frames 3000+ required as DiagROM init completes around frame ~2440)
    #[arg(long = "key-script", value_parser = parse_key_script)]
    key_script: Vec<(u64, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KickBlitState {
    a1: u32,
    count: u8,
    index: u16,
    list_ptr: u32,
    shift_mask: u16,
    bltcon0: u16,
    bltcon1: u16,
    bltapt: u32,
    bltbpt: u32,
    bltadat: u16,
    bltbdat: u16,
}

// Level-1 interrupt bits (TBE | DSKBLK | SOFT)
const INTF_LVL1: u16 = (1 << 0) | (1 << 1) | (1 << 2);

// Level-3 interrupt bits (BLIT | VERTB | COPER)
const INTF_LVL3: u16 = (1 << 6) | (1 << 5) | (1 << 4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KickIrqState {
    intreq: u16,
    intena: u16,
}

const KICK_DESC_BASE: u32 = 0x0007FD36;
const KICK_DESC_LEN: usize = 0x3A;
const KICK_SOURCE_TABLE_BASE: u32 = 0x0007FE26;
const KICK_SOURCE_TABLE_LEN: usize = 0x20;
const KICK_SOURCE_ENTRY_BASE: u32 = 0x0007FE8A;
const KICK_SOURCE_ENTRY_LEN: usize = 0x10;

#[derive(Debug, Clone, PartialEq, Eq)]
struct KickDescSnapshot {
    bytes: [u8; KICK_DESC_LEN],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KickProducerState {
    pc: u32,
    a1: u32,
    a2: u32,
    count_src: u8,
    d7_src: u16,
    list_src: u32,
    a1_shift_src: u8,
    a2_bytes_0_7: [u8; 8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct KickSourceSnapshot {
    table: [u8; KICK_SOURCE_TABLE_LEN],
    entry: [u8; KICK_SOURCE_ENTRY_LEN],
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

fn parse_key_script(s: &str) -> Result<(u64, u8), String> {
    let Some((frame_str, byte_str)) = s.split_once(':') else {
        return Err(format!(
            "invalid key-script '{s}': expected FRAME:BYTE, e.g. 200:52"
        ));
    };
    let frame = parse_u64(frame_str)?;
    let byte = byte_str
        .parse::<u8>()
        .map_err(|e| format!("invalid byte value '{byte_str}': {e}"))?;
    Ok((frame, byte))
}

fn parse_watch_range(s: &str) -> Result<WatchRange, String> {
    let Some((start, end)) = s.split_once(':') else {
        return Err(format!(
            "invalid watch range '{s}': expected START:END, for example 0x1000:0x10FF"
        ));
    };

    let start = parse_u32(start)?;
    let end = parse_u32(end)?;
    if start > end {
        return Err(format!(
            "invalid watch range '{s}': start 0x{start:08X} is greater than end 0x{end:08X}"
        ));
    }

    Ok(WatchRange { start, end })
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

    let mut machine = machine::build(
        rom,
        config.machine,
        DEFAULT_RAM_SIZE,
        config.load_addr,
        config.serial_console,
        config.video,
        config.watch_read,
        config.watch_write,
        config.serial_keyboard,
    )?;

    if !config.key_script.is_empty() {
        if let MachineBus::Amiga500(amiga) = &mut machine.bus {
            for (frame, byte) in &config.key_script {
                amiga.add_scripted_key_input(*frame, *byte);
            }
        }
    }

    info!("Starting CPU");
    let dump_ranges = config.dump_range.clone();
    let mut last_kick_blit_state = None;
    let mut last_kick_desc_snapshot = if config.kick_desc_log {
        read_kick_desc_snapshot(&machine)
    } else {
        None
    };
    let mut last_kick_producer_state = None;
    let mut last_kick_source_snapshot = if config.kick_source_log {
        read_kick_source_snapshot(&machine)
    } else {
        None
    };
    let mut last_kick_irq_state = read_kick_irq_state(&machine);
    let mut kick_inner_call_count: u64 = 0;
    let mut kick_screen_dumped = false;
    if config.kick_bpl_log {
        if let MachineBus::Amiga500(amiga) = &mut machine.bus {
            amiga.custom.set_trace_display_writes(true);
        }
    }
    for step in 0..config.max_steps {
        let before_pc = machine.cpu.pc;
        if config.kick_bpl_log {
            if let MachineBus::Amiga500(amiga) = &mut machine.bus {
                amiga.custom.set_trace_pc(before_pc);
            }
        }
        if config.kick_blit_log {
            maybe_log_kick_blit_progress(&machine, &mut last_kick_blit_state);
        }
        if config.kick_inner_log {
            maybe_log_kick_inner_entry(
                step,
                before_pc,
                &machine,
                &mut kick_inner_call_count,
                config.kick_inner_log_max,
            );
        }
        if config.kick_producer_log {
            maybe_log_kick_producer(before_pc, &machine, &mut last_kick_producer_state);
        }
        if config.kick_irq_log {
            maybe_log_kick_irq_before(before_pc, &machine, &last_kick_irq_state);
        }
        if config.kick_screen_log && !kick_screen_dumped {
            kick_screen_dumped = maybe_log_kick_screen_state(step, before_pc, &mut machine);
        }
        let result = machine
            .cpu
            .step(&mut machine.bus)
            .map_err(|e| format!("execution failed at step {step}, PC=0x{before_pc:08X} : {e}"))?;

        trace!(
            "step={step} pc=0x{before_pc:08X} -> 0x{:08X} cycles={}",
            machine.cpu.pc, machine.cpu.cycles
        );

        if config.kick_desc_log {
            maybe_log_kick_desc_change(before_pc, &machine, &mut last_kick_desc_snapshot);
        }
        if config.kick_source_log {
            maybe_log_kick_source_change(before_pc, &machine, &mut last_kick_source_snapshot);
        }
        if config.kick_irq_log {
            maybe_log_kick_irq_after(before_pc, &machine, &mut last_kick_irq_state);
        }

        if matches!(result, StepResult::Halt) {
            info!(
                "CPU halted at step={step}, pc=0x{:08X}, cycles={}",
                machine.cpu.pc, machine.cpu.cycles
            );
            dump_memory_ranges(&machine.bus, &dump_ranges);
            return Ok(());
        }
    }

    info!(
        "Reached max steps ({}) at pc=0x{:08X}, cycles={}",
        config.max_steps, machine.cpu.pc, machine.cpu.cycles
    );
    dump_memory_ranges(&machine.bus, &dump_ranges);
    Ok(())
}

fn maybe_log_kick_blit_progress(
    machine: &machine::Machine,
    last_state: &mut Option<KickBlitState>,
) {
    const LOOP_START: u32 = 0x00FC7C3E;
    const LOOP_END: u32 = 0x00FC7CC4;

    let pc = machine.cpu.pc;
    if !(LOOP_START..=LOOP_END).contains(&pc) {
        return;
    }
    let log_point = matches!(pc, 0x00FC7C8A | 0x00FC7CB4 | 0x00FC7CC0);
    if !log_point {
        return;
    }

    let a1 = machine.cpu.a[1];
    let Ok(count) = machine.bus.read_byte(a1.wrapping_add(1)) else {
        return;
    };
    let Ok(index) = machine.bus.read_word(a1.wrapping_add(2)) else {
        return;
    };
    let Ok(list_ptr) = machine.bus.read_long(a1.wrapping_add(12)) else {
        return;
    };
    let Ok(shift_mask) = machine.bus.read_word(a1.wrapping_add(16)) else {
        return;
    };
    let Ok(bltcon0) = machine.bus.read_word(0x00DF_F040) else {
        return;
    };
    let Ok(bltcon1) = machine.bus.read_word(0x00DF_F042) else {
        return;
    };
    let Ok(bltapt) = machine.bus.read_long(0x00DF_F050) else {
        return;
    };
    let Ok(bltbpt) = machine.bus.read_long(0x00DF_F04C) else {
        return;
    };
    let Ok(bltadat) = machine.bus.read_word(0x00DF_F074) else {
        return;
    };
    let Ok(bltbdat) = machine.bus.read_word(0x00DF_F072) else {
        return;
    };

    let state = KickBlitState {
        a1,
        count,
        index,
        list_ptr,
        shift_mask,
        bltcon0,
        bltcon1,
        bltapt,
        bltbpt,
        bltadat,
        bltbdat,
    };

    let interesting = match last_state.as_ref() {
        Some(prev) => {
            shift_mask != prev.shift_mask
                || count <= 1
                || (count & 0x0f) == 0
                || count.wrapping_add(1) == prev.count
                || list_ptr.wrapping_sub(prev.list_ptr) != 4
                || bltcon0 != prev.bltcon0
                || bltcon1 != prev.bltcon1
                || bltapt != prev.bltapt
                || bltbpt != prev.bltbpt
                || bltadat != prev.bltadat
                || bltbdat != prev.bltbdat
        }
        None => true,
    };

    if !interesting {
        *last_state = Some(state);
        return;
    }

    info!(
        "kick blit loop pc=0x{pc:08X} a1=0x{a1:08X} count=0x{count:02X} index=0x{index:04X} list_ptr=0x{list_ptr:08X} shift_mask=0x{shift_mask:04X} bltcon0=0x{bltcon0:04X} bltcon1=0x{bltcon1:04X} bltapt=0x{bltapt:08X} bltbpt=0x{bltbpt:08X} bltadat=0x{bltadat:04X} bltbdat=0x{bltbdat:04X}"
    );
    *last_state = Some(state);
}

fn read_kick_desc_snapshot(machine: &machine::Machine) -> Option<KickDescSnapshot> {
    let mut bytes = [0u8; KICK_DESC_LEN];
    for (offset, byte) in bytes.iter_mut().enumerate() {
        let addr = KICK_DESC_BASE.wrapping_add(offset as u32);
        *byte = machine.bus.read_byte(addr).ok()?;
    }
    Some(KickDescSnapshot { bytes })
}

fn kick_desc_u8(snapshot: &KickDescSnapshot, offset: usize) -> u8 {
    snapshot.bytes[offset]
}

fn kick_desc_u16(snapshot: &KickDescSnapshot, offset: usize) -> u16 {
    u16::from_be_bytes([snapshot.bytes[offset], snapshot.bytes[offset + 1]])
}

fn kick_desc_u32(snapshot: &KickDescSnapshot, offset: usize) -> u32 {
    u32::from_be_bytes([
        snapshot.bytes[offset],
        snapshot.bytes[offset + 1],
        snapshot.bytes[offset + 2],
        snapshot.bytes[offset + 3],
    ])
}

fn changed_desc_offsets(prev: &KickDescSnapshot, current: &KickDescSnapshot) -> Vec<usize> {
    prev.bytes
        .iter()
        .zip(current.bytes.iter())
        .enumerate()
        .filter_map(|(offset, (a, b))| (a != b).then_some(offset))
        .collect()
}

fn maybe_log_kick_desc_change(
    pc: u32,
    machine: &machine::Machine,
    last_snapshot: &mut Option<KickDescSnapshot>,
) {
    let Some(current) = read_kick_desc_snapshot(machine) else {
        return;
    };

    let Some(previous) = last_snapshot.as_ref() else {
        *last_snapshot = Some(current);
        return;
    };

    let changed = changed_desc_offsets(previous, &current);
    if changed.is_empty() {
        return;
    }

    info!(
        "kick desc update pc=0x{pc:08X} changed={changed:?} count=0x{:02X} index=0x{:04X} table=0x{:08X} ptr8=0x{:08X} list_ptr=0x{:08X} shift_mask=0x{:04X} bltcon0=0x{:04X} bltcon1=0x{:04X} afwm_alwm=0x{:08X} bltbpt=0x{:08X} bltbmod=0x{:04X} addend=0x{:08X} bltcmod=0x{:04X} bltsize=0x{:04X}",
        kick_desc_u8(&current, 1),
        kick_desc_u16(&current, 2),
        kick_desc_u32(&current, 4),
        kick_desc_u32(&current, 8),
        kick_desc_u32(&current, 12),
        kick_desc_u16(&current, 16),
        kick_desc_u16(&current, 18),
        kick_desc_u16(&current, 20),
        kick_desc_u32(&current, 22),
        kick_desc_u32(&current, 32),
        kick_desc_u16(&current, 36),
        kick_desc_u32(&current, 38),
        kick_desc_u16(&current, 42),
        kick_desc_u16(&current, 44),
    );

    *last_snapshot = Some(current);
}

fn read_bytes<const N: usize>(
    machine: &machine::Machine,
    base: u32,
) -> Option<[u8; N]> {
    let mut bytes = [0u8; N];
    for (offset, byte) in bytes.iter_mut().enumerate() {
        *byte = machine.bus.read_byte(base.wrapping_add(offset as u32)).ok()?;
    }
    Some(bytes)
}

fn maybe_log_kick_producer(
    pc: u32,
    machine: &machine::Machine,
    last_state: &mut Option<KickProducerState>,
) {
    const PRODUCER_PC: u32 = 0x00FC7B36;
    if pc != PRODUCER_PC {
        return;
    }

    let a1 = machine.cpu.a[1];
    let a2 = machine.cpu.a[2];
    let Some(a2_bytes_0_7) = read_bytes::<8>(machine, a2) else {
        return;
    };
    let Ok(count_src) = machine.bus.read_byte(a2.wrapping_add(5)) else {
        return;
    };
    let Ok(d7_src) = machine.bus.read_word(a2) else {
        return;
    };
    let Ok(list_src) = machine.bus.read_long(a2.wrapping_add(8)) else {
        return;
    };
    let Ok(a1_shift_src) = machine.bus.read_byte(a1.wrapping_add(24)) else {
        return;
    };

    let state = KickProducerState {
        pc,
        a1,
        a2,
        count_src,
        d7_src,
        list_src,
        a1_shift_src,
        a2_bytes_0_7,
    };

    if last_state.as_ref() == Some(&state) {
        return;
    }

    info!(
        "kick producer pc=0x{pc:08X} a1=0x{a1:08X} a2=0x{a2:08X} count_src=0x{count_src:02X} d7_src=0x{d7_src:04X} list_src=0x{list_src:08X} shift_src=0x{a1_shift_src:02X} a2[0..8]={:02X?}",
        a2_bytes_0_7
    );
    *last_state = Some(state);
}

fn read_kick_source_snapshot(machine: &machine::Machine) -> Option<KickSourceSnapshot> {
    Some(KickSourceSnapshot {
        table: read_bytes::<KICK_SOURCE_TABLE_LEN>(machine, KICK_SOURCE_TABLE_BASE)?,
        entry: read_bytes::<KICK_SOURCE_ENTRY_LEN>(machine, KICK_SOURCE_ENTRY_BASE)?,
    })
}

fn changed_byte_offsets<const N: usize>(before: &[u8; N], after: &[u8; N]) -> Vec<usize> {
    before
        .iter()
        .zip(after.iter())
        .enumerate()
        .filter_map(|(offset, (a, b))| (a != b).then_some(offset))
        .collect()
}

fn maybe_log_kick_source_change(
    pc: u32,
    machine: &machine::Machine,
    last_snapshot: &mut Option<KickSourceSnapshot>,
) {
    let Some(current) = read_kick_source_snapshot(machine) else {
        return;
    };

    let Some(previous) = last_snapshot.as_ref() else {
        *last_snapshot = Some(current);
        return;
    };

    let table_changed = changed_byte_offsets(&previous.table, &current.table);
    let entry_changed = changed_byte_offsets(&previous.entry, &current.entry);
    if table_changed.is_empty() && entry_changed.is_empty() {
        return;
    }

    info!(
        "kick source update pc=0x{pc:08X} table_changed={table_changed:?} entry_changed={entry_changed:?} table={:02X?} entry={:02X?}",
        current.table,
        current.entry
    );

    *last_snapshot = Some(current);
}

fn read_kick_irq_state(machine: &machine::Machine) -> Option<KickIrqState> {
    if let MachineBus::Amiga500(ref bus) = machine.bus {
        Some(KickIrqState {
            intreq: bus.custom.regs.intreq,
            intena: bus.custom.regs.intena,
        })
    } else {
        None
    }
}

fn intf_bit_names(bits: u16) -> String {
    let names = [
        (1u16 << 13, "EXTER"),
        (1u16 << 12, "DSKSYN"),
        (1u16 << 11, "RBF"),
        (1u16 << 10, "AUD3"),
        (1u16 << 9, "AUD2"),
        (1u16 << 8, "AUD1"),
        (1u16 << 7, "AUD0"),
        (1u16 << 6, "BLIT"),
        (1u16 << 5, "VERTB"),
        (1u16 << 4, "COPER"),
        (1u16 << 3, "PORTS"),
        (1u16 << 2, "SOFT"),
        (1u16 << 1, "DSKBLK"),
        (1u16 << 0, "TBE"),
    ];
    let active: Vec<&str> = names
        .iter()
        .filter(|(mask, _)| bits & mask != 0)
        .map(|(_, name)| *name)
        .collect();
    if active.is_empty() {
        "none".to_string()
    } else {
        active.join("|")
    }
}

/// Called before machine.cpu.step() — logs if a level-1 or level-3 interrupt is about to be
/// taken, and logs when the FC1338 interrupt-ack helper is entered.
fn maybe_log_kick_irq_before(
    pc: u32,
    machine: &machine::Machine,
    _last_state: &Option<KickIrqState>,
) {
    let Some(s) = read_kick_irq_state(machine) else {
        return;
    };

    let level = machine.bus.pending_interrupt_level();
    if (level == 1 || level == 3) && level > machine.cpu.imask() {
        info!(
            "kick irq take level={level} pc=0x{pc:08X} intreq=0x{:04X}({}) intena=0x{:04X}",
            s.intreq,
            intf_bit_names(s.intreq & s.intena & 0x3fff),
            s.intena,
        );
    }

    // Log FC1338 entry: this is the interrupt-ack helper that writes DFF09C.
    if pc == 0x00FC1338 {
        info!(
            "kick irq FC1338 enter intreq=0x{:04X}({}) intena=0x{:04X}",
            s.intreq,
            intf_bit_names(s.intreq),
            s.intena,
        );
    }
}

/// Called after machine.cpu.step() — logs INTREQ changes that affect the level-1/level-3 paths.
fn maybe_log_kick_irq_after(
    before_pc: u32,
    machine: &machine::Machine,
    last_state: &mut Option<KickIrqState>,
) {
    let Some(current) = read_kick_irq_state(machine) else {
        return;
    };

    let prev = match last_state {
        Some(s) => *s,
        None => {
            *last_state = Some(current);
            return;
        }
    };

    let watched = INTF_LVL1 | INTF_LVL3;
    let prev_bits = prev.intreq & watched;
    let cur_bits = current.intreq & watched;
    let intena_changed = (prev.intena ^ current.intena) & (watched | 0x4000) != 0;

    if prev_bits != cur_bits || intena_changed {
        let set_bits = cur_bits & !prev_bits;
        let clr_bits = prev_bits & !cur_bits;
        info!(
            "kick irq intreq change pc=0x{before_pc:08X} \
             intreq 0x{:04X}->0x{:04X} set=({}) clr=({}) intena=0x{:04X}",
            prev.intreq,
            current.intreq,
            intf_bit_names(set_bits),
            intf_bit_names(clr_bits),
            current.intena,
        );
    }

    *last_state = Some(current);
}

/// Logs the outer outer loop branch at FC7A9E (tst.l $8(a3)) up to `max` times.
fn maybe_log_kick_inner_entry(
    step: u64,
    pc: u32,
    machine: &machine::Machine,
    call_count: &mut u64,
    max: u64,
) {
    const INNER_ENTRY: u32 = 0x00FC7C3E;
    const RTS_BLIT: u32 = 0x00FC7CB6;
    const RTS_DONE: u32 = 0x00FC7CC4;
    // Also log the fallback branch point
    const FALLBACK_BRANCH: u32 = 0x00FC7A9E;
    const PRODUCER_ENTRY: u32 = 0x00FC7B36;

    if pc == INNER_ENTRY {
        *call_count += 1;
    }

    let interesting = matches!(pc, INNER_ENTRY | RTS_BLIT | RTS_DONE | FALLBACK_BRANCH | PRODUCER_ENTRY);
    if !interesting || *call_count > max {
        return;
    }

    let a6 = machine.cpu.a[6];
    let a1 = machine.cpu.a[1];
    let a2 = machine.cpu.a[2];
    let a3 = machine.cpu.a[3];

    match pc {
        FALLBACK_BRANCH => {
            let a3_8 = machine.bus.read_long(a3.wrapping_add(8)).unwrap_or(0xDEAD);
            let a3_c = machine.bus.read_long(a3.wrapping_add(12)).unwrap_or(0xDEAD);
            info!(
                "outer_branch step={step} a3=0x{a3:08X} a3[8]=0x{a3_8:08X} a3[C]=0x{a3_c:08X} a6=0x{a6:08X}"
            );
        }
        PRODUCER_ENTRY => {
            let count_src = machine.bus.read_byte(a2.wrapping_add(5)).unwrap_or(0xFF);
            info!(
                "producer step={step} a2=0x{a2:08X} count_src=0x{count_src:02X} a6=0x{a6:08X}"
            );
        }
        INNER_ENTRY => {
            let byte0 = machine.bus.read_byte(a1).unwrap_or(0xFF);
            let count = machine.bus.read_byte(a1.wrapping_add(1)).unwrap_or(0xFF);
            let list_ptr = machine.bus.read_long(a1.wrapping_add(12)).unwrap_or(0);
            let shift_mask = machine.bus.read_word(a1.wrapping_add(16)).unwrap_or(0);
            info!(
                "inner_entry #{call_count} step={step} a1=0x{a1:08X} byte0=0x{byte0:02X} count=0x{count:02X} list_ptr=0x{list_ptr:08X} shift_mask=0x{shift_mask:04X}"
            );
        }
        RTS_BLIT => {
            let count = machine.bus.read_byte(a1.wrapping_add(1)).unwrap_or(0xFF);
            let list_ptr = machine.bus.read_long(a1.wrapping_add(12)).unwrap_or(0);
            info!(
                "inner_rts_blit #{call_count} step={step} a1=0x{a1:08X} count=0x{count:02X} list_ptr=0x{list_ptr:08X}"
            );
        }
        RTS_DONE => {
            let count = machine.bus.read_byte(a1.wrapping_add(1)).unwrap_or(0xFF);
            info!(
                "inner_rts_done #{call_count} step={step} a1=0x{a1:08X} count=0x{count:02X}"
            );
        }
        _ => {}
    }
}

fn dump_memory_ranges<B: m68k_emulator::bus::Bus>(bus: &B, ranges: &[WatchRange]) {
    for range in ranges {
        info!("Memory dump 0x{:08X}:0x{:08X}", range.start, range.end);
        let mut addr = range.start;
        while addr <= range.end {
            let line_end = range.end.min(addr.saturating_add(15));
            let mut bytes = Vec::new();
            let mut ascii = String::new();
            let mut cur = addr;
            while cur <= line_end {
                let byte = bus.read_byte(cur).unwrap_or(0xFF);
                bytes.push(format!("{byte:02X}"));
                ascii.push(if byte.is_ascii_graphic() || byte == b' ' {
                    byte as char
                } else {
                    '.'
                });
                cur = cur.saturating_add(1);
            }
            info!("  {:08X}: {:<47} {}", addr, bytes.join(" "), ascii);
            if line_end == u32::MAX {
                break;
            }
            addr = line_end.saturating_add(1);
        }
    }
}

fn read_bus_word<B: m68k_emulator::bus::Bus>(bus: &B, addr: u32) -> Option<u16> {
    bus.read_word(addr).ok()
}

fn read_bus_long<B: m68k_emulator::bus::Bus>(bus: &B, addr: u32) -> Option<u32> {
    bus.read_long(addr).ok()
}

fn log_bitplane_sample<B: m68k_emulator::bus::Bus>(bus: &B, label: &str, ptr: u32) {
    if ptr == 0 {
        info!("{label}=0x000000");
        return;
    }

    log_word_sample(bus, label, ptr & !1);
}

fn log_word_sample<B: m68k_emulator::bus::Bus>(bus: &B, label: &str, base: u32) {
    let base = base & !1;
    let mut words = Vec::new();
    for i in 0..8u32 {
        let addr = base.wrapping_add(i * 2);
        match bus.read_word(addr) {
            Ok(word) => words.push(format!("{word:04X}")),
            Err(_) => {
                words.push("????".to_string());
                break;
            }
        }
    }

    info!("{label}=0x{base:06X} [{}]", words.join(" "));
}

fn maybe_log_kick_screen_state(machine_step: u64, pc: u32, machine: &mut machine::Machine) -> bool {
    const DISK_LOOP_PC: u32 = 0x00FD4242;
    if pc != DISK_LOOP_PC {
        return false;
    }

    let dmaconr = read_bus_word(&machine.bus, 0x00DF_F002).unwrap_or(0xFFFF);
    let intenar = read_bus_word(&machine.bus, 0x00DF_F01C).unwrap_or(0xFFFF);
    let intreqr = read_bus_word(&machine.bus, 0x00DF_F01E).unwrap_or(0xFFFF);
    let bplcon0 = read_bus_word(&machine.bus, 0x00DF_F100).unwrap_or(0xFFFF);
    let bplcon1 = read_bus_word(&machine.bus, 0x00DF_F102).unwrap_or(0xFFFF);
    let bplcon2 = read_bus_word(&machine.bus, 0x00DF_F104).unwrap_or(0xFFFF);
    let diwstrt = read_bus_word(&machine.bus, 0x00DF_F08E).unwrap_or(0xFFFF);
    let diwstop = read_bus_word(&machine.bus, 0x00DF_F090).unwrap_or(0xFFFF);
    let ddfstrt = read_bus_word(&machine.bus, 0x00DF_F092).unwrap_or(0xFFFF);
    let ddfstop = read_bus_word(&machine.bus, 0x00DF_F094).unwrap_or(0xFFFF);
    let color0 = read_bus_word(&machine.bus, 0x00DF_F180).unwrap_or(0xFFFF);
    let color1 = read_bus_word(&machine.bus, 0x00DF_F182).unwrap_or(0xFFFF);
    let color2 = read_bus_word(&machine.bus, 0x00DF_F184).unwrap_or(0xFFFF);
    let color3 = read_bus_word(&machine.bus, 0x00DF_F186).unwrap_or(0xFFFF);
    let cop1lc = read_bus_long(&machine.bus, 0x00DF_F080).unwrap_or(0);
    let cop2lc = read_bus_long(&machine.bus, 0x00DF_F084).unwrap_or(0);
    let bpl1pt = read_bus_long(&machine.bus, 0x00DF_F0E0).unwrap_or(0);
    let bpl2pt = read_bus_long(&machine.bus, 0x00DF_F0E4).unwrap_or(0);
    let bpl3pt = read_bus_long(&machine.bus, 0x00DF_F0E8).unwrap_or(0);

    info!(
        "kick screen state step={machine_step} pc=0x{pc:08X} cycles={} dmaconr=0x{dmaconr:04X} intenar=0x{intenar:04X} intreqr=0x{intreqr:04X} bplcon0=0x{bplcon0:04X} bplcon1=0x{bplcon1:04X} bplcon2=0x{bplcon2:04X} diw=0x{diwstrt:04X}-0x{diwstop:04X} ddf=0x{ddfstrt:04X}-0x{ddfstop:04X} color0=0x{color0:04X} color1=0x{color1:04X} color2=0x{color2:04X} color3=0x{color3:04X}",
        machine.cpu.cycles
    );
    log_bitplane_sample(&machine.bus, "bpl1", bpl1pt);
    log_bitplane_sample(&machine.bus, "bpl2", bpl2pt);
    log_bitplane_sample(&machine.bus, "bpl3", bpl3pt);
    info!("kick copper ptrs cop1=0x{cop1lc:06X} cop2=0x{cop2lc:06X}");
    log_word_sample(&machine.bus, "cop1", cop1lc);
    log_word_sample(&machine.bus, "cop2", cop2lc);
    if let MachineBus::Amiga500(amiga) = &mut machine.bus {
        let (custom, chip_ram) = (&mut amiga.custom, &amiga.chip_ram);
        custom.refresh_effective_render_state_for_debug(chip_ram);
        if let Some(state) = custom.last_effective_render_state() {
            info!(
                "kick effective render state dmacon=0x{:04X} bplcon0=0x{:04X} bplcon1=0x{:04X} diw=0x{:04X}-0x{:04X} ddf=0x{:04X}-0x{:04X} color0=0x{:04X} color1=0x{:04X} color2=0x{:04X} color3=0x{:04X} bpl1=0x{:06X} bpl2=0x{:06X} bpl3=0x{:06X}",
                state.dmacon,
                state.bplcon0,
                state.bplcon1,
                state.diwstrt,
                state.diwstop,
                state.ddfstrt,
                state.ddfstop,
                state.color0,
                state.color1,
                state.color2,
                state.color3,
                state.bpl1pt,
                state.bpl2pt,
                state.bpl3pt,
            );
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::parse_watch_range;
    use super::{changed_byte_offsets, changed_desc_offsets, KickDescSnapshot, KICK_DESC_LEN};

    #[test]
    fn parse_watch_range_accepts_hex_bounds() {
        let range = parse_watch_range("0x1000:0x10FF").unwrap();
        assert_eq!(range.start, 0x1000);
        assert_eq!(range.end, 0x10FF);
    }

    #[test]
    fn parse_watch_range_rejects_descending_bounds() {
        let err = parse_watch_range("0x10FF:0x1000").unwrap_err();
        assert!(err.contains("greater than end"));
    }

    #[test]
    fn changed_desc_offsets_reports_only_modified_bytes() {
        let mut before = KickDescSnapshot {
            bytes: [0; KICK_DESC_LEN],
        };
        let mut after = before.clone();
        before.bytes[1] = 0x11;
        after.bytes[2] = 0x22;
        after.bytes[5] = 0x55;

        let changed = changed_desc_offsets(&before, &after);
        assert_eq!(changed, vec![1, 2, 5]);
    }

    #[test]
    fn changed_byte_offsets_reports_only_modified_indices() {
        let before = [0x10u8, 0x20, 0x30, 0x40];
        let after = [0x10u8, 0x99, 0x30, 0x55];
        let changed = changed_byte_offsets(&before, &after);
        assert_eq!(changed, vec![1, 3]);
    }
}
