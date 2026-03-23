use tracing::{debug, trace};

use crate::{
    CpuError, StepResult, alu,
    bus::Bus,
    helpers::{EaMode, EaSize, EffectiveAddress, ea_r_cycles, ea_rmw_cycles},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_ccr, format_value},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // SUBI
    if ctx.opword & 0xFF00 == 0x0400 {
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        let data = match size {
            EaSize::Byte => (ctx.read_ext_word()? & 0x00FF) as u32,
            EaSize::Word => ctx.read_ext_word()? as u32,
            EaSize::Long => ctx.read_ext_long()?,
        };
        trace!(
            "decode SUBI{} #{} -> {}",
            size.suffix(),
            format_value(size, data),
            ea
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::SUBI { data, size, ea },
        }));
    }

    // ADDI
    if ctx.opword & 0xFF00 == 0x0600 {
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        let data = match size {
            EaSize::Byte => (ctx.read_ext_word()? & 0x00FF) as u32,
            EaSize::Word => ctx.read_ext_word()? as u32,
            EaSize::Long => ctx.read_ext_long()?,
        };
        trace!(
            "decode ADDI{} #{} -> {}",
            size.suffix(),
            format_value(size, data),
            ea
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::ADDI { data, size, ea },
        }));
    }

    // ADD (non-quick), Dxxx family
    if ctx.opword & 0xF000 == 0xD000 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let opmode = bits(ctx.opword, 8, 6) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;

        let (size, ea_to_reg) = match opmode {
            0b000 => (EaSize::Byte, true),
            0b001 => (EaSize::Word, true),
            0b010 => (EaSize::Long, true),
            0b011 => {
                trace!("decode ADDA.W {} -> A{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::ADDA {
                        reg,
                        size: EaSize::Word,
                        ea,
                    },
                }));
            }
            0b100 => (EaSize::Byte, false),
            0b101 => (EaSize::Word, false),
            0b110 => (EaSize::Long, false),
            0b111 => {
                trace!("decode ADDA.L {} -> A{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::ADDA {
                        reg,
                        size: EaSize::Long,
                        ea,
                    },
                }));
            }
            _ => return Ok(None),
        };

        if ea_to_reg {
            trace!("decode ADD{} {} -> D{}", size.suffix(), ea, reg);
        } else {
            trace!("decode ADD{} D{} -> {}", size.suffix(), reg, ea);
        }
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::ADDR {
                reg,
                size,
                ea,
                ea_to_reg,
            },
        }));
    }
    // SUB / SUBA (non-quick), 9xxx family
    if ctx.opword & 0xF000 == 0x9000 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let opmode = bits(ctx.opword, 8, 6) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;

        match opmode {
            0b000 => {
                trace!("decode SUB.B {} -> D{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUBR {
                        reg,
                        size: EaSize::Byte,
                        ea,
                        ea_to_reg: true,
                    },
                }));
            }
            0b001 => {
                trace!("decode SUB.W {} -> D{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUBR {
                        reg,
                        size: EaSize::Word,
                        ea,
                        ea_to_reg: true,
                    },
                }));
            }
            0b010 => {
                trace!("decode SUB.L {} -> D{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUBR {
                        reg,
                        size: EaSize::Long,
                        ea,
                        ea_to_reg: true,
                    },
                }));
            }
            0b011 => {
                trace!("decode SUBA.W {} -> A{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUBA {
                        reg,
                        size: EaSize::Word,
                        ea,
                    },
                }));
            }
            0b100 => {
                trace!("decode SUB.B D{} -> {}", reg, ea);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUBR {
                        reg,
                        size: EaSize::Byte,
                        ea,
                        ea_to_reg: false,
                    },
                }));
            }
            0b101 => {
                trace!("decode SUB.W D{} -> {}", reg, ea);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUBR {
                        reg,
                        size: EaSize::Word,
                        ea,
                        ea_to_reg: false,
                    },
                }));
            }
            0b110 => {
                trace!("decode SUB.L D{} -> {}", reg, ea);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUBR {
                        reg,
                        size: EaSize::Long,
                        ea,
                        ea_to_reg: false,
                    },
                }));
            }
            0b111 => {
                trace!("decode SUBA.L {} -> A{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUBA {
                        reg,
                        size: EaSize::Long,
                        ea,
                    },
                }));
            }
            _ => return Ok(None),
        }
    }
    // ADDQ/SUBQ (quick)
    if ctx.opword & 0xf000 == 0x5000 {
        if ctx.opword & 0xF0F8 == 0x50C8 {
            return Ok(None);
        }
        if ctx.opword & 0x00C0 == 0x00C0 {
            return Ok(None);
        }

        let mut data = bits(ctx.opword, 11, 9) as u8;
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;

        data = match data & 0x7 {
            0 => 8,
            n => n,
        };
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;

        match bits(ctx.opword, 8, 8) {
            0 => {
                trace!("decode ADDQ{} #{} -> {}", size.suffix(), data, ea);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::ADD { data, size, ea },
                }));
            }
            1 => {
                trace!("decode SUBQ{} #{} -> {}", size.suffix(), data, ea);

                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUB { data, size, ea },
                }));
            }
            _ => unreachable!(),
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
        Opcode::SUBI { data, size, ea } => {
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

            let (before, after) = match size {
                EaSize::Byte => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_byte(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFF) as u8
                    };
                    let result = alu::sub_8(dst, (data & 0xFF) as u8);
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_x(result.x);
                    cpu.set_v(result.v);
                    (dst as u32, result.result as u32)
                }
                EaSize::Word => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_word(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFFFF) as u16
                    };
                    let result = alu::sub_16(dst, (data & 0xFFFF) as u16);
                    if let Some(addr) = latched_addr {
                        bus.write_word(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_x(result.x);
                    cpu.set_v(result.v);
                    (dst as u32, result.result as u32)
                }
                EaSize::Long => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let result = alu::sub_32(dst, data);
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result)?;
                    }
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_x(result.x);
                    cpu.set_v(result.v);
                    (dst, result.result)
                }
            };
            // SUBI Dn: 8 (B/W), 16 (L); memory: + ea_rmw_cycles
            cpu.cycles +=
                (if matches!(size, EaSize::Long) { 16 } else { 8 }) + ea_rmw_cycles(&ea, size);

            ea.post_adjust(cpu, size);
            debug!(
                "exec SUBI{} #{} -> {}: {} -> {} ccr={}",
                size.suffix(),
                format_value(size, data),
                ea,
                format_value(size, before),
                format_value(size, after),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ADDI { data, size, ea } => {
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

            let (before, after) = match size {
                EaSize::Byte => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_byte(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFF) as u8
                    };
                    let result = alu::add_8(dst, (data & 0xFF) as u8);
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_x(result.x);
                    cpu.set_v(result.v);
                    (dst as u32, result.result as u32)
                }
                EaSize::Word => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_word(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFFFF) as u16
                    };
                    let result = alu::add_16(dst, (data & 0xFFFF) as u16);
                    if let Some(addr) = latched_addr {
                        bus.write_word(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_x(result.x);
                    cpu.set_v(result.v);
                    (dst as u32, result.result as u32)
                }
                EaSize::Long => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let result = alu::add_32(dst, data);
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result)?;
                    }
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_x(result.x);
                    cpu.set_v(result.v);
                    (dst, result.result)
                }
            };
            // ADDI Dn: 8 (B/W), 16 (L); memory: + ea_rmw_cycles
            cpu.cycles +=
                (if matches!(size, EaSize::Long) { 16 } else { 8 }) + ea_rmw_cycles(&ea, size);

            ea.post_adjust(cpu, size);
            debug!(
                "exec ADDI{} #{} -> {}: {} -> {} ccr={}",
                size.suffix(),
                format_value(size, data),
                ea,
                format_value(size, before),
                format_value(size, after),
                format_ccr(cpu.sr)
            );
        }
        Opcode::SUB { data, size, ea } => {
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

            let (before, after) = match size {
                EaSize::Byte => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_byte(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xff) as u8
                    };
                    let result = alu::sub_8(dst, data);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    (dst as u32, result.result as u32)
                }
                EaSize::Word => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_word(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xffff) as u16
                    };
                    let result = alu::sub_16(dst, data as u16);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_word(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    (dst as u32, result.result as u32)
                }
                EaSize::Long => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let result = alu::sub_32(dst, data as u32);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result)?;
                    }
                    (dst, result.result)
                }
            };
            // SUBQ: Dn B/W=4, L=8; An=8; mem B/W = 4+ea_rmw, L = 8+ea_rmw
            cpu.cycles += match ea.mode {
                EaMode::DataRegisterDirect => {
                    if matches!(size, EaSize::Long) {
                        8
                    } else {
                        4
                    }
                }
                EaMode::AddressRegisterDirect => 8,
                _ => (if matches!(size, EaSize::Long) { 8 } else { 4 }) + ea_rmw_cycles(&ea, size),
            };
            ea.post_adjust(cpu, size);
            debug!(
                "exec SUBQ{} #{} -> {}: {} -> {} ccr={}",
                size.suffix(),
                data,
                ea,
                format_value(size, before),
                format_value(size, after),
                format_ccr(cpu.sr)
            );
            trace!("SUBQ target={} updated", ea);
        }

        Opcode::ADD { data, size, ea } => {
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

            let (before, after) = match size {
                EaSize::Byte => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_byte(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xff) as u8
                    };
                    let result = alu::add_8(dst, data);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    (dst as u32, result.result as u32)
                }
                EaSize::Word => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_word(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xffff) as u16
                    };
                    let result = alu::add_16(dst, data as u16);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_word(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    (dst as u32, result.result as u32)
                }
                EaSize::Long => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let result = alu::add_32(dst, data as u32);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, result.result)?;
                    } else {
                        ea.write(cpu, bus, size, result.result)?;
                    }
                    (dst, result.result)
                }
            };
            // ADDQ: Dn B/W=4, L=8; An=8; mem B/W = 4+ea_rmw, L = 8+ea_rmw
            cpu.cycles += match ea.mode {
                EaMode::DataRegisterDirect => {
                    if matches!(size, EaSize::Long) {
                        8
                    } else {
                        4
                    }
                }
                EaMode::AddressRegisterDirect => 8,
                _ => (if matches!(size, EaSize::Long) { 8 } else { 4 }) + ea_rmw_cycles(&ea, size),
            };

            ea.post_adjust(cpu, size);
            debug!(
                "exec ADDQ{} #{} -> {}: {} -> {} ccr={}",
                size.suffix(),
                data,
                ea,
                format_value(size, before),
                format_value(size, after),
                format_ccr(cpu.sr)
            );
            trace!("ADDQ target={} updated", ea);
        }

        Opcode::ADDR {
            reg,
            size,
            ea,
            ea_to_reg,
        } => {
            if ea_to_reg {
                // ADD <ea>,Dn
                ea.pre_adjust(cpu, size);
                let src = ea.read(size, cpu, bus)?;
                ea.post_adjust(cpu, size);

                let before = cpu.d[reg as usize];
                let after = match size {
                    EaSize::Byte => {
                        let dst = (cpu.d[reg as usize] & 0xFF) as u8;
                        let result = alu::add_8(dst, (src & 0xFF) as u8);
                        cpu.d[reg as usize] =
                            (cpu.d[reg as usize] & 0xFFFF_FF00) | result.result as u32;
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        cpu.d[reg as usize]
                    }
                    EaSize::Word => {
                        let dst = (cpu.d[reg as usize] & 0xFFFF) as u16;
                        let result = alu::add_16(dst, (src & 0xFFFF) as u16);
                        cpu.d[reg as usize] =
                            (cpu.d[reg as usize] & 0xFFFF_0000) | result.result as u32;
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        cpu.d[reg as usize]
                    }
                    EaSize::Long => {
                        let dst = cpu.d[reg as usize];
                        let result = alu::add_32(dst, src);
                        cpu.d[reg as usize] = result.result;
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        cpu.d[reg as usize]
                    }
                };
                debug!(
                    "exec ADD{} {} -> D{}: {} + {} -> {} ccr={}",
                    size.suffix(),
                    ea,
                    reg,
                    format_value(size, before),
                    format_value(size, src),
                    format_value(size, after),
                    format_ccr(cpu.sr)
                );
            } else {
                // ADD Dn,<ea>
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
                        let result = alu::add_8(dst, (src & 0xFF) as u8);
                        if let Some(addr) = latched_addr {
                            bus.write_byte(addr, result.result)?;
                        } else {
                            ea.write(cpu, bus, size, result.result as u32)?;
                        }
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        (dst as u32, result.result as u32)
                    }
                    EaSize::Word => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_word(addr)?
                        } else {
                            (ea.read(size, cpu, bus)? & 0xFFFF) as u16
                        };
                        let result = alu::add_16(dst, (src & 0xFFFF) as u16);
                        if let Some(addr) = latched_addr {
                            bus.write_word(addr, result.result)?;
                        } else {
                            ea.write(cpu, bus, size, result.result as u32)?;
                        }
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        (dst as u32, result.result as u32)
                    }
                    EaSize::Long => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_long(addr)?
                        } else {
                            ea.read(size, cpu, bus)?
                        };
                        let result = alu::add_32(dst, src);
                        if let Some(addr) = latched_addr {
                            bus.write_long(addr, result.result)?;
                        } else {
                            ea.write(cpu, bus, size, result.result)?;
                        }
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        (dst, result.result)
                    }
                };
                ea.post_adjust(cpu, size);
                debug!(
                    "exec ADD{} D{} -> {}: {} + {} -> {} ccr={}",
                    size.suffix(),
                    reg,
                    ea,
                    format_value(size, before),
                    format_value(size, src),
                    format_value(size, after),
                    format_ccr(cpu.sr)
                );
            }

            // ADD <ea>,Dn: B/W = 4+ea_r; L Dn/An = 8, L mem = 6+ea_r
            // ADD Dn,<ea>: B/W = 8+ea_r; L = 12+ea_r
            cpu.cycles += if ea_to_reg {
                match size {
                    EaSize::Long => match ea.mode {
                        EaMode::DataRegisterDirect | EaMode::AddressRegisterDirect => 8,
                        _ => 6 + ea_r_cycles(&ea, EaSize::Long),
                    },
                    _ => 4 + ea_r_cycles(&ea, size),
                }
            } else {
                (if matches!(size, EaSize::Long) { 12 } else { 8 }) + ea_r_cycles(&ea, size)
            };
        }
        Opcode::SUBR {
            reg,
            size,
            ea,
            ea_to_reg,
        } => {
            if ea_to_reg {
                // SUB <ea>,Dn
                ea.pre_adjust(cpu, size);
                let src = ea.read(size, cpu, bus)?;
                ea.post_adjust(cpu, size);

                let before = cpu.d[reg as usize];
                let after = match size {
                    EaSize::Byte => {
                        let dst = (cpu.d[reg as usize] & 0xFF) as u8;
                        let result = alu::sub_8(dst, (src & 0xFF) as u8);
                        cpu.d[reg as usize] =
                            (cpu.d[reg as usize] & 0xFFFF_FF00) | result.result as u32;
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        cpu.d[reg as usize]
                    }
                    EaSize::Word => {
                        let dst = (cpu.d[reg as usize] & 0xFFFF) as u16;
                        let result = alu::sub_16(dst, (src & 0xFFFF) as u16);
                        cpu.d[reg as usize] =
                            (cpu.d[reg as usize] & 0xFFFF_0000) | result.result as u32;
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        cpu.d[reg as usize]
                    }
                    EaSize::Long => {
                        let dst = cpu.d[reg as usize];
                        let result = alu::sub_32(dst, src);
                        cpu.d[reg as usize] = result.result;
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        cpu.d[reg as usize]
                    }
                };
                debug!(
                    "exec SUB{} {} -> D{}: {} - {} -> {} ccr={}",
                    size.suffix(),
                    ea,
                    reg,
                    format_value(size, before),
                    format_value(size, src),
                    format_value(size, after),
                    format_ccr(cpu.sr)
                );
            } else {
                // SUB Dn,<ea>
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
                        let result = alu::sub_8(dst, (src & 0xFF) as u8);
                        if let Some(addr) = latched_addr {
                            bus.write_byte(addr, result.result)?;
                        } else {
                            ea.write(cpu, bus, size, result.result as u32)?;
                        }
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        (dst as u32, result.result as u32)
                    }
                    EaSize::Word => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_word(addr)?
                        } else {
                            (ea.read(size, cpu, bus)? & 0xFFFF) as u16
                        };
                        let result = alu::sub_16(dst, (src & 0xFFFF) as u16);
                        if let Some(addr) = latched_addr {
                            bus.write_word(addr, result.result)?;
                        } else {
                            ea.write(cpu, bus, size, result.result as u32)?;
                        }
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        (dst as u32, result.result as u32)
                    }
                    EaSize::Long => {
                        let dst = if let Some(addr) = latched_addr {
                            bus.read_long(addr)?
                        } else {
                            ea.read(size, cpu, bus)?
                        };
                        let result = alu::sub_32(dst, src);
                        if let Some(addr) = latched_addr {
                            bus.write_long(addr, result.result)?;
                        } else {
                            ea.write(cpu, bus, size, result.result)?;
                        }
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                        (dst, result.result)
                    }
                };
                ea.post_adjust(cpu, size);
                debug!(
                    "exec SUB{} D{} -> {}: {} - {} -> {} ccr={}",
                    size.suffix(),
                    reg,
                    ea,
                    format_value(size, before),
                    format_value(size, src),
                    format_value(size, after),
                    format_ccr(cpu.sr)
                );
            }

            // SUB <ea>,Dn: B/W = 4+ea_r; L Dn/An = 8, L mem = 6+ea_r
            // SUB Dn,<ea>: B/W = 8+ea_r; L = 12+ea_r
            cpu.cycles += if ea_to_reg {
                match size {
                    EaSize::Long => match ea.mode {
                        EaMode::DataRegisterDirect | EaMode::AddressRegisterDirect => 8,
                        _ => 6 + ea_r_cycles(&ea, EaSize::Long),
                    },
                    _ => 4 + ea_r_cycles(&ea, size),
                }
            } else {
                (if matches!(size, EaSize::Long) { 12 } else { 8 }) + ea_r_cycles(&ea, size)
            };
        }
        Opcode::SUBA { reg, size, ea } => {
            ea.pre_adjust(cpu, size);
            let src = match size {
                EaSize::Word => (ea.read(size, cpu, bus)? as u16 as i16 as i32) as u32,
                EaSize::Long => ea.read(size, cpu, bus)?,
                EaSize::Byte => unreachable!(),
            };
            ea.post_adjust(cpu, size);

            let before = cpu.a[reg as usize];
            cpu.a[reg as usize] = cpu.a[reg as usize].wrapping_sub(src);
            let after = cpu.a[reg as usize];

            debug!(
                "exec SUBA{} {} -> A{}: {} - {} -> {} ccr=unchanged ({})",
                size.suffix(),
                ea,
                reg,
                format_value(EaSize::Long, before),
                format_value(EaSize::Long, src),
                format_value(EaSize::Long, after),
                format_ccr(cpu.sr)
            );

            // SUBA.W: 8+ea_r; SUBA.L Dn/An: 8, L mem: 6+ea_r
            cpu.cycles += match size {
                EaSize::Long => match ea.mode {
                    EaMode::DataRegisterDirect | EaMode::AddressRegisterDirect => 8,
                    _ => 6 + ea_r_cycles(&ea, EaSize::Long),
                },
                EaSize::Word => 8 + ea_r_cycles(&ea, EaSize::Word),
                EaSize::Byte => unreachable!(),
            };
        }
        Opcode::ADDA { reg, size, ea } => {
            ea.pre_adjust(cpu, size);
            let src = match size {
                EaSize::Word => (ea.read(size, cpu, bus)? as u16 as i16 as i32) as u32,
                EaSize::Long => ea.read(size, cpu, bus)?,
                EaSize::Byte => unreachable!(),
            };
            ea.post_adjust(cpu, size);

            let before = cpu.a[reg as usize];
            cpu.a[reg as usize] = cpu.a[reg as usize].wrapping_add(src);
            let after = cpu.a[reg as usize];

            debug!(
                "exec ADDA{} {} -> A{}: {} + {} -> {} ccr=unchanged ({})",
                size.suffix(),
                ea,
                reg,
                format_value(EaSize::Long, before),
                format_value(EaSize::Long, src),
                format_value(EaSize::Long, after),
                format_ccr(cpu.sr)
            );

            // ADDA.W: 8+ea_r; ADDA.L Dn/An: 8, L mem: 6+ea_r
            cpu.cycles += match size {
                EaSize::Long => match ea.mode {
                    EaMode::DataRegisterDirect | EaMode::AddressRegisterDirect => 8,
                    _ => 6 + ea_r_cycles(&ea, EaSize::Long),
                },
                EaSize::Word => 8 + ea_r_cycles(&ea, EaSize::Word),
                EaSize::Byte => unreachable!(),
            };
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
