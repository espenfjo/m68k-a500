use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    cpu::n_flag,
    exception::Exception,
    helpers::{EaMode, EaModeExtended, EaSize, EffectiveAddress, ea_r_cycles},
    instructions::{
        Instruction, Opcode, bits, decode::DecodeCtx, format_ccr, format_sr, format_value,
    },
};

fn valid_logic_source_ea(ea: &EffectiveAddress) -> bool {
    !matches!(ea.mode, EaMode::AddressRegisterDirect)
}

fn valid_logic_dest_ea(ea: &EffectiveAddress) -> bool {
    match ea.mode {
        EaMode::AddressRegisterIndirect
        | EaMode::AddressRegisterIndirectPostInc
        | EaMode::AddressRegisterIndirectPreDec
        | EaMode::AddressIndirectDisplacement
        | EaMode::AddressIndirectIndex => true,
        EaMode::Extended => matches!(
            ea.extended_mode,
            Some(EaModeExtended::AbsoluteShort) | Some(EaModeExtended::AbsoluteLong)
        ),
        _ => false,
    }
}

fn valid_eor_dest_ea(ea: &EffectiveAddress) -> bool {
    match ea.mode {
        EaMode::DataRegisterDirect
        | EaMode::AddressRegisterIndirect
        | EaMode::AddressRegisterIndirectPostInc
        | EaMode::AddressRegisterIndirectPreDec
        | EaMode::AddressIndirectDisplacement
        | EaMode::AddressIndirectIndex => true,
        EaMode::Extended => matches!(
            ea.extended_mode,
            Some(EaModeExtended::AbsoluteShort) | Some(EaModeExtended::AbsoluteLong)
        ),
        _ => false,
    }
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    if ctx.opword & 0xff00 == 0x0200 {
        if ctx.opword == 0x023C {
            trace!("decode ANDI to CCR");
            todo!();
        } else if ctx.opword == 0x027C {
            let data = ctx.read_ext_word()?;
            trace!("decode ANDI to SR mask=0x{:04X}", data);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ANDItoSR { data },
            }));
        } else {
            let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
            let ea = EffectiveAddress::decode(
                bits(ctx.opword, 5, 3) as u8,
                bits(ctx.opword, 2, 0) as u8,
                ctx.opword,
            )?;
            let data = match size {
                EaSize::Byte => (ctx.read_ext_word()? & 0xff) as u32,
                EaSize::Word => ctx.read_ext_word()? as u32,
                EaSize::Long => ctx.read_ext_long()?,
            };
            trace!(
                "decode ANDI{} #{} -> {}",
                size.suffix(),
                format_value(size, data),
                ea
            );
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ANDI { size, ea, data },
            }));
        }
    }

    if ctx.opword & 0xff00 == 0x0A00 {
        if ctx.opword == 0x0A3C {
            trace!("decode EORI to CCR");
            todo!();
        } else if ctx.opword == 0x0A7C {
            let data = ctx.read_ext_word()?;
            trace!("decode EORI to SR mask=0x{:04X}", data);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::EORItoSR { data },
            }));
        } else {
            let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
            let ea = EffectiveAddress::decode(
                bits(ctx.opword, 5, 3) as u8,
                bits(ctx.opword, 2, 0) as u8,
                ctx.opword,
            )?;
            let data = match size {
                EaSize::Byte => (ctx.read_ext_word()? & 0xff) as u32,
                EaSize::Word => ctx.read_ext_word()? as u32,
                EaSize::Long => ctx.read_ext_long()?,
            };
            trace!(
                "decode EORI{} #{} -> {}",
                size.suffix(),
                format_value(size, data),
                ea
            );
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::EORI { size, ea, data },
            }));
        }
    }

    // EOR Dn, <ea>
    if ctx.opword & 0xF100 == 0xB100 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let opmode = bits(ctx.opword, 8, 6) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;

        let size = match opmode {
            0b100 => EaSize::Byte,
            0b101 => EaSize::Word,
            0b110 => EaSize::Long,
            _ => return Ok(None),
        };
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;
        if !valid_eor_dest_ea(&ea) {
            return Ok(None);
        }

        trace!("decode EOR{} D{} -> {}", size.suffix(), reg, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::EOR { reg, size, ea },
        }));
    }

    // AND
    if ctx.opword & 0xF000 == 0xC000 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let opmode = bits(ctx.opword, 8, 6) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;

        let (size, ea_to_reg) = match opmode {
            0b000 => (EaSize::Byte, true),
            0b001 => (EaSize::Word, true),
            0b010 => (EaSize::Long, true),
            0b100 => (EaSize::Byte, false),
            0b101 => (EaSize::Word, false),
            0b110 => (EaSize::Long, false),
            _ => return Ok(None),
        };

        if (ea_to_reg && !valid_logic_source_ea(&ea)) || (!ea_to_reg && !valid_logic_dest_ea(&ea)) {
            return Ok(None);
        }

        if ea_to_reg {
            trace!("decode AND{} {} -> D{}", size.suffix(), ea, reg);
        } else {
            trace!("decode AND{} D{} -> {}", size.suffix(), reg, ea);
        }
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::AND {
                reg,
                size,
                ea,
                ea_to_reg,
            },
        }));
    }

    // OR
    if ctx.opword & 0xF000 == 0x8000 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let opmode = bits(ctx.opword, 8, 6) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;

        let (size, ea_to_reg) = match opmode {
            0b000 => (EaSize::Byte, true),
            0b001 => (EaSize::Word, true),
            0b010 => (EaSize::Long, true),
            0b100 => (EaSize::Byte, false),
            0b101 => (EaSize::Word, false),
            0b110 => (EaSize::Long, false),
            _ => return Ok(None),
        };

        if ea_to_reg {
            trace!("decode OR{} {} -> D{}", size.suffix(), ea, reg);
        } else {
            trace!("decode OR{} D{} -> {}", size.suffix(), reg, ea);
        }
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::OR {
                reg,
                size,
                ea,
                ea_to_reg,
            },
        }));
    }

    // ORI
    if ctx.opword & 0xff00 == 0x0000 {
        if ctx.opword == 0x003C {
            trace!("decode ORI to CCR");
            todo!();
        } else if ctx.opword == 0x007c {
            let data = ctx.read_ext_word()?;
            trace!("decode ORI to SR mask=0x{:04X}", data);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ORItoSR { data },
            }));
        } else {
            let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
            let ea = EffectiveAddress::decode(
                bits(ctx.opword, 5, 3) as u8,
                bits(ctx.opword, 2, 0) as u8,
                ctx.opword,
            )?;
            let data = match size {
                EaSize::Byte => (ctx.read_ext_word()? & 0xff) as u32,
                EaSize::Word => ctx.read_ext_word()? as u32,
                EaSize::Long => ctx.read_ext_long()?,
            };
            trace!(
                "decode ORI{} #{} -> {}",
                size.suffix(),
                format_value(size, data),
                ea
            );
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ORI { size, ea, data },
            }));
        }
    }
    Ok(None)
}

