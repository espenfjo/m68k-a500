use std::sync::mpsc::Receiver;

use tracing::{debug, info, warn};

use crate::{
    bus::{Bus, BusError},
    machine::amiga500::devices::{
        cia::{Cia, CiaError},
        custom::Custom,
        disk::DiskController,
        keyboard::Keyboard,
        paula::SerialDevice,
        video::FrameBuffer,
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
    pub video: Option<FrameBuffer>,
    pub floppy: DiskController,
    pub keyboard: Keyboard,
    frames_total: u64,
    scripted_inputs: Vec<(u64, u8)>,
}

enum Region {
    KickRomLowMirror,
    ChipRam,
    ChipRamAbsent,
    ExtendedRomAbsent,
    KickRomHigh,
    Custom,
    CustomMirror,
    CiaA,
    CiaB,
    Unmapped,
    FastRamAbsent,
}

impl AmigaBus {
    #[inline(always)]
    fn low_rom_mirror_byte(&self, addr: u32) -> u8 {
        self.kick_rom[(addr as usize) % self.kick_rom.len()]
    }

    fn ciaa_port_a_overlay(&self) -> Result<bool, CiaError> {
        let pra0 = self.ciaa.read_reg(0)? & 1 != 0;
        let ddra0 = self.ciaa.read_reg(2)? & 1 != 0;

        if ddra0 { Ok(pra0) } else { Ok(self.overlay) }
    }

    fn read_ciaa_byte_value(&self, reg: u8) -> Result<u8, BusError> {
        let value = self.ciaa.read_reg(reg)?;
        if reg == 0 {
            Ok(self.floppy.read_pra(value))
        } else {
            Ok(value)
        }
    }

    #[inline(always)]
    fn normalize_custom_addr(addr: u32) -> u32 {
        0x00DF_F000 | (addr & 0x0FFF)
    }

    fn read_ciab_byte_value(&self, reg: u8) -> Result<u8, BusError> {
        let value = self.ciab.read_reg(reg)?;
        if reg == 1 {
            Ok(self.floppy.read_prb(value))
        } else {
            Ok(value)
        }
    }

    fn read_ciaa_word(&self, addr: u32) -> Result<u16, BusError> {
        let reg = Cia::decode_register(addr.wrapping_add(1));
        let lo = self.read_ciaa_byte_value(reg)? as u16;
        Ok(0xFF00 | lo)
    }

    fn read_ciab_word(&self, addr: u32) -> Result<u16, BusError> {
        let reg = Cia::decode_register(addr);
        let hi = self.read_ciab_byte_value(reg)? as u16;
        Ok((hi << 8) | 0x00FF)
    }

    fn write_ciaa_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        self.write_byte(addr.wrapping_add(1), value as u8)
    }

    fn write_ciab_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        self.write_byte(addr, (value >> 8) as u8)
    }

    pub fn new(
        chip_ram_size: usize,
        kick_rom: Vec<u8>,
        rx: Option<Receiver<u8>>,
        mirror_to_stdout: bool,
        video: i32,
        serial_keyboard: bool,
    ) -> Result<Self, BusError> {
        if kick_rom.is_empty() {
            return Err(BusError::LoadError { addr: 0, size: 0 });
        }
        let (serialdevice, keyboard) = match serial_keyboard {
            true => {
                let serialdevice = SerialDevice::new(mirror_to_stdout, serial_keyboard, rx);
                let keyboard = Keyboard::new(serial_keyboard, None);
                (serialdevice, keyboard)
            }
            false => {
                let serialdevice = SerialDevice::new(mirror_to_stdout, serial_keyboard, None);
                let keyboard = Keyboard::new(serial_keyboard, rx);
                (serialdevice, keyboard)
            }
        };

        let video_device = if video > 0 {
            Some(FrameBuffer::new()?)
        } else {
            None
        };

        let mut amiga = Self {
            chip_ram: Ram::new(chip_ram_size),
            kick_rom,
            overlay: true,
            ciaa: Cia::default(),
            ciab: Cia::default(),
            custom: Custom::new(serialdevice),
            video: video_device,
            floppy: DiskController::default(),
            keyboard,
            frames_total: 0,
            scripted_inputs: Vec::new(),
        };
        amiga.ciaa.set_tod_eclock_enabled(false);
        amiga.ciab.set_tod_eclock_enabled(false);

        Ok(amiga)
    }

    /// Schedule an ASCII byte to be injected as a keyboard keystroke at the given PAL frame number.
    /// The byte is converted to an Amiga keyboard scan code and delivered via CIA-A,
    /// bypassing the serial port entirely (so it works regardless of SerialSpeed).
    pub fn add_scripted_key_input(&mut self, frame: u64, ascii_byte: u8) {
        let pos = self.scripted_inputs.partition_point(|&(f, _)| f <= frame);
        self.scripted_inputs.insert(pos, (frame, ascii_byte));
    }

    fn reset_machine_state(&mut self) {
        // External reset restores the Amiga's low-memory ROM overlay and
        // resets device state, but it does not clear RAM.
        self.overlay = true;
        self.ciaa = Cia::default();
        self.ciab = Cia::default();
        self.ciaa.set_tod_eclock_enabled(false);
        self.ciab.set_tod_eclock_enabled(false);
        self.custom.warm_reset();
        self.keyboard.reset_state();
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
    fn is_absent_upper_rom_window(&self, addr: u32, size: u32) -> bool {
        let rom_base = self.rom_base();
        rom_base > 0x00F8_0000 && Self::span_in(addr, size, 0x00F8_0000, rom_base - 1)
    }

    #[inline(always)]
    fn decode_read(&self, addr: u32, size: u32) -> Region {
        if self.overlay && Self::span_in(addr, size, 0x00_0000, 0x07_FFFF) {
            return Region::KickRomLowMirror;
        }

        if Self::span_in(addr, size, 0x00_0000, 0x07_FFFF) {
            return Region::ChipRam;
        }

        // Plain A500 starts with 512 KiB of chip RAM. Kickstart probes the
        // next chip-RAM bank at 0x0008_0000 to detect later Agnus variants
        // and extra chip memory. Model that window as absent/open bus so the
        // probe can fail cleanly instead of taking a fault.
        if Self::span_in(addr, size, 0x0008_0000, 0x000F_FFFF) {
            return Region::ChipRamAbsent;
        }
        // The CPU can still encounter 24-bit-wrapped chip-RAM pointers in the
        // 0x0010_0000 window while Kickstart is building late blit descriptor
        // lists. Alias that range back onto low chip RAM instead of treating
        // it as absent, or the list cursor collapses to zero on dereference.
        if Self::span_in(addr, size, 0x0010_0000, 0x001F_FFFF) {
            return Region::ChipRam;
        }
        if Self::span_in(addr, size, 0x0020_0000, 0x005F_FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0x0060_0000, 0x009F_FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0x00A0_0000, 0x00BE_FFFF) {
            return Region::ExtendedRomAbsent;
        }
        if Self::span_in(addr, size, 0x00BF_D000, 0x00BF_DFFF) {
            return Region::CiaB;
        }
        if Self::span_in(addr, size, 0x00BF_E000, 0x00BF_EFFF) {
            return Region::CiaA;
        }
        // The plain A500 does not mirror low chip RAM into the high
        // expansion space. Treat the slow/expansion window as absent/open bus
        // unless a separate board model is added later.
        if Self::span_in(addr, size, 0x00C0_0000, 0x00D7_FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0x00DA_0000, 0x00DB_FFFF) {
            return Region::CustomMirror;
        }
        if Self::span_in(addr, size, 0x00DF_0000, 0x00DF_EFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0x00DF_F000, 0x00DF_FFFF) {
            return Region::Custom;
        }

        if Self::span_in(addr, size, 0x00E8_0000, 0x00EF_FFFF) {
            return Region::ExtendedRomAbsent;
        }
        if Self::span_in(addr, size, 0x00F0_0000, 0x00F7_FFFF) {
            return Region::ExtendedRomAbsent;
        }
        if self.is_absent_upper_rom_window(addr, size) {
            return Region::ExtendedRomAbsent;
        }
        if Self::span_in(addr, size, 0xA00000, 0xAFFFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xB00000, 0xBEFFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xBF0000, 0xBFCFFF) {
            return Region::FastRamAbsent;
        }

        if Self::span_in(addr, size, 0xBFF000, 0xBFFFFF) {
            return Region::FastRamAbsent;
        }

        if Self::span_in(addr, size, 0xD80000, 0xD9FFFF) {
            return Region::FastRamAbsent;
        }

        if Self::span_in(addr, size, 0xDC0000, 0xDEFFFF) {
            return Region::FastRamAbsent;
        }

        if Self::span_in(addr, size, 0xE00000, 0xE7FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xE80000, 0xE8FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xEC0000, 0xECFFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xEE0000, 0xEEFFFF) {
            return Region::FastRamAbsent;
        }
        let rom_base = self.rom_base();
        if Self::span_in(addr, size, rom_base, 0x00FF_FFFF) {
            return Region::KickRomHigh;
        }

        Region::Unmapped
    }

    #[inline(always)]
    fn decode_write(&self, addr: u32, size: u32) -> Region {
        let rom_base = self.rom_base();

        if self.overlay && Self::span_in(addr, size, 0x00_0000, 0x07_FFFF) {
            return Region::KickRomLowMirror;
        }
        if Self::span_in(addr, size, 0x0000_0000, 0x0007_FFFF) {
            return Region::ChipRam;
        }

        if Self::span_in(addr, size, 0x0008_0000, 0x000F_FFFF) {
            return Region::ChipRamAbsent;
        }
        if Self::span_in(addr, size, 0x0010_0000, 0x001F_FFFF) {
            return Region::ChipRam;
        }
        if Self::span_in(addr, size, 0x0020_0000, 0x005F_FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0x0060_0000, 0x009F_FFFF) {
            return Region::FastRamAbsent;
        }

        if Self::span_in(addr, size, 0x00BF_D000, 0x00BF_DFFF) {
            return Region::CiaB;
        }
        if Self::span_in(addr, size, 0x00BF_E000, 0x00BF_EFFF) {
            return Region::CiaA;
        }
        if Self::span_in(addr, size, 0xA00000, 0xAFFFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xB00000, 0xBEFFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xBF0000, 0xBFCFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xBFF000, 0xBFFFFF) {
            return Region::FastRamAbsent;
        }

        if Self::span_in(addr, size, 0xD80000, 0xD9FFFF) {
            return Region::FastRamAbsent;
        }

        if Self::span_in(addr, size, 0xDC0000, 0xDEFFFF) {
            return Region::FastRamAbsent;
        }

        if Self::span_in(addr, size, 0xE00000, 0xE7FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xE80000, 0xE8FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xEC0000, 0xECFFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0xEE0000, 0xEEFFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0x00C0_0000, 0x00D7_FFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0x00DA_0000, 0x00DB_FFFF) {
            return Region::CustomMirror;
        }
        if Self::span_in(addr, size, 0x00DF_0000, 0x00DF_EFFF) {
            return Region::FastRamAbsent;
        }
        if Self::span_in(addr, size, 0x00DF_F000, 0x00DF_FFFF) {
            return Region::Custom;
        }
        if Self::span_in(addr, size, 0x00F0_0000, 0x00F7_FFFF) {
            return Region::ExtendedRomAbsent;
        }
        if self.is_absent_upper_rom_window(addr, size) {
            return Region::ExtendedRomAbsent;
        }
        if Self::span_in(addr, size, rom_base, 0x00FF_FFFF) {
            return Region::KickRomHigh;
        }
        Region::Unmapped
    }
}

