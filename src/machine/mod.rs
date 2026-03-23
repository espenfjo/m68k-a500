pub mod amiga500;
pub mod fantasy;

use std::{
    io::{self, Read as _},
    sync::mpsc::{self, Receiver},
    thread,
};

#[cfg(unix)]
use std::os::fd::AsRawFd;

use crate::{
    Cpu68000,
    bus::{Bus, BusError},
    devices::uart::Uart,
    machine::{amiga500::bus::AmigaBus as Amiga500Bus, fantasy::system_bus::SystemBus},
    memory::{Ram, WatchRange},
};

#[derive(clap::ValueEnum, Clone, Debug)]
pub enum MachineKind {
    Fantasy,
    Amiga500,
}

pub enum MachineBus {
    Fantasy(SystemBus),
    Amiga500(Amiga500Bus),
}

pub struct Emulator<B: Bus> {
    pub cpu: Cpu68000,
    pub bus: B,
}

impl Bus for MachineBus {
    fn read_byte(&self, addr: u32) -> Result<u8, BusError> {
        match self {
            MachineBus::Fantasy(system_bus) => system_bus.read_byte(addr),
            MachineBus::Amiga500(amiga_bus) => amiga_bus.read_byte(addr),
        }
    }

    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        match self {
            MachineBus::Fantasy(system_bus) => system_bus.write_byte(addr, value),
            MachineBus::Amiga500(amiga_bus) => amiga_bus.write_byte(addr, value),
        }
    }

    fn read_word(&self, addr: u32) -> Result<u16, BusError> {
        match self {
            MachineBus::Fantasy(bus) => bus.read_word(addr),
            MachineBus::Amiga500(bus) => bus.read_word(addr),
        }
    }

    fn write_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        match self {
            MachineBus::Fantasy(bus) => bus.write_word(addr, value),
            MachineBus::Amiga500(bus) => bus.write_word(addr, value),
        }
    }

    fn read_long(&self, addr: u32) -> Result<u32, BusError> {
        match self {
            MachineBus::Fantasy(bus) => bus.read_long(addr),
            MachineBus::Amiga500(bus) => bus.read_long(addr),
        }
    }

    fn write_long(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
        match self {
            MachineBus::Fantasy(bus) => bus.write_long(addr, value),
            MachineBus::Amiga500(bus) => bus.write_long(addr, value),
        }
    }

    fn reset_devices(&mut self) -> Result<(), BusError> {
        match self {
            MachineBus::Fantasy(bus) => bus.reset_devices(),
            MachineBus::Amiga500(bus) => bus.reset_devices(),
        }
    }

    fn poll_host_io(&mut self) {
        match self {
            MachineBus::Fantasy(bus) => bus.poll_host_io(),
            MachineBus::Amiga500(bus) => bus.poll_host_io(),
        }
    }

    fn advance_cycles(&mut self, delta_cycles: u64) {
        match self {
            MachineBus::Fantasy(bus) => bus.advance_cycles(delta_cycles),
            MachineBus::Amiga500(bus) => bus.advance_cycles(delta_cycles),
        }
    }

    fn pending_interrupt_level(&self) -> u8 {
        match self {
            MachineBus::Fantasy(bus) => bus.pending_interrupt_level(),
            MachineBus::Amiga500(bus) => bus.pending_interrupt_level(),
        }
    }

    fn acknowledge_interrupt(&mut self, level: u8) {
        match self {
            MachineBus::Fantasy(bus) => bus.acknowledge_interrupt(level),
            MachineBus::Amiga500(bus) => bus.acknowledge_interrupt(level),
        }
    }
}

pub type Machine = Emulator<MachineBus>;

fn normalize_amiga_rom(mut rom: Vec<u8>) -> Vec<u8> {
    const SUPPORTED_ROM_SIZES: [usize; 3] = [0x40000, 0x80000, 0x100000];
    const MAX_TRAILER_BYTES: usize = 0x100;

    if SUPPORTED_ROM_SIZES.contains(&rom.len()) {
        return rom;
    }

    if let Some(&target_size) = SUPPORTED_ROM_SIZES
        .iter()
        .find(|&&size| rom.len() > size && (rom.len() - size) <= MAX_TRAILER_BYTES)
    {
        rom.truncate(target_size);
    }

    rom
}

