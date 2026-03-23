use thiserror::Error;

use crate::machine::amiga500::devices::{cia::CiaError, video::FrameBufferError};

#[derive(Debug, Error)]
pub enum BusError {
    #[error("load error addr=0x{addr:08X} size={size}")]
    LoadError { addr: u32, size: u32 },
    #[error("address error on read addr=0x{addr:08X} size={size}")]
    AddressErrorRead { addr: u32, size: u32 },
    #[error("address error on write addr=0x{addr:08X} size={size} value={value:08X}")]
    AddressErrorWrite { addr: u32, size: u32, value: u32 },
    #[error("unmapped read addr=0x{addr:08X} size={size}")]
    UnmappedRead { addr: u32, size: u32 },
    #[error("unmapped write addr=0x{addr:08X} size={size} value={value:08X}")]
    UnmappedWrite { addr: u32, size: u32, value: u32 },
    #[error("ROM write addr=0x{addr:08X} size={size} value={value:08X}")]
    RomWrite { addr: u32, size: u32, value: u32 },
    #[error("Unimplemented MMIO read region={region} addr=0x{addr:08X} size={size}")]
    UnimplementedMmioRead {
        region: &'static str,
        addr: u32,
        size: u32,
    },
    #[error(
        "Unimplemented MMIO write region={region} addr=0x{addr:08X} size={size} value=0x{value:08X}"
    )]
    UnimplementedMmioWrite {
        region: &'static str,
        addr: u32,
        size: u32,
        value: u32,
    },
    #[error("overlay read addr=0x{addr:08X} size={size}")]
    OverlayHiddenRead { addr: u32, size: u32 },
    #[error("overlay write addr=0x{addr:08X} size={size} value=0x{value:04X}")]
    OverlayHiddenWrite { addr: u32, size: u32, value: u32 },
    #[error(transparent)]
    Cia(#[from] CiaError),
    #[error(transparent)]
    FrameBuffer(#[from] FrameBufferError),
}

pub trait Bus {
    fn advance_cycles(&mut self, delta_cycles: u64);
    fn poll_host_io(&mut self);
    #[inline(always)]
    fn pending_interrupt_level(&self) -> u8 {
        0
    }

    #[inline(always)]
    fn acknowledge_interrupt(&mut self, _level: u8) {}
    // TODO: Trap on unaligned access?
    fn read_byte(&self, addr: u32) -> Result<u8, BusError>;
    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError>;

    #[inline(always)]
    fn reset_devices(&mut self) -> Result<(), BusError> {
        Ok(())
    }

    #[inline(always)]
    fn read_word(&self, addr: u32) -> Result<u16, BusError> {
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorRead { addr, size: 2 });
        }
        let hi = self.read_byte(addr)? as u16;
        let lo = self.read_byte(addr.wrapping_add(1))? as u16;
        Ok((hi << 8) | lo)
    }
    #[inline(always)]
    fn write_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorWrite {
                addr,
                size: 2,
                value: value as u32,
            });
        }
        self.write_byte(addr, (value >> 8) as u8)?;
        self.write_byte(addr.wrapping_add(1), value as u8)?;
        Ok(())
    }
    #[inline(always)]
    fn read_long(&self, addr: u32) -> Result<u32, BusError> {
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorRead { addr, size: 4 });
        }
        let hi = self.read_word(addr)? as u32;
        let lo = self.read_word(addr.wrapping_add(2))? as u32;
        Ok((hi << 16) | lo)
    }

    #[inline(always)]
    fn write_long(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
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
}
