use std::fmt::{Display, Formatter};

use tracing::trace;

use crate::{bus, cpu, cpu::CpuError, instructions::bits};

/// Extra bus cycles to **read** from an EA, relative to a Dn register source.
/// Values from M68000 User Manual Table 8 (Instruction Execution Times).
pub fn ea_r_cycles(ea: &EffectiveAddress, size: EaSize) -> u64 {
    let long = matches!(size, EaSize::Long);
    match ea.mode {
        EaMode::DataRegisterDirect | EaMode::AddressRegisterDirect => 0,
        EaMode::AddressRegisterIndirect | EaMode::AddressRegisterIndirectPostInc => {
            if long {
                8
            } else {
                4
            }
        }
        EaMode::AddressRegisterIndirectPreDec => {
            if long {
                10
            } else {
                6
            }
        }
        EaMode::AddressIndirectDisplacement => {
            if long {
                12
            } else {
                8
            }
        }
        EaMode::AddressIndirectIndex => {
            if long {
                14
            } else {
                10
            }
        }
        EaMode::Extended => match ea.extended_mode {
            Some(EaModeExtended::AbsoluteShort) => {
                if long {
                    12
                } else {
                    8
                }
            }
            Some(EaModeExtended::AbsoluteLong) => {
                if long {
                    16
                } else {
                    12
                }
            }
            Some(EaModeExtended::PcDisplacement) => {
                if long {
                    12
                } else {
                    8
                }
            }
            Some(EaModeExtended::PcIndex) => {
                if long {
                    14
                } else {
                    10
                }
            }
            Some(EaModeExtended::Immediate) => {
                if long {
                    8
                } else {
                    4
                }
            }
            None => 0,
        },
    }
}

/// Extra bus cycles to **write** to an EA (for instructions with a memory
/// destination, e.g. MOVE Dn,<ea>).
pub fn ea_w_cycles(ea: &EffectiveAddress, size: EaSize) -> u64 {
    let long = matches!(size, EaSize::Long);
    match ea.mode {
        EaMode::DataRegisterDirect | EaMode::AddressRegisterDirect => 0,
        EaMode::AddressRegisterIndirect
        | EaMode::AddressRegisterIndirectPostInc
        | EaMode::AddressRegisterIndirectPreDec => {
            if long {
                8
            } else {
                4
            }
        }
        EaMode::AddressIndirectDisplacement => {
            if long {
                16
            } else {
                8
            }
        }
        EaMode::AddressIndirectIndex => {
            if long {
                18
            } else {
                10
            }
        }
        EaMode::Extended => match ea.extended_mode {
            Some(EaModeExtended::AbsoluteShort) => {
                if long {
                    16
                } else {
                    8
                }
            }
            Some(EaModeExtended::AbsoluteLong) => {
                if long {
                    20
                } else {
                    12
                }
            }
            Some(EaModeExtended::PcDisplacement) => {
                if long {
                    16
                } else {
                    8
                }
            }
            Some(EaModeExtended::PcIndex) => {
                if long {
                    18
                } else {
                    10
                }
            }
            _ => 0,
        },
    }
}

/// Extra cycles for a **read-modify-write** EA (ADDI, CLR, NOT…).
/// = `ea_r_cycles + 4` for memory, 0 for registers.
pub fn ea_rmw_cycles(ea: &EffectiveAddress, size: EaSize) -> u64 {
    let r = ea_r_cycles(ea, size);
    if r > 0 { r + 4 } else { 0 }
}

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

impl EaModeExtended {
    pub fn decode(value: u8, opword: u16) -> Result<Self, CpuError> {
        match value {
            0b000 => Ok(EaModeExtended::AbsoluteShort),
            0b001 => Ok(EaModeExtended::AbsoluteLong),
            0b010 => Ok(EaModeExtended::PcDisplacement),
            0b011 => Ok(EaModeExtended::PcIndex),
            0b100 => Ok(EaModeExtended::Immediate),
            _ => Err(CpuError::IllegalInstruction(opword)),
        }
    }
}

