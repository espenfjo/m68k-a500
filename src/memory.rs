use crate::bus::{Bus, BusError};

#[derive(Debug, Clone)]
pub struct Ram {
    data: Vec<u8>,
}

impl Ram {
    pub fn new(size: usize) -> Self {
        Self {
            data: vec![0; size],
        }
    }

    pub fn load(&mut self, start: u32, bytes: &[u8]) -> Result<(), BusError> {
        let start = start as usize;
        let end = start.saturating_add(bytes.len());
        if end > self.data.len() {
            return Err(BusError::new("load out of bounds"));
        }
        self.data[start..end].copy_from_slice(bytes);
        Ok(())
    }

    fn check_addr(&self, addr: u32) -> Result<usize, BusError> {
        let idx = addr as usize;
        if idx >= self.data.len() {
            Err(BusError::new(format!("address out of bounds: 0x{addr:08X}")))
        } else {
            Ok(idx)
        }
    }
}

impl Bus for Ram {
    fn read_byte(&self, addr: u32) -> Result<u8, BusError> {
        let idx = self.check_addr(addr)?;
        Ok(self.data[idx])
    }

    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        let idx = self.check_addr(addr)?;
        self.data[idx] = value;
        Ok(())
    }
}
