use tracing::{debug, trace};

use crate::{
    CpuError, StepResult, alu,
    bus::Bus,
    helpers::{EaMode, EaSize, EffectiveAddress, ea_r_cycles},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_ccr, format_value},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // CMP <ea>,Dn
    if ctx.opword & 0xF000 == 0xB000 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let opmode = bits(ctx.opword, 8, 6) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;

        if mode == EaMode::AddressRegisterDirect as u8 {
            let size = match opmode {
                0b100 => Some(EaSize::Byte),
                0b101 => Some(EaSize::Word),
                0b110 => Some(EaSize::Long),
                _ => None,
            };

            if let Some(size) = size {
                trace!("decode CMPM{} (A{})+, (A{})+", size.suffix(), ea_reg, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::CMPM {
                        ax: reg,
                        ay: ea_reg,
                        size,
                    },
                }));
            }
        }

        let size = match opmode {
            0b000 => EaSize::Byte,
            0b001 => EaSize::Word,
            0b010 => EaSize::Long,
            0b011 => {
                let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;
                trace!("decode CMPA.W {} with A{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::CMPA {
                        reg,
                        size: EaSize::Word,
                        ea,
                    },
                }));
            }
            0b111 => {
                let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;
                trace!("decode CMPA.L {} with A{}", ea, reg);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::CMPA {
                        reg,
                        size: EaSize::Long,
                        ea,
                    },
                }));
            }
            _ => return Ok(None),
        };
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;

        trace!("decode CMP{} {} with D{}", size.suffix(), ea, reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::CMPR { reg, size, ea },
        }));
    }

    // CMP
    if ctx.opword & 0xff00 == 0x0C00 {
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        let data: u32 = match size {
            EaSize::Byte => (ctx.read_ext_word()? & 0xff) as u8 as u32,
            EaSize::Word => ctx.read_ext_word()? as u32,
            EaSize::Long => {
                let hi = ctx.read_ext_word()?;
                let lo = ctx.read_ext_word()?;
                (hi as u32) << 16 | (lo as u32)
            }
        };
        trace!(
            "decode CMPI{} #{} with {}",
            size.suffix(),
            format_value(size, data),
            ea
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::CMP { data, size, ea },
        }));
    }
    Ok(None)
}