pub fn execute<B: crate::bus::Bus>(
    cpu: &mut crate::cpu::Cpu68000,
    bus: &mut B,
    instruction: Instruction,
) -> Result<StepResult, crate::cpu::CpuError> {
    match instruction.opcode {
        Opcode::AND {
            reg,
            size,
            ea,
            ea_to_reg,
        } => {
            if ea_to_reg {
                ea.pre_adjust(cpu, size);
                let src = ea.read(size, cpu, bus)?;
                ea.post_adjust(cpu, size);

                let before = cpu.d[reg as usize];
                let after = match size {
                    EaSize::Byte => {
                        let dst = (before & 0xFF) as u8;
                        let result = dst & ((src & 0xFF) as u8);
                        cpu.d[reg as usize] = (before & 0xFFFF_FF00) | result as u32;
                        cpu.d[reg as usize]
                    }
                    EaSize::Word => {
                        let dst = (before & 0xFFFF) as u16;
                        let result = dst & ((src & 0xFFFF) as u16);
                        cpu.d[reg as usize] = (before & 0xFFFF_0000) | result as u32;
                        cpu.d[reg as usize]
                    }
                    EaSize::Long => {
                        let result = before & src;
                        cpu.d[reg as usize] = result;
                        result
                    }
                };

                cpu.set_z(after & size.mask() == 0);
                cpu.set_n(n_flag(size, after));
                cpu.set_c(false);
                cpu.set_v(false);

                cpu.cycles +=
                    (if matches!(size, EaSize::Long) { 8 } else { 4 }) + ea_r_cycles(&ea, size);
                debug!(
                    "exec AND{} {} -> D{}: {} & {} -> {} ccr={}",
                    size.suffix(),
                    ea,
                    reg,
                    format_value(size, before),
                    format_value(size, src),
                    format_value(size, after),
                    format_ccr(cpu.sr)
                );
            } else {
                ea.pre_adjust(cpu, size);

                let latched_addr = if matches!(
                    ea.mode,
                    EaMode::AddressIndirectDisplacement
                        | EaMode::AddressIndirectIndex
                        | EaMode::Extended
                ) {
                    Some(ea.resolve_addr(cpu, bus)?)
                } else {
                    None
                };

                let src = cpu.d[reg as usize];
                let (before, after) = match size {
                    EaSize::Byte => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_byte(addr)?
                        } else {
                            (ea.read(size, cpu, bus)? & 0xFF) as u8
                        };
                        let result = dst & ((src & 0xFF) as u8);
                        if let Some(addr) = latched_addr {
                            bus.write_byte(addr, result)?;
                        } else {
                            ea.write(cpu, bus, size, result as u32)?;
                        }
                        (dst as u32, result as u32)
                    }
                    EaSize::Word => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_word(addr)?
                        } else {
                            (ea.read(size, cpu, bus)? & 0xFFFF) as u16
                        };
                        let result = dst & ((src & 0xFFFF) as u16);
                        if let Some(addr) = latched_addr {
                            bus.write_word(addr, result)?;
                        } else {
                            ea.write(cpu, bus, size, result as u32)?;
                        }
                        (dst as u32, result as u32)
                    }
                    EaSize::Long => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_long(addr)?
                        } else {
                            ea.read(size, cpu, bus)?
                        };
                        let result = dst & src;
                        if let Some(addr) = latched_addr {
                            bus.write_long(addr, result)?;
                        } else {
                            ea.write(cpu, bus, size, result)?;
                        }
                        (dst, result)
                    }
                };

                cpu.set_z(after & size.mask() == 0);
                cpu.set_n(n_flag(size, after));
                cpu.set_c(false);
                cpu.set_v(false);
                cpu.cycles +=
                    (if matches!(size, EaSize::Long) { 12 } else { 8 }) + ea_r_cycles(&ea, size);
                ea.post_adjust(cpu, size);

                debug!(
                    "exec AND{} D{} -> {}: {} & {} -> {} ccr={}",
                    size.suffix(),
                    reg,
                    ea,
                    format_value(size, before),
                    format_value(size, src),
                    format_value(size, after),
                    format_ccr(cpu.sr)
                );
            }
        }
        Opcode::OR {
            reg,
            size,
            ea,
            ea_to_reg,
        } => {
            if ea_to_reg {
                ea.pre_adjust(cpu, size);
                let src = ea.read(size, cpu, bus)?;
                ea.post_adjust(cpu, size);

                let before = cpu.d[reg as usize];
                let after = match size {
                    EaSize::Byte => {
                        let dst = (before & 0xFF) as u8;
                        let result = dst | ((src & 0xFF) as u8);
                        cpu.d[reg as usize] = (before & 0xFFFF_FF00) | result as u32;
                        cpu.d[reg as usize]
                    }
                    EaSize::Word => {
                        let dst = (before & 0xFFFF) as u16;
                        let result = dst | ((src & 0xFFFF) as u16);
                        cpu.d[reg as usize] = (before & 0xFFFF_0000) | result as u32;
                        cpu.d[reg as usize]
                    }
                    EaSize::Long => {
                        let result = before | src;
                        cpu.d[reg as usize] = result;
                        result
                    }
                };

                cpu.set_z(after & size.mask() == 0);
                cpu.set_n(n_flag(size, after));
                cpu.set_c(false);
                cpu.set_v(false);

                // OR <ea>,Dn: 4 (B/W Dn) / 8 (L Dn) + ea_r_cycles
                cpu.cycles +=
                    (if matches!(size, EaSize::Long) { 8 } else { 4 }) + ea_r_cycles(&ea, size);
                debug!(
                    "exec OR{} {} -> D{}: {} | {} -> {} ccr={}",
                    size.suffix(),
                    ea,
                    reg,
                    format_value(size, before),
                    format_value(size, src),
                    format_value(size, after),
                    format_ccr(cpu.sr)
                );
            } else {
                ea.pre_adjust(cpu, size);

                let latched_addr = if matches!(
                    ea.mode,
                    EaMode::AddressIndirectDisplacement
                        | EaMode::AddressIndirectIndex
                        | EaMode::Extended
                ) {
                    Some(ea.resolve_addr(cpu, bus)?)
                } else {
                    None
                };

                let src = cpu.d[reg as usize];
                let (before, after) = match size {
                    EaSize::Byte => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_byte(addr)?
                        } else {
                            (ea.read(size, cpu, bus)? & 0xFF) as u8
                        };
                        let result = dst | ((src & 0xFF) as u8);
                        if let Some(addr) = latched_addr {
                            bus.write_byte(addr, result)?;
                        } else {
                            ea.write(cpu, bus, size, result as u32)?;
                        }
                        (dst as u32, result as u32)
                    }
                    EaSize::Word => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_word(addr)?
                        } else {
                            (ea.read(size, cpu, bus)? & 0xFFFF) as u16
                        };
                        let result = dst | ((src & 0xFFFF) as u16);
                        if let Some(addr) = latched_addr {
                            bus.write_word(addr, result)?;
                        } else {
                            ea.write(cpu, bus, size, result as u32)?;
                        }
                        (dst as u32, result as u32)
                    }
                    EaSize::Long => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_long(addr)?
                        } else {
                            ea.read(size, cpu, bus)?
                        };
                        let result = dst | src;
                        if let Some(addr) = latched_addr {
                            bus.write_long(addr, result)?;
                        } else {
                            ea.write(cpu, bus, size, result)?;
                        }
                        (dst, result)
                    }
                };

                cpu.set_z(after & size.mask() == 0);
                cpu.set_n(n_flag(size, after));
                cpu.set_c(false);
                cpu.set_v(false);
                // OR Dn,<ea>: 8 (B/W) / 12 (L) + ea_r_cycles (for the memory RMW penalty)
                cpu.cycles +=
                    (if matches!(size, EaSize::Long) { 12 } else { 8 }) + ea_r_cycles(&ea, size);
                ea.post_adjust(cpu, size);

                debug!(
                    "exec OR{} D{} -> {}: {} | {} -> {} ccr={}",
                    size.suffix(),
                    reg,
                    ea,
                    format_value(size, before),
                    format_value(size, src),
                    format_value(size, after),
                    format_ccr(cpu.sr)
                );
            }
        }
        Opcode::EOR { reg, size, ea } => {
            ea.pre_adjust(cpu, size);

            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement
                    | EaMode::AddressIndirectIndex
                    | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            let src = cpu.d[reg as usize];
            let (before, after) = match size {
                EaSize::Byte => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_byte(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFF) as u8
                    };
                    let result = dst ^ ((src & 0xFF) as u8);
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, result)?;
                    } else {
                        ea.write(cpu, bus, size, result as u32)?;
                    }
                    (dst as u32, result as u32)
                }
                EaSize::Word => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_word(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFFFF) as u16
                    };
                    let result = dst ^ ((src & 0xFFFF) as u16);
                    if let Some(addr) = latched_addr {
                        bus.write_word(addr, result)?;
                    } else {
                        ea.write(cpu, bus, size, result as u32)?;
                    }
                    (dst as u32, result as u32)
                }
                EaSize::Long => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let result = dst ^ src;
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, result)?;
                    } else {
                        ea.write(cpu, bus, size, result)?;
                    }
                    (dst, result)
                }
            };

            cpu.set_z(after & size.mask() == 0);
            cpu.set_n(n_flag(size, after));
            cpu.set_c(false);
            cpu.set_v(false);
            cpu.cycles +=
                (if matches!(size, EaSize::Long) { 12 } else { 8 }) + ea_r_cycles(&ea, size);
            ea.post_adjust(cpu, size);

            debug!(
                "exec EOR{} D{} -> {}: {} ^ {} -> {} ccr={}",
                size.suffix(),
                reg,
                ea,
                format_value(size, before),
                format_value(size, src),
                format_value(size, after),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ORI { size, ea, data } => {
            ea.pre_adjust(cpu, size);

            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement
                    | EaMode::AddressIndirectIndex
                    | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            let dst = match size {
                EaSize::Byte => {
                    if let Some(addr) = latched_addr {
                        bus.read_byte(addr)? as u32
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
                EaSize::Word => {
                    if let Some(addr) = latched_addr {
                        bus.read_word(addr)? as u32
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
                EaSize::Long => {
                    if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
            };
            let result = dst | (data & size.mask());
            if let Some(addr) = latched_addr {
                match size {
                    EaSize::Byte => bus.write_byte(addr, result as u8)?,
                    EaSize::Word => bus.write_word(addr, result as u16)?,
                    EaSize::Long => bus.write_long(addr, result)?,
                }
            } else {
                ea.write(cpu, bus, size, result)?;
            }
            cpu.set_z(result & size.mask() == 0);
            cpu.set_n(n_flag(size, result));
            cpu.set_c(false);
            cpu.set_v(false);
            // ORI Dn: 8 (B/W) / 16 (L); memory: 12/20 + ea_r_cycles
            cpu.cycles +=
                (if matches!(size, EaSize::Long) { 16 } else { 8 }) + ea_r_cycles(&ea, size);
            ea.post_adjust(cpu, size);
            debug!(
                "exec ORI{} #{} -> {}: {} -> {} ccr={}",
                size.suffix(),
                format_value(size, data),
                ea,
                format_value(size, dst),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::EORI { size, ea, data } => {
            ea.pre_adjust(cpu, size);

            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement
                    | EaMode::AddressIndirectIndex
                    | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            let dst = match size {
                EaSize::Byte => {
                    if let Some(addr) = latched_addr {
                        bus.read_byte(addr)? as u32
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
                EaSize::Word => {
                    if let Some(addr) = latched_addr {
                        bus.read_word(addr)? as u32
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
                EaSize::Long => {
                    if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
            };
            let result = dst ^ (data & size.mask());
            if let Some(addr) = latched_addr {
                match size {
                    EaSize::Byte => bus.write_byte(addr, result as u8)?,
                    EaSize::Word => bus.write_word(addr, result as u16)?,
                    EaSize::Long => bus.write_long(addr, result)?,
                }
            } else {
                ea.write(cpu, bus, size, result)?;
            }
            cpu.set_z(result & size.mask() == 0);
            cpu.set_n(n_flag(size, result));
            cpu.set_c(false);
            cpu.set_v(false);
            cpu.cycles +=
                (if matches!(size, EaSize::Long) { 16 } else { 8 }) + ea_r_cycles(&ea, size);
            ea.post_adjust(cpu, size);
            debug!(
                "exec EORI{} #{} -> {}: {} -> {} ccr={}",
                size.suffix(),
                format_value(size, data),
                ea,
                format_value(size, dst),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ANDI { size, ea, data } => {
            ea.pre_adjust(cpu, size);

            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement
                    | EaMode::AddressIndirectIndex
                    | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            let dst = match size {
                EaSize::Byte => {
                    if let Some(addr) = latched_addr {
                        bus.read_byte(addr)? as u32
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
                EaSize::Word => {
                    if let Some(addr) = latched_addr {
                        bus.read_word(addr)? as u32
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
                EaSize::Long => {
                    if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    }
                }
            };
            let result = dst & (data & size.mask());
            if let Some(addr) = latched_addr {
                match size {
                    EaSize::Byte => bus.write_byte(addr, result as u8)?,
                    EaSize::Word => bus.write_word(addr, result as u16)?,
                    EaSize::Long => bus.write_long(addr, result)?,
                }
            } else {
                ea.write(cpu, bus, size, result)?;
            }
            cpu.set_z(result & size.mask() == 0);
            cpu.set_n(n_flag(size, result));
            cpu.set_c(false);
            cpu.set_v(false);
            cpu.cycles +=
                (if matches!(size, EaSize::Long) { 16 } else { 8 }) + ea_r_cycles(&ea, size);
            ea.post_adjust(cpu, size);
            debug!(
                "exec ANDI{} #{} -> {}: {} -> {} ccr={}",
                size.suffix(),
                format_value(size, data),
                ea,
                format_value(size, dst),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ORItoSR { data } => {
            if !cpu.s() {
                return cpu.raise_exception(
                    bus,
                    Exception::PrivilegeViolation,
                    cpu.pc.wrapping_sub(4),
                );
            }
            let old_sr = cpu.sr;
            cpu.set_sr_word(old_sr | data);
            cpu.cycles += 20;
            debug!(
                "exec ORI to SR mask=0x{:04X} {} -> {}",
                data,
                format_sr(old_sr),
                format_sr(cpu.sr)
            );
        }
        Opcode::ANDItoSR { data } => {
            if !cpu.s() {
                return cpu.raise_exception(
                    bus,
                    Exception::PrivilegeViolation,
                    cpu.pc.wrapping_sub(4),
                );
            }
            let old_sr = cpu.sr;
            cpu.set_sr_word(old_sr & data);
            cpu.cycles += 20;
            debug!(
                "exec ANDI to SR mask=0x{:04X} {} -> {}",
                data,
                format_sr(old_sr),
                format_sr(cpu.sr)
            );
        }
        Opcode::EORItoSR { data } => {
            if !cpu.s() {
                return cpu.raise_exception(
                    bus,
                    Exception::PrivilegeViolation,
                    cpu.pc.wrapping_sub(4),
                );
            }
            let old_sr = cpu.sr;
            cpu.set_sr_word(old_sr ^ data);
            cpu.cycles += 20;
            debug!(
                "exec EORI to SR mask=0x{:04X} {} -> {}",
                data,
                format_sr(old_sr),
                format_sr(cpu.sr)
            );
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