pub fn spawn_stdin_thread() -> Receiver<u8> {
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || {
        let stdin = io::stdin();
        #[cfg(unix)]
        let _raw_mode = RawStdinMode::enable(stdin.as_raw_fd());
        let mut locked = stdin.lock();

        let mut byte = [0u8; 1];
        loop {
            match locked.read(&mut byte) {
                Ok(0) => break,
                Ok(_) => {
                    let b = if byte[0] == 0x0a { 0x0d } else { byte[0] };
                    if tx.send(b).is_err() {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
    });

    rx
}

#[cfg(unix)]
struct RawStdinMode {
    fd: std::os::fd::RawFd,
    original: libc::termios,
    active: bool,
}

#[cfg(unix)]
impl RawStdinMode {
    fn enable(fd: std::os::fd::RawFd) -> Option<Self> {
        unsafe {
            let mut termios = std::mem::zeroed::<libc::termios>();
            if libc::tcgetattr(fd, &mut termios) != 0 {
                return None;
            }

            let original = termios;
            termios.c_lflag &= !(libc::ICANON | libc::ECHO);
            termios.c_cc[libc::VMIN] = 1;
            termios.c_cc[libc::VTIME] = 0;

            if libc::tcsetattr(fd, libc::TCSANOW, &termios) != 0 {
                return None;
            }

            Some(Self {
                fd,
                original,
                active: true,
            })
        }
    }
}

#[cfg(unix)]
impl Drop for RawStdinMode {
    fn drop(&mut self) {
        if self.active {
            unsafe {
                let _ = libc::tcsetattr(self.fd, libc::TCSANOW, &self.original);
            }
        }
    }
}

pub fn build(
    rom: Vec<u8>,
    kind: MachineKind,
    ram_size: usize,
    load_addr: u32,
    mirror_to_stdout: bool,
    video: bool,
    watch_read: Vec<WatchRange>,
    watch_write: Vec<WatchRange>,
    serial_keyboard: bool,
) -> Result<Emulator<MachineBus>, String> {
    let cpu = Cpu68000::new();
    let bus = match kind {
        MachineKind::Fantasy => {
            let mut ram = Ram::new(ram_size);
            ram.set_watch_read_ranges(watch_read.clone());
            ram.set_watch_write_ranges(watch_write.clone());
            let uart = Uart::new();
            let mut system_bus = SystemBus { ram, uart };

            system_bus
                .load(load_addr, &rom)
                .map_err(|e| format!("failed to load ROM at 0x{:08X}: {e}", load_addr))?;
            MachineBus::Fantasy(system_bus)
        }

        MachineKind::Amiga500 => {
            let rom = normalize_amiga_rom(rom);
            let rx = spawn_stdin_thread();
            let chip_ram_size = 512 * 1024;
            let video_size = if video { 640 * 256 } else { 0 };
            let mut amiga_bus = Amiga500Bus::new(
                chip_ram_size,
                rom,
                Some(rx),
                mirror_to_stdout,
                video_size,
                serial_keyboard,
            )
            .map_err(|e| format!("Failed to load kick rom: {e}"))?;
            amiga_bus.chip_ram.set_watch_read_ranges(watch_read);
            amiga_bus.chip_ram.set_watch_write_ranges(watch_write);
            MachineBus::Amiga500(amiga_bus)
        }
    };
    let mut emu = Emulator { cpu, bus };
    emu.cpu
        .reset(&mut emu.bus)
        .map_err(|e| format!("reset failed: {e}"))?;
    Ok(emu)
}

#[cfg(test)]
mod tests {
    use crate::bus::Bus as _;

    use super::MachineBus;
    use super::normalize_amiga_rom;
    use crate::machine::amiga500::bus::AmigaBus;

    #[test]
    fn normalize_amiga_rom_keeps_supported_sizes() {
        for &size in &[0x40000usize, 0x80000, 0x100000] {
            let rom = vec![0xAA; size];
            let normalized = normalize_amiga_rom(rom.clone());
            assert_eq!(normalized.len(), size);
            assert_eq!(normalized, rom);
        }
    }

    #[test]
    fn normalize_amiga_rom_trims_small_trailer() {
        let mut rom = vec![0x55; 0x80000];
        rom.extend(0u8..=0x17);

        let normalized = normalize_amiga_rom(rom);

        assert_eq!(normalized.len(), 0x80000);
        assert!(normalized.iter().all(|&byte| byte == 0x55));
    }

    #[test]
    fn normalize_amiga_rom_keeps_large_nonstandard_images() {
        let rom = vec![0x33; 0x80000 + 0x200];
        let normalized = normalize_amiga_rom(rom.clone());
        assert_eq!(normalized.len(), rom.len());
        assert_eq!(normalized, rom);
    }

    #[test]
    fn machine_bus_forwards_interrupt_queries_for_amiga() {
        let kick_rom = vec![0; 0x40000];
        let amiga = AmigaBus::new(512 * 1024, kick_rom, None, false, 0, true).unwrap();
        let mut bus = MachineBus::Amiga500(amiga);

        bus.write_word(0x00DFF09A, 0xC020).unwrap();
        bus.advance_cycles(312 * 227 * 2);

        assert_eq!(bus.pending_interrupt_level(), 3);

        bus.acknowledge_interrupt(3);
        assert_eq!(bus.pending_interrupt_level(), 3);
    }
}
