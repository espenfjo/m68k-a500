use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{EaSize, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_ccr},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // DIVS.W
    if ctx.opword & 0xF1C0 == 0x81C0 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;
        trace!("decode DIVS.W {} -> D{}", ea, reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::DIVS {
                reg,
                ea,
                size: EaSize::Word,
            },
        }));
    }

    // DIVU.W
    if ctx.opword & 0xF1C0 == 0x80C0 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;
        trace!("decode DIVU D{}", reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::DIVU {
                reg,
                ea,
                size: EaSize::Word,
            },
        }));
    }

    // MULU.W
    if ctx.opword & 0xF1C0 == 0xC0C0 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;
        trace!("decode MULU.W {} -> D{}", ea, reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MULU { reg, ea },
        }));
    }

    // MULS.W
    if ctx.opword & 0xF1C0 == 0xC1C0 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;
        trace!("decode MULS.W {} -> D{}", ea, reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MULS { reg, ea },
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
        Opcode::DIVS { reg, ea, size } => {
            ea.pre_adjust(cpu, size);
            let src = (ea.read(size, cpu, bus)? & 0xFFFF) as u16 as i16;
            ea.post_adjust(cpu, size);

            if src == 0 {
                return Err(CpuError::DivisionByZero(instruction.raw));
            }

            let dst = cpu.d[reg as usize] as i32;
            let quotient = dst / src as i32;
            let remainder = dst % src as i32;

            if quotient < i16::MIN as i32 || quotient > i16::MAX as i32 {
                cpu.set_v(true);
                cpu.set_c(false);
            } else {
                cpu.d[reg as usize] =
                    (((remainder as i16 as u16) as u32) << 16) | ((quotient as i16 as u16) as u32);
                cpu.set_n((quotient as i16) < 0);
                cpu.set_z(quotient == 0);
                cpu.set_v(false);
                cpu.set_c(false);
            }

            // DIVS.W worst-case timing on 68000 is slower than DIVU. Use a fixed upper bound.
            cpu.cycles += 158;
            debug!(
                "exec DIVS.W {} -> D{}: {}/{} -> {} remainder={} ccr={}",
                ea,
                reg,
                dst,
                src,
                quotient,
                remainder,
                format_ccr(cpu.sr)
            );
        }
        Opcode::DIVU { reg, ea, size } => {
            ea.pre_adjust(cpu, size);
            let src: u16 = (ea.read(size, cpu, bus)? & 0xFFFF) as u16;
            ea.post_adjust(cpu, size);

            if src == 0 {
                return Err(CpuError::DivisionByZero(instruction.raw));
            }

            let dst = cpu.d[reg as usize];
            let quotient = dst / src as u32;
            let remainder = dst % src as u32;

            if quotient > 0xFFFF {
                cpu.set_v(true);
                cpu.set_c(false);
            } else {
                cpu.d[reg as usize] = ((remainder as u16 as u32) << 16) | (quotient as u16 as u32);
                cpu.set_n((quotient & 0x8000) != 0);
                cpu.set_z(quotient == 0);
                cpu.set_v(false);
                cpu.set_c(false);
            }
            // DIVU.W: 76 cycles minimum (overflow), up to 140. Use worst-case.
            cpu.cycles += 140;
            debug!(
                "exec DIVU D{} {}/{} -> {} remainder={} ccr={}",
                reg,
                dst,
                src,
                quotient,
                remainder,
                format_ccr(cpu.sr)
            );
        }
        Opcode::MULS { reg, ea } => {
            let size = EaSize::Word;
            ea.pre_adjust(cpu, size);
            let src = (ea.read(size, cpu, bus)? & 0xFFFF) as u16 as i16;
            ea.post_adjust(cpu, size);

            let dst = (cpu.d[reg as usize] & 0xFFFF) as u16 as i16;
            let result = (dst as i32).wrapping_mul(src as i32) as u32;
            cpu.d[reg as usize] = result;
            cpu.set_n((result & 0x8000_0000) != 0);
            cpu.set_z(result == 0);
            cpu.set_v(false);
            cpu.set_c(false);
            // MULS.W: 38 + 2*(number of 1-bits in src XOR (src << 1)) on 68000.
            // Use the same simple upper-bound-style approximation as MULU for now.
            cpu.cycles += 38 + 2 * (src as u16).count_ones() as u64;
            debug!(
                "exec MULS.W {} -> D{}: {} * {} -> {} ccr={}",
                ea,
                reg,
                dst,
                src,
                result as i32,
                format_ccr(cpu.sr)
            );
        }
        Opcode::MULU { reg, ea } => {
            let size = EaSize::Word;
            ea.pre_adjust(cpu, size);
            let src = (ea.read(size, cpu, bus)? & 0xFFFF) as u16;
            ea.post_adjust(cpu, size);

            let dst = (cpu.d[reg as usize] & 0xFFFF) as u16;
            let result = (dst as u32).wrapping_mul(src as u32);
            cpu.d[reg as usize] = result;
            cpu.set_n((result & 0x8000_0000) != 0);
            cpu.set_z(result == 0);
            cpu.set_v(false);
            cpu.set_c(false);
            // MULU.W: 38 + 2*(number of 1-bits in src)
            cpu.cycles += 38 + 2 * src.count_ones() as u64;
            debug!(
                "exec MULU.W {} -> D{}: {} * {} -> {} ccr={}",
                ea,
                reg,
                dst,
                src,
                result,
                format_ccr(cpu.sr)
            );
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
