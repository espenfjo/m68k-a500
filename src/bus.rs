use std::error::Error;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone)]
pub struct BusError {
    pub message: String,
}

impl BusError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl Display for BusError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for BusError {}

pub trait Bus {
    // TODO: Trap on unaligned access?
    fn read_byte(&self, addr: u32) -> Result<u8, BusError>;
    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError>;

    fn read_word(&self, addr: u32) -> Result<u16, BusError> {
        let hi = self.read_byte(addr)? as u16;
        let lo = self.read_byte(addr.wrapping_add(1))? as u16;
        Ok((hi << 8) | lo)
    }

    fn write_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        self.write_byte(addr, (value >> 8) as u8)?;
        self.write_byte(addr.wrapping_add(1), value as u8)?;
        Ok(())
    }

    fn read_long(&self, addr: u32) -> Result<u32, BusError> {
        let hi = self.read_word(addr)? as u32;
        let lo = self.read_word(addr.wrapping_add(2))? as u32;
        Ok((hi << 16) | lo)
    }

    fn write_long(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
        self.write_word(addr, (value >> 16) as u16)?;
        self.write_word(addr.wrapping_add(2), value as u16)?;
        Ok(())
    }
}
