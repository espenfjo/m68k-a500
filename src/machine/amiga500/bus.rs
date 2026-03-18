use std::sync::mpsc::Receiver;

use tracing::info;

use crate::{
    bus::{Bus, BusError},
    machine::amiga500::devices::{
        cia::{Cia, CiaError},
        custom::Custom,
        paula::SerialDevice,
    },
    memory::Ram,
};

pub struct AmigaBus {
    pub chip_ram: Ram,
    pub kick_rom: Vec<u8>,
    pub overlay: bool,
    pub ciaa: Cia,
    pub ciab: Cia,
    pub custom: Custom,
}

enum Region {
    KickRomLowMirror,
    OverlayHidden,
    ChipRam,
    ChipRamAbsent,
    ExtendedRomAbsent,
    KickRomHigh,
    Custom,
    CustomMirror,
    CiaA,
    CiaB,
    Unmapped,
}

impl AmigaBus {
    fn ciaa_port_a_overlay(&self) -> Result<bool, CiaError> {
        let pra0 = self.ciaa.read_reg(0)? & 1 != 0;
        let ddra0 = self.ciaa.read_reg(2)? & 1 != 0;

        if ddra0 { Ok(pra0) } else { Ok(self.overlay) }
    }
    pub fn new(
        chip_ram_size: usize,
        kick_rom: Vec<u8>,
        rx: Option<Receiver<u8>>,
        mirror_to_stdout: bool,
    ) -> Result<Self, BusError> {
        if kick_rom.is_empty() {
            return Err(BusError::LoadError { addr: 0, size: 0 });
        }
        let serialdevice = SerialDevice::new(mirror_to_stdout, rx);
        let mut amiga = Self {
            chip_ram: Ram::new(chip_ram_size),
            kick_rom,
            overlay: true,
            ciaa: Cia::default(),
            ciab: Cia::default(),
            custom: Custom::new(serialdevice),
        };

        Ok(amiga)
    }

    fn reset_machine_state(&mut self) {
        // External reset restores the Amiga's low-memory ROM overlay and
        // resets device state, but it does not clear RAM.
        self.overlay = true;
        self.ciaa = Cia::default();
        self.ciab = Cia::default();
        self.custom.warm_reset();
    }

    #[inline(always)]
    fn rom_base(&self) -> u32 {
        0x0100_0000u32 - self.kick_rom.len() as u32
    }

    #[inline(always)]
    fn span_in(addr: u32, size: u32, start: u32, end: u32) -> bool {
        let last = match addr.checked_add(size.saturating_sub(1)) {
            Some(v) => v,
            None => return false,
        };
        addr >= start && last <= end
    }

    #[inline(always)]
    fn decode_read(&self, addr: u32, size: u32) -> Region {
        if self.overlay && Self::span_in(addr, size, 0x000000, 0x07_FFFF) {
            if Self::span_in(addr, size, 0x000000, self.kick_rom.len() as u32 - 1) {
                return Region::KickRomLowMirror;
            }
            return Region::OverlayHidden;
        }

        if Self::span_in(addr, size, 0x000000, 0x07_FFFF) {
            return Region::ChipRam;
        }

        // Plain A500 starts with 512 KiB of chip RAM. Kickstart probes the
        // next chip-RAM banks to detect later Agnus variants and extra chip
        // memory. Model that space as absent/open bus so the probe can fail
        // cleanly instead of taking a fault.
        if Self::span_in(addr, size, 0x0008_0000, 0x000F_FFFF) {
            return Region::ChipRamAbsent;
        }
        if Self::span_in(addr, size, 0x0010_0000, 0x001F_FFFF) {
            return Region::ChipRamAbsent;
        }

        let rom_base = self.rom_base();
        if Self::span_in(addr, size, rom_base, 0x00FF_FFFF) {
            return Region::KickRomHigh;
        }

        // Kickstart probes the optional extended-ROM space at 0xF00000 on
        // machines without anything populated there. Model that as a
        // deterministic open-bus style region instead of faulting immediately.
        if Self::span_in(addr, size, 0x00F00000, 0x00F7FFFF) {
            return Region::ExtendedRomAbsent;
        }

        if Self::span_in(addr, size, 0x00DFF000, 0x00DFFFFF) {
            return Region::Custom;
        }
        if Self::span_in(addr, size, 0x00C00000, 0x00D00000) {
            return Region::CustomMirror;
        }
        if Self::span_in(addr, size, 0x00BFD000, 0x00BFDFFF) {
            return Region::CiaB;
        }

        if Self::span_in(addr, size, 0x00BFE001, 0x00BFEFFF) {
            return Region::CiaA;
        }

        if Self::span_in(addr, size, 0x00E8_0000, 0x00EF_FFFF) {
            return Region::ExtendedRomAbsent;
        }

        Region::Unmapped
    }