impl Bus for AmigaBus {
    fn read_byte(&self, addr: u32) -> Result<u8, BusError> {
        let addr = addr & 0x00FF_FFFF;
        match self.decode_read(addr, 1) {
            Region::KickRomLowMirror => Ok(self.low_rom_mirror_byte(addr)),

            Region::ChipRam => {
                let mask = (self.chip_ram.size() - 1) as u32;
                self.chip_ram.read_byte(addr & mask)
            }
            // Missing chip RAM should behave like inert empty memory for the
            // Kickstart probe path. Returning all ones here was letting the ROM
            // build work descriptors in addresses above 0x0007_FFFF as if extra
            // chip memory existed.
            Region::ChipRamAbsent => Ok(0x00),
            Region::FastRamAbsent => Ok(0xFF),
            Region::ExtendedRomAbsent => Ok(0xFF),
            Region::KickRomHigh => {
                let idx = (addr - self.rom_base()) as usize;
                Ok(self.kick_rom[idx])
            }
            Region::Custom | Region::CustomMirror => {
                self.custom.read_byte(Self::normalize_custom_addr(addr))
            }

            Region::CiaA => {
                //  if addr & 0xff != 0x1 {
                //     return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                //}
                let reg = Cia::decode_register(addr);
                if reg > 0xF {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                self.read_ciaa_byte_value(reg)
            }
            Region::CiaB => {
                if addr & 0xff != 0x0 {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                let reg = Cia::decode_register(addr);
                if reg > 0xF {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                self.read_ciab_byte_value(reg)
            }

            Region::Unmapped => Err(BusError::UnmappedRead { addr, size: 1 }),
        }
    }

    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        let addr = addr & 0x00FF_FFFF;
        match self.decode_write(addr, 1) {
            Region::ChipRam => {
                let mask = (self.chip_ram.size() - 1) as u32;
                self.chip_ram.write_byte(addr & mask, value)
            }

            Region::ChipRamAbsent | Region::FastRamAbsent | Region::ExtendedRomAbsent => Ok(()),
            Region::KickRomLowMirror | Region::KickRomHigh => Ok(()),
            Region::Custom | Region::CustomMirror => self
                .custom
                .write_byte(Self::normalize_custom_addr(addr), value),
            Region::CiaA => {
                // if addr & 0xff != 0x1 {
                //     return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                // }
                let reg = Cia::decode_register(addr);
                if reg > 0xF {
                    return Err(BusError::Cia(CiaError::InvalidAddress(addr)));
                }
                let old_cra = if reg == 0xE {
                    Some(self.ciaa.read_reg(reg)?)
                } else {
                    None
                };
                self.ciaa.write_reg(reg, value)?;
                if let Some(old_cra) = old_cra {
                    self.keyboard.on_ciaa_cra_write(old_cra, value);
                }
                debug!("CiaA: {reg:1X} => {value:08b}");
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

                if reg == 1 {
                    let current = self.ciab.read_reg(reg)?;
                    let new = self.floppy.write_prb(current, value);
                    debug!("CiaB: {reg:1X} => {new:08b}");
                    Ok(self.ciab.write_reg(reg, new)?)
                } else {
                    debug!("CiaB: {reg:1X} => {value:08b}");
                    Ok(self.ciab.write_reg(reg, value)?)
                }
            }

            Region::Unmapped => Err(BusError::UnmappedWrite {
                addr,
                size: 1,
                value: value as u32,
            }),
        }
    }

    fn read_word(&self, addr: u32) -> Result<u16, BusError> {
        let addr = addr & 0x00FF_FFFF;
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorRead { addr, size: 2 });
        }
        match self.decode_read(addr, 2) {
            Region::KickRomLowMirror => Ok(u16::from_be_bytes([
                self.low_rom_mirror_byte(addr),
                self.low_rom_mirror_byte(addr.wrapping_add(1)),
            ])),
            Region::ChipRam => {
                let mask = (self.chip_ram.size() - 1) as u32;
                self.chip_ram.read_word(addr & mask)
            }

            Region::ChipRamAbsent => Ok(0x0000),
            Region::FastRamAbsent | Region::ExtendedRomAbsent => Ok(0xFFFF),
            Region::KickRomHigh => {
                let idx = (addr - self.rom_base()) as usize;
                Ok(u16::from_be_bytes([
                    self.kick_rom[idx],
                    self.kick_rom[idx + 1],
                ]))
            }
            Region::Custom | Region::CustomMirror => {
                self.custom.read_word(Self::normalize_custom_addr(addr))
            }
            Region::CiaA => self.read_ciaa_word(addr),
            Region::CiaB => self.read_ciab_word(addr),
            Region::Unmapped => Err(BusError::UnmappedRead { addr, size: 2 }),
        }
    }

