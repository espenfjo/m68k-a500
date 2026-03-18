use thiserror::Error;

#[derive(Default)]
pub struct Cia {
    pra: u8,
    prb: u8,
    ddra: u8,
    ddrb: u8,
    talo: u8,
    tahi: u8,
    tblo: u8,
    tbhi: u8,
    sync_cnt: u32,
    sdr: u8,
    icr: u8,
    cra: u8,
    crb: u8,
}

#[derive(Debug, Copy, Error, Clone)]
pub enum CiaError {
    #[error("CIA register 0x{0:01X} is reserved and not in use")]
    Reserved(u8),
    #[error("Register is invalid 0x{0:04X}")]
    InvalidRegister(u8),
    #[error("CIA address is invalid 0x{0:04X}")]
    InvalidAddress(u32),
}

impl Cia {
    pub fn decode_register(addr: u32) -> u8 {
        (addr >> 8 & 0xf) as u8
    }
    pub fn read_reg(&self, reg: u8) -> Result<u8, CiaError> {
        let b = match reg {
            0x0 => self.pra,
            0x1 => self.prb,
            0x2 => self.ddra,
            0x3 => self.ddrb,
            0x4 => self.talo,
            0x5 => self.tahi,
            0x6 => self.tblo,
            0x7 => self.tbhi,
            0x8 => (self.sync_cnt) as u8,
            0x9 => (self.sync_cnt >> 8) as u8,
            0xA => (self.sync_cnt >> 16) as u8,
            0xB => return Err(CiaError::Reserved(0xB)),
            0xC => self.sdr,
            0xD => self.icr,
            0xE => self.cra,
            0xF => self.crb,
            _ => return Err(CiaError::InvalidRegister(reg)),
        };
        Ok(b)
    }

    pub fn write_reg(&mut self, reg: u8, value: u8) -> Result<(), CiaError> {
        match reg {
            0x0 => self.pra = value,
            0x1 => self.prb = value,
            0x2 => self.ddra = value,
            0x3 => self.ddrb = value,
            0x4 => self.talo = value,
            0x5 => self.tahi = value,
            0x6 => self.tblo = value,
            0x7 => self.tbhi = value,
            0x8 => {
                let mid = (self.sync_cnt >> 8) as u8 as u32;
                let hi = (self.sync_cnt >> 16) as u8 as u32;
                self.sync_cnt = (hi << 16) | (mid << 8) | (value as u32);
            }
            0x9 => {
                let lo = (self.sync_cnt & 0xff) as u8;
                let hi = (self.sync_cnt >> 16) as u8 as u32;
                self.sync_cnt = (hi << 16) | ((value as u32) << 8) | lo as u32;
            }
            0xA => {
                let lo = (self.sync_cnt & 0xff) as u8;
                let mid = (self.sync_cnt >> 8) as u8 as u32;
                self.sync_cnt = ((value as u32) << 16) | (mid << 8) | lo as u32;
            }

            0xB => return Err(CiaError::Reserved(0xB)),
            0xC => self.sdr = value,
            0xD => self.icr = value,
            0xE => self.cra = value,
            0xF => self.crb = value,
            _ => return Err(CiaError::InvalidRegister(reg)),
        }
        Ok(())
    }
}
