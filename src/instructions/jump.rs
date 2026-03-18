use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{
        EaMode, EaModeExtended, EffectiveAddress, IndexSpec, decode_index_ext, resolve_indexed_addr,
    },
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_value},
};

fn jmp_cycles(ea: &EffectiveAddress) -> u64 {
    match ea.mode {
        EaMode::AddressRegisterIndirect      => 8,
        EaMode::AddressIndirectDisplacement  => 10,
        EaMode::AddressIndirectIndex         => 14,
        EaMode::Extended => match ea.extended_mode {
            Some(EaModeExtended::AbsoluteShort)  => 10,
            Some(EaModeExtended::AbsoluteLong)   => 12,
            Some(EaModeExtended::PcDisplacement) => 10,
            Some(EaModeExtended::PcIndex)        => 14,
            _ => 8,
        },
        _ => 8,
    }
}

fn jsr_cycles(ea: &EffectiveAddress) -> u64 {
    match ea.mode {
        EaMode::AddressRegisterIndirect      => 16,
        EaMode::AddressIndirectDisplacement  => 18,
        EaMode::AddressIndirectIndex         => 22,
        EaMode::Extended => match ea.extended_mode {
            Some(EaModeExtended::AbsoluteShort)  => 18,
            Some(EaModeExtended::AbsoluteLong)   => 20,
            Some(EaModeExtended::PcDisplacement) => 18,
            Some(EaModeExtended::PcIndex)        => 22,
            _ => 16,
        },
        _ => 16,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpTarget {
    AnIndirect { base_reg: u8 },
    AnDisplacement { base_reg: u8, disp: i16 },
    AnIndex { base_reg: u8, spec: IndexSpec },
    Absolute(u32),
    PcDisplacement { base_pc: u32, disp: i16 },
    PcIndex { base_pc: u32, spec: IndexSpec },
}

fn resolve_jump_target(cpu: &crate::cpu::Cpu68000, target: JumpTarget) -> u32 {
    match target {
        JumpTarget::AnIndirect { base_reg } => cpu.a[base_reg as usize],
        JumpTarget::AnDisplacement { base_reg, disp } => {
            cpu.a[base_reg as usize].wrapping_add(disp as i32 as u32)
        }
        JumpTarget::AnIndex { base_reg, spec } => {
            resolve_indexed_addr(cpu, cpu.a[base_reg as usize], spec)
        }
        JumpTarget::Absolute(addr) => addr,
        JumpTarget::PcDisplacement { base_pc, disp } => {
            base_pc.wrapping_add(disp as i32 as u32)
        }
        JumpTarget::PcIndex { base_pc, spec } => resolve_indexed_addr(cpu, base_pc, spec),
    }
}

fn decode_jump_target<B: Bus>(
    ctx: &mut DecodeCtx<B>,
    ea: EffectiveAddress,
) -> Result<JumpTarget, CpuError> {
    match ea.mode {
        EaMode::AddressRegisterIndirect => Ok(JumpTarget::AnIndirect { base_reg: ea.reg }),
        EaMode::AddressIndirectDisplacement => {
            let disp = ctx.read_ext_word()? as i16;
            Ok(JumpTarget::AnDisplacement {
                base_reg: ea.reg,
                disp,
            })
        }
        EaMode::AddressIndirectIndex => {
            let ext = ctx.read_ext_word()?;
            Ok(JumpTarget::AnIndex {
                base_reg: ea.reg,
                spec: decode_index_ext(ext),
            })
        }
        EaMode::Extended => match ea.extended_mode {
            Some(op) => match op {
                EaModeExtended::AbsoluteShort => {
                    Ok(JumpTarget::Absolute(ctx.read_ext_word()? as i16 as i32 as u32))
                }
                EaModeExtended::AbsoluteLong => Ok(JumpTarget::Absolute(ctx.read_ext_long()?)),
                EaModeExtended::PcDisplacement => {
                    let base_pc = ctx.next_pc;
                    let disp = ctx.read_ext_word()? as i16;
                    Ok(JumpTarget::PcDisplacement { base_pc, disp })
                }
                EaModeExtended::PcIndex => {
                    let base_pc = ctx.next_pc;
                    let ext = ctx.read_ext_word()?;
                    Ok(JumpTarget::PcIndex {
                        base_pc,
                        spec: decode_index_ext(ext),
                    })
                }
                EaModeExtended::Immediate => Err(CpuError::IllegalInstruction(ctx.opword)),
            },
            None => Err(CpuError::IllegalInstruction(ctx.opword)),
        },
        _ => Err(CpuError::IllegalInstruction(ctx.opword)),
    }
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // JMP
    if ctx.opword & 0xFFC0 == 0x4EC0 {
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        let target = decode_jump_target(ctx, ea)?;

        trace!("decode JMP {} target={:?}", ea, target);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::JMP { ea, target },
        }));
    }

    // JSR
    if ctx.opword & 0xFFC0 == 0x4E80 {
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        let target = decode_jump_target(ctx, ea)?;

        trace!("decode JSR {} target={:?}", ea, target);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::JSR { ea, target },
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
        Opcode::JMP { ea, target } => {
            let old_pc = cpu.pc;
            cpu.pc = resolve_jump_target(cpu, target);

            cpu.cycles += jmp_cycles(&ea);
            debug!(
                "exec JMP {}: PC {} -> {}",
                ea,
                format_value(crate::helpers::EaSize::Long, old_pc),
                format_value(crate::helpers::EaSize::Long, cpu.pc)
            );
        }
        Opcode::JSR { ea, target } => {
            let old_pc = cpu.pc;
            let old_sp = cpu.a[7];
            cpu.a[7] = cpu.a[7].wrapping_sub(4);
            bus.write_long(cpu.a[7], cpu.pc)?;
            cpu.pc = resolve_jump_target(cpu, target);

            cpu.cycles += jsr_cycles(&ea);
            debug!(
                "exec JSR {}: return={} SP {} -> {} target={}",
                ea,
                format_value(crate::helpers::EaSize::Long, old_pc),
                format_value(crate::helpers::EaSize::Long, old_sp),
                format_value(crate::helpers::EaSize::Long, cpu.a[7]),
                format_value(crate::helpers::EaSize::Long, cpu.pc)
            );
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