    fn write_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        let addr = addr & 0x00FF_FFFF;
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorWrite {
                addr,
                size: 2,
                value: value as u32,
            });
        }
        match self.decode_write(addr, 2) {
            Region::ChipRam => {
                let mask = (self.chip_ram.size() - 1) as u32;
                self.chip_ram.write_word(addr & mask, value)
            }
            Region::ChipRamAbsent | Region::FastRamAbsent | Region::ExtendedRomAbsent => Ok(()),
            Region::KickRomLowMirror | Region::KickRomHigh => Ok(()),
            Region::Custom | Region::CustomMirror => {
                let custom_addr = Self::normalize_custom_addr(addr);
                self.custom.write_word(custom_addr, value)
            }
            Region::CiaA => self.write_ciaa_word(addr, value),
            Region::CiaB => self.write_ciab_word(addr, value),

            Region::Unmapped => Err(BusError::UnmappedWrite {
                addr,
                size: 2,
                value: value as u32,
            }),
        }
    }

    fn read_long(&self, addr: u32) -> Result<u32, BusError> {
        let addr = addr & 0x00FF_FFFF;
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorRead { addr, size: 4 });
        }
        // The 68000 performs longword accesses as two 16-bit bus cycles.
        // Preserve that behavior so reads that cross a device/RAM boundary
        // are handled a word at a time instead of being rejected as one
        // monolithic 4-byte span.
        let hi = self.read_word(addr)? as u32;
        let lo = self.read_word(addr.wrapping_add(2))? as u32;
        Ok((hi << 16) | lo)
    }

    fn write_long(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
        let addr = addr & 0x00FF_FFFF;
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorWrite {
                addr,
                size: 4,
                value,
            });
        }
        self.write_word(addr, (value >> 16) as u16)?;
        self.write_word(addr.wrapping_add(2), value as u16)?;
        Ok(())
    }

    fn reset_devices(&mut self) -> Result<(), BusError> {
        self.reset_machine_state();
        Ok(())
    }

    fn poll_host_io(&mut self) {
        self.custom.serialdevice.poll_host_device();
        self.keyboard.poll_host_device();
        if let Some(video) = &mut self.video {
            video.poll_input();
            for (key, pressed) in video.drain_key_events() {
                self.keyboard.queue_window_key(key, pressed);
            }
        }

        if let Some(byte) = self.keyboard.pending_byte() {
            if self.ciaa.inject_serial_byte(byte) {
                self.keyboard.mark_delivered();
            }
        }

        if self.ciaa.interrupt_pending() {
            self.custom.request_interrupt(Custom::INTF_PORTS);
        }
    }

    fn advance_cycles(&mut self, delta_cycles: u64) {
        self.custom.advance_dma(delta_cycles, &mut self.chip_ram);
        let video_advance = self.custom.advance_video(delta_cycles);
        self.ciaa.advance_cycles(delta_cycles);
        self.ciab.advance_cycles(delta_cycles);

        for _ in 0..video_advance.lines_elapsed {
            self.ciab.tick_tod();
        }
        for _ in 0..video_advance.frames_elapsed {
            self.ciaa.tick_tod();
        }

        if self.ciaa.interrupt_pending() {
            self.custom.request_interrupt(Custom::INTF_PORTS);
        }
        if self.ciab.interrupt_pending() {
            self.custom.request_interrupt(Custom::INTF_EXTER);
        }

        if video_advance.frames_elapsed > 0 {
            for _ in 0..video_advance.frames_elapsed {
                self.custom.request_interrupt(Custom::INTF_VERTB);
            }
            self.frames_total += video_advance.frames_elapsed as u64;
            let inject_count = self
                .scripted_inputs
                .partition_point(|&(f, _)| f <= self.frames_total);
            for &(frame, byte) in &self.scripted_inputs[..inject_count] {
                info!("scripted key input: frame={frame} byte=0x{byte:02X} ('{}')", byte as char);
                self.keyboard.queue_host_byte(byte);
            }
            self.scripted_inputs.drain(..inject_count);
            self.custom.log_headless_diag(&self.chip_ram);
            let mut drop_video = false;
            if let Some(video) = &mut self.video {
                if !video.is_open() {
                    drop_video = true;
                } else {
                    self.custom.render_frame(&self.chip_ram, video);
                    if let Err(err) = video.present() {
                        warn!("video present failed: {err}");
                        drop_video = true;
                    }
                }
            }
            if drop_video {
                self.video = None;
            }
        }
    }

    fn pending_interrupt_level(&self) -> u8 {
        self.custom.pending_interrupt_level()
    }

    fn acknowledge_interrupt(&mut self, level: u8) {
        match level {
            2 => self.ciaa.acknowledge_interrupt(),
            6 => self.ciab.acknowledge_interrupt(),
            _ => {}
        }
    }
}