    #[inline(always)]
    fn decode_write(&self, addr: u32, size: u32) -> Region {
        if self.overlay && Self::span_in(addr, size, 0x000000, 0x07_FFFF) {
            if Self::span_in(addr, size, 0x000000, self.kick_rom.len() as u32 - 1) {
                return Region::KickRomLowMirror;
            }
            return Region::OverlayHidden;
        }

        if Self::span_in(addr, size, 0x000000, 0x07_FFFF) {
            return Region::ChipRam;
        }

        if Self::span_in(addr, size, 0x0008_0000, 0x001F_FFFF) {
            return Region::ChipRamAbsent;
        }

        let rom_base = self.rom_base();
        if Self::span_in(addr, size, rom_base, 0x00FF_FFFF) {
            return Region::KickRomHigh;
        }

        if Self::span_in(addr, size, 0x00BFD000, 0x00BFDFFF) {
            return Region::CiaB;
        }

        if Self::span_in(addr, size, 0x00BFE001, 0x00BFEFFF) {
            return Region::CiaA;
        }
        if Self::span_in(addr, size, 0x00C00000, 0x00D00000) {
            return Region::CustomMirror;
        }
        if Self::span_in(addr, size, 0x00DFF000, 0x00DFFFFF) {
            return Region::Custom;
        }
        if Self::span_in(addr, size, 0x00F00000, 0x00F7FFFF) {
            return Region::ExtendedRomAbsent;
        }

        Region::Unmapped
    }
}

