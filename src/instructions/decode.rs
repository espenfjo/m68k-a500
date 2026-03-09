use crate::{CpuError, bus::Bus};

pub struct DecodeCtx<'a, B: Bus> {
    pub bus: &'a B,
    pub opword: u16,
    pub start_pc: u32, // PC of opword
    pub next_pc: u32,  // cursor after opword/ext words
}

impl<'a, B: Bus> DecodeCtx<'a, B> {
    pub fn read_ext_word(&mut self) -> Result<u16, CpuError> {
        let w = self
            .bus
            .read_word(self.next_pc)
            .map_err(|e| CpuError::BusError(e.to_string()))?;
        self.next_pc = self.next_pc.wrapping_add(2);
        Ok(w)
    }
    pub fn read_ext_long(&mut self) -> Result<u32, CpuError> {
        let w = self
            .bus
            .read_long(self.next_pc)
            .map_err(|e| CpuError::BusError(e.to_string()))?;
        self.next_pc = self.next_pc.wrapping_add(4);
        Ok(w)
    }
}