pub fn execute<B: crate::bus::Bus>(
    cpu: &mut crate::cpu::Cpu68000,
    bus: &mut B,
    instruction: Instruction,
) -> Result<StepResult, crate::cpu::CpuError> {
    match instruction.opcode {
        Opcode::CMPM { ax, ay, size } => {
            let src_ea = EffectiveAddress {
                mode: EaMode::AddressRegisterIndirectPostInc,
                extended_mode: None,
                reg: ay,
            };
            let dst_ea = EffectiveAddress {
                mode: EaMode::AddressRegisterIndirectPostInc,
                extended_mode: None,
                reg: ax,
            };

            let src = src_ea.read(size, cpu, bus)?;
            src_ea.post_adjust(cpu, size);
            let dst = dst_ea.read(size, cpu, bus)?;
            dst_ea.post_adjust(cpu, size);

            let result_value = match size {
                EaSize::Byte => {
                    let result = alu::sub_8((dst & 0xff) as u8, (src & 0xff) as u8);
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_v(result.v);
                    result.result as u32
                }
                EaSize::Word => {
                    let result = alu::sub_16((dst & 0xffff) as u16, (src & 0xffff) as u16);
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_v(result.v);
                    result.result as u32
                }
                EaSize::Long => {
                    let result = alu::sub_32(dst, src);
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_v(result.v);
                    result.result
                }
            };

            cpu.cycles += match size {
                EaSize::Long => 20,
                EaSize::Byte | EaSize::Word => 12,
            };

            debug!(
                "exec CMPM{} (A{})+, (A{})+ src={} dst={} result={} ccr={}",
                size.suffix(),
                ay,
                ax,
                format_value(size, src),
                format_value(size, dst),
                format_value(size, result_value),
                format_ccr(cpu.sr)
            );
        }
        Opcode::CMPR { reg, size, ea } => {
            ea.pre_adjust(cpu, size);
            let src = ea.read(size, cpu, bus)?;
            ea.post_adjust(cpu, size);

            let (dst, result_value) = match size {
                EaSize::Byte => {
                    let dst = (cpu.d[reg as usize] & 0xff) as u8;
                    let result = alu::sub_8(dst, (src & 0xff) as u8);
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_v(result.v);
                    (dst as u32, result.result as u32)
                }
                EaSize::Word => {
                    let dst = (cpu.d[reg as usize] & 0xffff) as u16;
                    let result = alu::sub_16(dst, (src & 0xffff) as u16);
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_v(result.v);
                    (dst as u32, result.result as u32)
                }
                EaSize::Long => {
                    let dst = cpu.d[reg as usize];
                    let result = alu::sub_32(dst, src);
                    cpu.set_n(result.n);
                    cpu.set_z(result.z);
                    cpu.set_c(result.c);
                    cpu.set_v(result.v);
                    (dst, result.result)
                }
            };
            // CMP <ea>,Dn: B/W = 4+ea_r; L = 6+ea_r
            cpu.cycles +=
                (if matches!(size, EaSize::Long) { 6 } else { 4 }) + ea_r_cycles(&ea, size);
            debug!(
                "exec CMP{} {} with D{} value={} result={} ccr={}",
                size.suffix(),
                ea,
                reg,
                format_value(size, src),
                format_value(size, result_value),
                format_ccr(cpu.sr)
            );
            trace!(
                "CMP{} compared D{}={} against {}",
                size.suffix(),
                reg,
                format_value(size, dst),
                format_value(size, src)
            );
        }
        Opcode::CMPA { reg, size, ea } => {
            ea.pre_adjust(cpu, size);
            let src = ea.read(size, cpu, bus)?;
            ea.post_adjust(cpu, size);

            let dst = cpu.a[reg as usize];
            let src_long = match size {
                EaSize::Word => (src as u16 as i16 as i32) as u32,
                EaSize::Long => src,
                EaSize::Byte => unreachable!(),
            };
            let result = alu::sub_32(dst, src_long);
            cpu.set_n(result.n);
            cpu.set_z(result.z);
            cpu.set_c(result.c);
            cpu.set_v(result.v);
            // CMPA: 6 + ea_r_cycles (same for .W and .L)
            cpu.cycles += 6 + ea_r_cycles(&ea, size);

            debug!(
                "exec CMPA{} {} with A{} value={} result={} ccr={}",
                size.suffix(),
                ea,
                reg,
                format_value(size, src),
                format_value(EaSize::Long, result.result),
                format_ccr(cpu.sr)
            );
            trace!(
                "CMPA{} compared A{}={} against {}",
                size.suffix(),
                reg,
                format_value(EaSize::Long, dst),
                match size {
                    EaSize::Word => format_value(EaSize::Word, src),
                    EaSize::Long => format_value(EaSize::Long, src_long),
                    EaSize::Byte => unreachable!(),
                }
            );
        }
        Opcode::CMP { data, size, ea } => {
            ea.pre_adjust(cpu, size);
            let (dst, result_value) = match size {
                EaSize::Byte => {
                    let dst = (ea.read(size, cpu, bus)? & 0xff) as u8;

                    let result = alu::sub_8(dst, (data & 0xff) as u8);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        // If the destination is an address register, the result  is
                        // written back and the flags are not affected
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_v(result.v);
                    }
                    (dst as u32, result.result as u32)
                }
                EaSize::Word => {
                    let dst = (ea.read(size, cpu, bus)? & 0xffff) as u16;
                    let result = alu::sub_16(dst, (data & 0xffff) as u16);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_v(result.v);
                    }
                    (dst as u32, result.result as u32)
                }
                EaSize::Long => {
                    let dst = ea.read(size, cpu, bus)?;
                    let result = alu::sub_32(dst, data);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_v(result.v);
                    }
                    (dst, result.result)
                }
            };
            // CMPI Dn: B/W=8, L=14; memory B/W: 8+ea_r, L: 12+ea_r
            cpu.cycles += match size {
                EaSize::Long => match ea.mode {
                    EaMode::DataRegisterDirect => 14,
                    _ => 12 + ea_r_cycles(&ea, EaSize::Long),
                },
                _ => 8 + ea_r_cycles(&ea, size),
            };
            ea.post_adjust(cpu, size);
            debug!(
                "exec CMPI{} #{} with {} value={} result={} ccr={}",
                size.suffix(),
                format_value(size, data),
                ea,
                format_value(size, dst),
                format_value(size, result_value),
                format_ccr(cpu.sr)
            );
            trace!(
                "CMPI{} compared {} against {}",
                size.suffix(),
                format_value(size, data),
                format_value(size, dst)
            );
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