impl TryFrom<u8> for EaModeExtended {
    type Error = CpuError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::decode(value, 0).map_err(|_| {
            CpuError::InstructionParseError(format!(
                "invalid extended EA bits 0b{value:03b} without opword context"
            ))
        })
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexRegKind {
    Dn,
    An,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexSpec {
    pub index_kind: IndexRegKind,
    pub index_reg: u8,
    pub index_long: bool,
    pub disp8: i8,
}

#[inline(always)]
pub fn decode_index_ext(ext: u16) -> IndexSpec {
    let index_kind = if ((ext >> 15) & 1) == 0 {
        IndexRegKind::Dn
    } else {
        IndexRegKind::An
    };
    let index_reg = ((ext >> 12) & 0x7) as u8;
    let index_long = ((ext >> 11) & 1) != 0;
    let disp8 = (ext as u8) as i8;

    IndexSpec {
        index_kind,
        index_reg,
        index_long,
        disp8,
    }
}

#[inline(always)]
pub fn resolve_indexed_addr(cpu: &cpu::Cpu68000, base: u32, spec: IndexSpec) -> u32 {
    let raw_index = match spec.index_kind {
        IndexRegKind::Dn => cpu.d[spec.index_reg as usize],
        IndexRegKind::An => cpu.a[spec.index_reg as usize],
    };

    let index = if spec.index_long {
        raw_index
    } else {
        (raw_index as u16 as i16 as i32) as u32
    };

    base.wrapping_add((spec.disp8 as i32) as u32)
        .wrapping_add(index)
}

impl EffectiveAddress {
    pub fn decode(mode: u8, reg: u8, opword: u16) -> Result<Self, CpuError> {
        let mode = EaMode::decode(mode, opword)?;
        let ext = if mode == EaMode::Extended {
            Some(EaModeExtended::decode(reg, opword)?)
        } else {
            None
        };

        Ok(Self {
            mode,
            extended_mode: ext,
            reg,
        })
    }

    pub fn new(mode: u8, reg: u8) -> Result<Self, CpuError> {
        Self::decode(mode, reg, 0).map_err(|_| {
            CpuError::InstructionParseError(format!(
                "invalid effective address mode=0b{mode:03b} reg=0b{reg:03b} without opword context"
            ))
        })
    }
}

impl EaMode {
    pub fn decode(value: u8, opword: u16) -> Result<Self, CpuError> {
        match value {
            0b000 => Ok(EaMode::DataRegisterDirect),
            0b001 => Ok(EaMode::AddressRegisterDirect),
            0b010 => Ok(EaMode::AddressRegisterIndirect),
            0b011 => Ok(EaMode::AddressRegisterIndirectPostInc),
            0b100 => Ok(EaMode::AddressRegisterIndirectPreDec),
            0b101 => Ok(EaMode::AddressIndirectDisplacement),
            0b110 => Ok(EaMode::AddressIndirectIndex),
            0b111 => Ok(EaMode::Extended),
            _ => Err(CpuError::IllegalInstruction(opword)),
        }
    }
}

impl TryFrom<u8> for EaMode {
    type Error = CpuError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::decode(value, 0).map_err(|_| {
            CpuError::InstructionParseError(format!(
                "invalid EA mode bits 0b{value:03b} without opword context"
            ))
        })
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
        Self::decode(value, false, 0).map_err(|_| {
            CpuError::InstructionParseError(format!(
                "invalid size bits 0b{value:02b} without opword context"
            ))
        })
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
    pub fn decode(value: u8, mov_style: bool, opword: u16) -> Result<Self, CpuError> {
        match mov_style {
            false => match value {
                0b00 => Ok(EaSize::Byte),
                0b01 => Ok(EaSize::Word),
                0b10 => Ok(EaSize::Long),
                _ => Err(CpuError::IllegalInstruction(opword)),
            },
            true => match value {
                0b01 => Ok(EaSize::Byte),
                0b11 => Ok(EaSize::Word),
                0b10 => Ok(EaSize::Long),
                _ => Err(CpuError::IllegalInstruction(opword)),
            },
        }
    }

    #[inline(always)]
    pub fn parse(value: u8, mov_style: bool) -> Result<Self, CpuError> {
        Self::decode(value, mov_style, 0).map_err(|_| {
            CpuError::InstructionParseError(format!(
                "invalid size bits 0b{value:02b} (mov_style={mov_style}) without opword context"
            ))
        })
    }

    #[inline(always)]
    pub fn hex_digits(self) -> usize {
        match self {
            EaSize::Byte => 2,
            EaSize::Word => 4,
            EaSize::Long => 8,
        }
    }

    #[inline(always)]
    pub fn suffix(self) -> &'static str {
        match self {
            EaSize::Byte => ".B",
            EaSize::Word => ".W",
            EaSize::Long => ".L",
        }
    }
}

impl TryFrom<u8> for EffectiveAddress {
    type Error = CpuError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        let mode = bits(value as u16, 5, 3) as u8;
        let reg = bits(value as u16, 2, 0) as u8;
        EffectiveAddress::decode(mode, reg, 0).map_err(|_| {
            CpuError::InstructionParseError(format!(
                "invalid packed EA bits 0b{value:06b} without opword context"
            ))
        })
    }
}

impl Display for EffectiveAddress {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.mode {
            EaMode::DataRegisterDirect => write!(f, "D{}", self.reg),
            EaMode::AddressRegisterDirect => write!(f, "A{}", self.reg),
            EaMode::AddressRegisterIndirect => write!(f, "(A{})", self.reg),
            EaMode::AddressRegisterIndirectPostInc => write!(f, "(A{})+", self.reg),
            EaMode::AddressRegisterIndirectPreDec => write!(f, "-(A{})", self.reg),
            EaMode::AddressIndirectDisplacement => write!(f, "(d16,A{})", self.reg),
            EaMode::AddressIndirectIndex => write!(f, "(d8,A{},Xn)", self.reg),
            EaMode::Extended => match self.extended_mode {
                Some(EaModeExtended::AbsoluteShort) => write!(f, "(xxx).W"),
                Some(EaModeExtended::AbsoluteLong) => write!(f, "(xxx).L"),
                Some(EaModeExtended::PcDisplacement) => write!(f, "(d16,PC)"),
                Some(EaModeExtended::PcIndex) => write!(f, "(d8,PC,Xn)"),
                Some(EaModeExtended::Immediate) => write!(f, "#<imm>"),
                None => write!(f, "<invalid-ea>"),
            },
        }
    }
}

