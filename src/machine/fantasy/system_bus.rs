use crate::{
    bus::{Bus, BusError},
    devices::uart::Uart,
    memory::Ram,
};

pub struct SystemBus {
    pub ram: Ram,
    pub uart: Uart,
}
impl SystemBus {
    pub fn load(&mut self, load_addr: u32, rom: &[u8]) -> Result<(), BusError> {
        match load_addr {
            0x00f000..=0x00f003 => Err(BusError::LoadError {
                addr: load_addr,
                size: rom.len() as u32,
            }),
            _ => self.ram.load(load_addr, rom),
        }
    }
}
impl Bus for SystemBus {
    #[inline(always)]
    fn read_byte(&self, addr: u32) -> Result<u8, BusError> {
        match addr {
            0x00F000..=0x00F003 => Ok(self.uart.read(addr)),
            _ => self.ram.read_byte(addr),
        }
    }

    #[inline(always)]
    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), crate::bus::BusError> {
        match addr {
            0x00f000..=0x00f003 => {
                self.uart.write(addr, value);
                Ok(())
            }
            _ => self.ram.write_byte(addr, value),
        }
    }

    fn poll_host_io(&mut self) {
        // NOP for fantasy
    }

    fn advance_cycles(&mut self, _delta_cycles: u64) {
        ()
    }
}
