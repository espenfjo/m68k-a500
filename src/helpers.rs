use tracing::trace;

use crate::{CpuError, bus, cpu, instructions::bits};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveAddress {
    pub mode: EaMode,
    pub extended_mode: Option<EaModeExtended>,
    pub reg: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EaModeExtended {
    AbsoluteShort = 0b000,
    AbsoluteLong = 0b001,
    PcDisplacement = 0b010,
    PcIndex = 0b011,
    Immediate = 0b100,
}

impl TryFrom<u8> for EaModeExtended {
    type Error = CpuError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0b000 => Ok(EaModeExtended::AbsoluteShort),
            0b001 => Ok(EaModeExtended::AbsoluteLong),
            0b010 => Ok(EaModeExtended::PcDisplacement),
            0b011 => Ok(EaModeExtended::PcIndex),
            0b100 => Ok(EaModeExtended::Immediate),
            _ => Err(CpuError::IllegalInstruction(0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EaMode {
    DataRegisterDirect = 0b000,
    AddressRegisterDirect = 0b001,
    AddressRegisterIndirect = 0b010,
    AddressRegisterIndirectPostInc = 0b011,
    AddressRegisterIndirectPreDec = 0b100,
    AddressIndirectDisplacement = 0b101,
    AddressIndirectIndex = 0b110,
    Extended = 0b111,
}

impl EffectiveAddress {
    pub fn new(mode: u8, reg: u8) -> Result<Self, CpuError> {
        let mode: EaMode = mode.try_into()?;
        let ext = if mode == EaMode::Extended {
            Some(reg.try_into()?)
        } else {
            None
        };

        Ok(Self {
            mode,
            extended_mode: ext,
            reg,
        })
    }
}

impl TryFrom<u8> for EaMode {
    type Error = CpuError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0b000 => Ok(EaMode::DataRegisterDirect),
            0b001 => Ok(EaMode::AddressRegisterDirect),
            0b010 => Ok(EaMode::AddressRegisterIndirect),
            0b011 => Ok(EaMode::AddressRegisterIndirectPostInc),
            0b100 => Ok(EaMode::AddressRegisterIndirectPreDec),
            0b101 => Ok(EaMode::AddressIndirectDisplacement),
            0b110 => Ok(EaMode::AddressIndirectIndex),
            0b111 => Ok(EaMode::Extended),
            _ => Err(Self::Error::IllegalInstruction(0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EaSize {
    Byte,
    Word,
    Long,
}

impl TryFrom<u8> for EaSize {
    type Error = CpuError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::parse(value, false)
    }
}

impl EaSize {
    #[inline(always)]
    pub fn mask(self) -> u32 {
        match self {
            EaSize::Byte => 0x00FF,
            EaSize::Word => 0xFFFF,
            EaSize::Long => 0xFFFF_FFFF,
        }
    }

    #[inline(always)]
    pub fn parse(value: u8, mov_style: bool) -> Result<Self, CpuError> {
        match mov_style {
            false => match value {
                0b00 => Ok(EaSize::Byte),
                0b01 => Ok(EaSize::Word),
                0b10 => Ok(EaSize::Long),
                _ => Err(CpuError::IllegalInstruction(0)),
            },
            true => match value {
                0b01 => Ok(EaSize::Byte),
                0b11 => Ok(EaSize::Word),
                0b10 => Ok(EaSize::Long),
                _ => Err(CpuError::IllegalInstruction(0)),
            },
        }
    }
}

impl TryFrom<u8> for EffectiveAddress {
    type Error = CpuError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        let mode = bits(value as u16, 5, 3) as u8;
        let reg = bits(value as u16, 2, 0) as u8;
        EffectiveAddress::new(mode, reg)
    }
}

impl EffectiveAddress {
    fn fetch_ext_word(cpu: &mut cpu::Cpu68000, bus: &mut impl bus::Bus) -> Result<u16, CpuError> {
        let w = bus
            .read_word(cpu.pc)
            .map_err(|e| CpuError::BusError(e.to_string()))?;
        cpu.pc = cpu.pc.wrapping_add(2);
        Ok(w)
    }

    pub fn resolve_addr(
        &self,
        cpu: &mut cpu::Cpu68000,
        bus: &mut impl bus::Bus,
    ) -> Result<u32, CpuError> {
        match self.mode {
            EaMode::AddressRegisterIndirect
            | EaMode::AddressRegisterIndirectPostInc
            | EaMode::AddressRegisterIndirectPreDec => Ok(cpu.a[self.reg as usize]),
            EaMode::AddressIndirectDisplacement => {
                let disp = Self::fetch_ext_word(cpu, bus)? as i16 as i32;
                Ok(cpu.a[self.reg as usize].wrapping_add(disp as u32))
            }
            EaMode::AddressIndirectIndex => {
                let ext = Self::fetch_ext_word(cpu, bus)?;
                let index_is_a = ((ext >> 15) & 1) != 0;
                let index_reg = ((ext >> 12) & 0x7) as usize;
                let index_long = ((ext >> 11) & 1) != 0;
                let disp8 = (ext as u8) as i8 as i32;

                let raw_index = if index_is_a {
                    cpu.a[index_reg]
                } else {
                    cpu.d[index_reg]
                };
                let index = if index_long {
                    raw_index
                } else {
                    (raw_index as u16 as i16 as i32) as u32
                };
                Ok(cpu.a[self.reg as usize]
                    .wrapping_add(disp8 as u32)
                    .wrapping_add(index))
            }
            EaMode::Extended => match self.extended_mode {
                Some(EaModeExtended::AbsoluteShort) => {
                    let addr = Self::fetch_ext_word(cpu, bus)? as i16 as i32 as u32;
                    Ok(addr)
                }
                Some(EaModeExtended::AbsoluteLong) => {
                    let hi = Self::fetch_ext_word(cpu, bus)? as u32;
                    let lo = Self::fetch_ext_word(cpu, bus)? as u32;
                    Ok((hi << 16) | lo)
                }
                Some(EaModeExtended::PcDisplacement) => {
                    let disp = Self::fetch_ext_word(cpu, bus)? as i16 as i32;
                    let base = cpu.pc;
                    Ok(base.wrapping_add(disp as u32))
                }
                Some(EaModeExtended::PcIndex) => {
                    let ext = Self::fetch_ext_word(cpu, bus)?;
                    let index_is_a = ((ext >> 15) & 1) != 0;
                    let index_reg = ((ext >> 12) & 0x7) as usize;
                    let index_long = ((ext >> 11) & 1) != 0;
                    let disp8 = (ext as u8) as i8 as i32;
                    let base = cpu.pc;

                    let raw_index = if index_is_a {
                        cpu.a[index_reg]
                    } else {
                        cpu.d[index_reg]
                    };
                    let index = if index_long {
                        raw_index
                    } else {
                        (raw_index as u16 as i16 as i32) as u32
                    };
                    Ok(base.wrapping_add(disp8 as u32).wrapping_add(index))
                }
                Some(EaModeExtended::Immediate) | None => Err(CpuError::IllegalInstruction(0)),
            },
            _ => Err(CpuError::IllegalInstruction(0)),
        }
    }

    pub fn pre_adjust(&self, cpu: &mut cpu::Cpu68000, size: EaSize) {
        if self.mode == EaMode::AddressRegisterIndirectPreDec {
            match size {
                EaSize::Byte => {
                    if self.reg == 7 {
                        cpu.a[self.reg as usize] = cpu.a[self.reg as usize].wrapping_sub(2);
                    } else {
                        cpu.a[self.reg as usize] = cpu.a[self.reg as usize].wrapping_sub(1);
                    }
                }
                EaSize::Word => cpu.a[self.reg as usize] = cpu.a[self.reg as usize].wrapping_sub(2),
                EaSize::Long => cpu.a[self.reg as usize] = cpu.a[self.reg as usize].wrapping_sub(4),
            }
        }
    }

    pub fn post_adjust(&self, cpu: &mut cpu::Cpu68000, size: EaSize) {
        if self.mode == EaMode::AddressRegisterIndirectPostInc {
            match size {
                EaSize::Byte => {
                    if self.reg == 7 {
                        cpu.a[self.reg as usize] = cpu.a[self.reg as usize].wrapping_add(2);
                    } else {
                        cpu.a[self.reg as usize] = cpu.a[self.reg as usize].wrapping_add(1);
                    }
                }
                EaSize::Word => cpu.a[self.reg as usize] = cpu.a[self.reg as usize].wrapping_add(2),
                EaSize::Long => cpu.a[self.reg as usize] = cpu.a[self.reg as usize].wrapping_add(4),
            }
        }
    }

    pub fn write(
        &self,
        cpu: &mut cpu::Cpu68000,
        bus: &mut impl bus::Bus,
        size: EaSize,
        result: u32,
    ) -> Result<(), CpuError> {
        match self.mode {
            EaMode::DataRegisterDirect => {
                trace!("ALU WRITE D{}={:08X}", self.reg, result);
                match size {
                    EaSize::Byte => {
                        cpu.d[self.reg as usize] =
                            (cpu.d[self.reg as usize] & 0xffff_ff00) | (result & size.mask());
                    }
                    EaSize::Word => {
                        cpu.d[self.reg as usize] =
                            (cpu.d[self.reg as usize] & 0xffff_0000) | (result & size.mask());
                    }
                    EaSize::Long => cpu.d[self.reg as usize] = result,
                }
            }
            EaMode::AddressRegisterDirect => {
                trace!("ALU WRITE A{}={:08X}", self.reg, result);
                if size == EaSize::Byte {
                    return Err(CpuError::IllegalInstruction(0));
                }
                cpu.a[self.reg as usize] = result;
            }
            EaMode::AddressRegisterIndirect
            | EaMode::AddressRegisterIndirectPostInc
            | EaMode::AddressRegisterIndirectPreDec
            | EaMode::AddressIndirectDisplacement
            | EaMode::AddressIndirectIndex
            | EaMode::Extended => {
                if self.mode == EaMode::Extended
                    && matches!(self.extended_mode, Some(EaModeExtended::Immediate))
                {
                    return Err(CpuError::IllegalInstruction(0));
                }
                let addr = self.resolve_addr(cpu, bus)?;
                match size {
                    EaSize::Byte => bus.write_byte(addr, (result & size.mask()) as u8),
                    EaSize::Word => bus.write_word(addr, (result & size.mask()) as u16),
                    EaSize::Long => bus.write_long(addr, result),
                }
                .map_err(|e| CpuError::BusError(e.to_string()))?;
                trace!(
                    "ALU WRITE EA(mode={:?},reg={})={:08X}",
                    self.mode, self.reg, result
                );
            }
        }
        Ok(())
    }

    pub fn read(
        &self,
        size: EaSize,
        cpu: &mut cpu::Cpu68000,
        bus: &mut impl bus::Bus,
    ) -> Result<u32, CpuError> {
        let raw: u32 = match self.mode {
            EaMode::DataRegisterDirect => {
                let value = cpu.d[self.reg as usize];
                trace!("ALU READ D{}={:08X}", self.reg, value);
                value
            }
            EaMode::AddressRegisterDirect => {
                let value = cpu.a[self.reg as usize];
                trace!("ALU READ A{}={:08X}", self.reg, value);
                value
            }
            EaMode::AddressRegisterIndirect
            | EaMode::AddressRegisterIndirectPostInc
            | EaMode::AddressRegisterIndirectPreDec
            | EaMode::AddressIndirectDisplacement
            | EaMode::AddressIndirectIndex => {
                let addr = self.resolve_addr(cpu, bus)?;
                let value = match size {
                    EaSize::Byte => bus.read_byte(addr).map(|v| v as u32),
                    EaSize::Word => bus.read_word(addr).map(|v| v as u32),
                    EaSize::Long => bus.read_long(addr),
                }
                .map_err(|e| CpuError::BusError(e.to_string()))?;
                trace!(
                    "ALU READ EA(mode={:?},reg={})={:08X}",
                    self.mode, self.reg, value
                );
                value
            }
            EaMode::Extended => match self.extended_mode {
                Some(EaModeExtended::Immediate) => {
                    let imm = match size {
                        EaSize::Byte => (Self::fetch_ext_word(cpu, bus)? & 0x00FF) as u32,
                        EaSize::Word => Self::fetch_ext_word(cpu, bus)? as u32,
                        EaSize::Long => {
                            let hi = Self::fetch_ext_word(cpu, bus)? as u32;
                            let lo = Self::fetch_ext_word(cpu, bus)? as u32;
                            (hi << 16) | lo
                        }
                    };
                    trace!("ALU READ IMM={:08X}", imm);
                    imm
                }
                _ => {
                    let addr = self.resolve_addr(cpu, bus)?;
                    let value = match size {
                        EaSize::Byte => bus.read_byte(addr).map(|v| v as u32),
                        EaSize::Word => bus.read_word(addr).map(|v| v as u32),
                        EaSize::Long => bus.read_long(addr),
                    }
                    .map_err(|e| CpuError::BusError(e.to_string()))?;
                    trace!(
                        "ALU READ EXT_EA(mode={:?})={:08X}",
                        self.extended_mode, value
                    );
                    value
                }
            },
        };
        Ok(raw & size.mask())
    }
}
