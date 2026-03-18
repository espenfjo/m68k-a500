pub mod amiga500;
pub mod fantasy;

use std::{
    io::{self, BufRead as _},
    sync::mpsc::{self, Receiver},
    thread,
};

use crate::{
    Cpu68000,
    bus::{Bus, BusError},
    devices::uart::Uart,
    machine::{amiga500::bus::AmigaBus as Amiga500Bus, fantasy::system_bus::SystemBus},
    memory::Ram,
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
}

pub type Machine = Emulator<MachineBus>;

pub fn spawn_stdin_thread() -> Receiver<u8> {
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || {
        let stdin = io::stdin();
        let mut locked = stdin.lock();

        let mut line = String::new();
        loop {
            line.clear();

            match locked.read_line(&mut line) {
                Ok(0) => break, // EOF
                Ok(_) => {
                    for b in line.bytes() {
                        if b == 0x0a {
                            if tx.send(0x0d).is_err() {
                                return;
                            }
                        } else if tx.send(b).is_err() {
                            return;
                        }
                    }
                }
                Err(_) => break,
            }
        }
    });

    rx
}

pub fn build(
    rom: Vec<u8>,
    kind: MachineKind,
    ram_size: usize,
    load_addr: u32,
    mirror_to_stdout: bool,
) -> Result<Emulator<MachineBus>, String> {
    let cpu = Cpu68000::new();
    let bus = match kind {
        MachineKind::Fantasy => {
            let ram = Ram::new(ram_size);
            let uart = Uart::new();
            let mut system_bus = SystemBus { ram, uart };

            system_bus
                .load(load_addr, &rom)
                .map_err(|e| format!("failed to load ROM at 0x{:08X}: {e}", load_addr))?;
            MachineBus::Fantasy(system_bus)
        }

        MachineKind::Amiga500 => {
            let rx = spawn_stdin_thread();
            let chip_ram_size = 512 * 1024;
            let amiga_bus = Amiga500Bus::new(chip_ram_size, rom, Some(rx), mirror_to_stdout)
                .map_err(|e| format!("Failed to load kick rom: {e}"))?;
            MachineBus::Amiga500(amiga_bus)
        }
    };
    let mut emu = Emulator { cpu, bus };
    emu.cpu
        .reset(&mut emu.bus)
        .map_err(|e| format!("reset failed: {e}"))?;
    Ok(emu)
}