impl Bus for AmigaBus {
    fn read_byte(&self, addr: u32) -> Result<u8, BusError> {
        match self.decode_read(addr, 1) {
            Region::OverlayHidden => Err(BusError::OverlayHiddenRead { addr, size: 1 }),
            Region::KickRomLowMirror => {
                let idx = addr as usize;
                Ok(self.kick_rom[idx])
            }
            Region::ChipRam => self.chip_ram.read_byte(addr),
            Region::ChipRamAbsent => Ok(0xFF),
            Region::ExtendedRomAbsent => Ok(0xFF),
            Region::KickRomHigh => {
                let idx = (addr - self.rom_base()) as usize;
                Ok(self.kick_rom[idx])
            }
            Region::Custom => Err(BusError::UnimplementedMmioRead {
                region: "custom",
                addr,
                size: 1,
            }),
            Region::CustomMirror => Err(BusError::UnimplementedMmioRead {
                region: "custommirror",
                addr,
                size: 1,
            }),

            Region::CiaA => {
                if addr & 0xff != 0x1 {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                let reg = Cia::decode_register(addr);
                if reg > 0xF {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                Ok(self.ciaa.read_reg(reg)?)
            }
            Region::CiaB => {
                if addr & 0xff != 0x0 {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                let reg = Cia::decode_register(addr);
                if reg > 0xF {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                Ok(self.ciab.read_reg(reg)?)
            }

            Region::Unmapped => Err(BusError::UnmappedRead { addr, size: 1 }),
        }
    }

    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        match self.decode_write(addr, 1) {
            Region::OverlayHidden => Err(BusError::OverlayHiddenWrite {
                addr,
                size: 1,
                value: value as u32,
            }),

            Region::ChipRam => self.chip_ram.write_byte(addr, value),
            Region::ChipRamAbsent => Ok(()),

            Region::ExtendedRomAbsent => Err(BusError::UnmappedWrite {
                addr,
                size: 1,
                value: value as u32,
            }),

            Region::KickRomLowMirror | Region::KickRomHigh => Err(BusError::RomWrite {
                addr,
                size: 1,
                value: value as u32,
            }),

            Region::Custom => Err(BusError::UnimplementedMmioWrite {
                region: "custom",
                addr,
                size: 1,
                value: value as u32,
            }),
            Region::CustomMirror => Err(BusError::UnimplementedMmioWrite {
                region: "custommirror",
                addr,
                size: 1,
                value: value as u32,
            }),
            Region::CiaA => {
                if addr & 0xff != 0x1 {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                let reg = Cia::decode_register(addr);
                if reg > 0xF {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                self.ciaa.write_reg(reg, value)?;
                if reg == 0x0 || reg == 0x2 {
                    let old_overlay = self.overlay;
                    self.overlay = self.ciaa_port_a_overlay()?;
                    if old_overlay != self.overlay {
                        info!("Updated overlay to: {} reg: {}", self.overlay, reg);
                    }
                }
                Ok(())
            }
            Region::CiaB => {
                if addr & 0xff != 0x0 {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                let reg = Cia::decode_register(addr);
                if reg > 0xF {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                Ok(self.ciab.write_reg(reg, value)?)
            }

            Region::Unmapped => Err(BusError::UnmappedWrite {
                addr,
                size: 1,
                value: value as u32,
            }),
        }
    }

    fn read_word(&self, addr: u32) -> Result<u16, BusError> {
        match self.decode_read(addr, 2) {
            Region::OverlayHidden => Err(BusError::OverlayHiddenRead { addr, size: 2 }),

            Region::KickRomLowMirror => {
                let idx = addr as usize;
                Ok(u16::from_be_bytes([
                    self.kick_rom[idx],
                    self.kick_rom[idx + 1],
                ]))
            }
            Region::ChipRam => self.chip_ram.read_word(addr),
            Region::ChipRamAbsent => Ok(0xFFFF),
            Region::ExtendedRomAbsent => Ok(0xFFFF),
            Region::KickRomHigh => {
                let idx = (addr - self.rom_base()) as usize;
                Ok(u16::from_be_bytes([
                    self.kick_rom[idx],
                    self.kick_rom[idx + 1],
                ]))
            }
            Region::Custom | Region::CustomMirror => self.custom.read_word(addr),
            Region::CiaA => Err(BusError::UnimplementedMmioRead {
                region: "ciaa",
                addr,
                size: 2,
            }),
            Region::CiaB => Err(BusError::UnimplementedMmioRead {
                region: "ciab",
                addr,
                size: 2,
            }),
            Region::Unmapped => Err(BusError::UnmappedRead { addr, size: 2 }),
        }
    }

    fn write_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        match self.decode_write(addr, 2) {
            Region::OverlayHidden => Err(BusError::OverlayHiddenWrite {
                addr,
                size: 2,
                value: value as u32,
            }),

            Region::ChipRam => self.chip_ram.write_word(addr, value),
            Region::ChipRamAbsent => Ok(()),

            Region::ExtendedRomAbsent => Err(BusError::UnmappedWrite {
                addr,
                size: 2,
                value: value as u32,
            }),

            Region::KickRomLowMirror | Region::KickRomHigh => Err(BusError::RomWrite {
                addr,
                size: 2,
                value: value as u32,
            }),

            Region::Custom | Region::CustomMirror => self.custom.write_word(addr, value),

            Region::CiaA => Err(BusError::UnimplementedMmioWrite {
                region: "ciaa",
                addr,
                size: 2,
                value: value as u32,
            }),

            Region::CiaB => Err(BusError::UnimplementedMmioWrite {
                region: "ciab",
                addr,
                size: 2,
                value: value as u32,
            }),

            Region::Unmapped => Err(BusError::UnmappedWrite {
                addr,
                size: 2,
                value: value as u32,
            }),
        }
    }

    fn read_long(&self, addr: u32) -> Result<u32, BusError> {
        match self.decode_read(addr, 4) {
            Region::OverlayHidden => Err(BusError::OverlayHiddenRead { addr, size: 4 }),

            Region::KickRomLowMirror => {
                let idx = addr as usize;
                Ok(u32::from_be_bytes([
                    self.kick_rom[idx],
                    self.kick_rom[idx + 1],
                    self.kick_rom[idx + 2],
                    self.kick_rom[idx + 3],
                ]))
            }
            Region::ChipRam => self.chip_ram.read_long(addr),
            Region::ChipRamAbsent => Ok(0xFFFF_FFFF),
            Region::ExtendedRomAbsent => Ok(0xFFFF_FFFF),
            Region::KickRomHigh => {
                let idx = (addr - self.rom_base()) as usize;
                Ok(u32::from_be_bytes([
                    self.kick_rom[idx],
                    self.kick_rom[idx + 1],
                    self.kick_rom[idx + 2],
                    self.kick_rom[idx + 3],
                ]))
            }

            Region::Custom | Region::CustomMirror => self.custom.read_long(addr),
            Region::CiaA => Err(BusError::UnimplementedMmioRead {
                region: "ciaa",
                addr,
                size: 4,
            }),
            Region::CiaB => Err(BusError::UnimplementedMmioRead {
                region: "ciab",
                addr,
                size: 4,
            }),
            Region::Unmapped => Err(BusError::UnmappedRead { addr, size: 4 }),
        }
    }

    fn write_long(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
        match self.decode_write(addr, 4) {
            Region::OverlayHidden => Err(BusError::OverlayHiddenWrite {
                addr,
                size: 4,
                value,
            }),

            Region::ChipRam => self.chip_ram.write_long(addr, value),
            Region::ChipRamAbsent => Ok(()),

            Region::ExtendedRomAbsent => Err(BusError::UnmappedWrite {
                addr,
                size: 4,
                value,
            }),

            Region::KickRomLowMirror | Region::KickRomHigh => Err(BusError::RomWrite {
                addr,
                size: 4,
                value,
            }),

            Region::Custom | Region::CustomMirror => self.custom.write_long(addr, value),

            Region::CiaA => Err(BusError::UnimplementedMmioWrite {
                region: "ciaa",
                addr,
                size: 4,
                value,
            }),

            Region::CiaB => Err(BusError::UnimplementedMmioWrite {
                region: "ciab",
                addr,
                size: 4,
                value,
            }),

            Region::Unmapped => Err(BusError::UnmappedWrite {
                addr,
                size: 4,
                value,
            }),
        }
    }

    fn reset_devices(&mut self) -> Result<(), BusError> {
        self.reset_machine_state();
        Ok(())
    }

    fn poll_host_io(&mut self) {
        self.custom.serialdevice.poll_host_device();
    }
}