impl EffectiveAddress {
    fn fetch_ext_word(cpu: &mut cpu::Cpu68000, bus: &mut impl bus::Bus) -> Result<u16, CpuError> {
        let w = bus.read_word(cpu.pc)?;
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
                let spec = decode_index_ext(ext);
                Ok(resolve_indexed_addr(cpu, cpu.a[self.reg as usize], spec))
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
                    let base = cpu.pc;
                    let disp = Self::fetch_ext_word(cpu, bus)? as i16 as i32;
                    Ok(base.wrapping_add(disp as u32))
                }
                Some(EaModeExtended::PcIndex) => {
                    let base = cpu.pc;
                    let ext = Self::fetch_ext_word(cpu, bus)?;
                    let spec = decode_index_ext(ext);
                    Ok(resolve_indexed_addr(cpu, base, spec))
                }
                Some(EaModeExtended::Immediate) | None => Err(CpuError::InstructionParseError(
                    "resolve_addr called for an invalid extended effective address".into(),
                )),
            },
            _ => Err(CpuError::InstructionParseError(format!(
                "resolve_addr is not valid for effective address {self}"
            ))),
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
        let value = result & size.mask();
        match self.mode {
            EaMode::DataRegisterDirect => {
                let old = cpu.d[self.reg as usize];
                match size {
                    EaSize::Byte => {
                        cpu.d[self.reg as usize] = (cpu.d[self.reg as usize] & 0xffff_ff00) | value;
                    }
                    EaSize::Word => {
                        cpu.d[self.reg as usize] = (cpu.d[self.reg as usize] & 0xffff_0000) | value;
                    }
                    EaSize::Long => cpu.d[self.reg as usize] = value,
                }
                trace!(
                    "ea write {}{} <- 0x{:0width$X} (D{}: 0x{:08X} -> 0x{:08X})",
                    self,
                    size.suffix(),
                    value,
                    self.reg,
                    old,
                    cpu.d[self.reg as usize],
                    width = size.hex_digits()
                );
            }
            EaMode::AddressRegisterDirect => {
                if size == EaSize::Byte {
                    return Err(CpuError::InstructionParseError(
                        "cannot write byte-sized value to address register direct".into(),
                    ));
                }
                let old = cpu.a[self.reg as usize];
                cpu.a[self.reg as usize] = value;
                trace!(
                    "ea write {}{} <- 0x{:0width$X} (A{}: 0x{:08X} -> 0x{:08X})",
                    self,
                    size.suffix(),
                    value,
                    self.reg,
                    old,
                    cpu.a[self.reg as usize],
                    width = size.hex_digits()
                );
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
                    return Err(CpuError::InstructionParseError(
                        "cannot write to immediate effective address".into(),
                    ));
                }
                let addr = self.resolve_addr(cpu, bus)?;
                match size {
                    EaSize::Byte => bus.write_byte(addr, value as u8),
                    EaSize::Word => bus.write_word(addr, value as u16),
                    EaSize::Long => bus.write_long(addr, value),
                }?;
                trace!(
                    "ea write {}{} @0x{:08X} <- 0x{:0width$X}",
                    self,
                    size.suffix(),
                    addr,
                    value,
                    width = size.hex_digits()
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
                let value = cpu.d[self.reg as usize] & size.mask();
                trace!(
                    "ea read {}{} -> 0x{:0width$X}",
                    self,
                    size.suffix(),
                    value,
                    width = size.hex_digits()
                );
                value
            }
            EaMode::AddressRegisterDirect => {
                let value = cpu.a[self.reg as usize] & size.mask();
                trace!(
                    "ea read {}{} -> 0x{:0width$X}",
                    self,
                    size.suffix(),
                    value,
                    width = size.hex_digits()
                );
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
                }?;
                trace!(
                    "ea read {}{} @0x{:08X} -> 0x{:0width$X}",
                    self,
                    size.suffix(),
                    addr,
                    value & size.mask(),
                    width = size.hex_digits()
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
                    trace!(
                        "ea read {}{} -> 0x{:0width$X}",
                        self,
                        size.suffix(),
                        imm & size.mask(),
                        width = size.hex_digits()
                    );
                    imm
                }
                _ => {
                    let addr = self.resolve_addr(cpu, bus)?;
                    let value = match size {
                        EaSize::Byte => bus.read_byte(addr).map(|v| v as u32),
                        EaSize::Word => bus.read_word(addr).map(|v| v as u32),
                        EaSize::Long => bus.read_long(addr),
                    }?;

                    trace!(
                        "ea read {}{} @0x{:08X} -> 0x{:0width$X}",
                        self,
                        size.suffix(),
                        addr,
                        value & size.mask(),
                        width = size.hex_digits()
                    );
                    value
                }
            },
        };
        Ok(raw & size.mask())
    }
}
