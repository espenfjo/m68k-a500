use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{
        EaMode, EaModeExtended, EffectiveAddress, IndexSpec, decode_index_ext, resolve_indexed_addr,
    },
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_value},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaTarget {
    AnIndirect { base_reg: u8 },
    AnDisplacement { base_reg: u8, disp: i16 },
    AnIndex { base_reg: u8, spec: IndexSpec },
    Absolute(u32),
    PcDisplacement { base_pc: u32, disp: i16 },
    PcIndex { base_pc: u32, spec: IndexSpec },
}

fn resolve_lea_target(cpu: &crate::cpu::Cpu68000, target: LeaTarget) -> u32 {
    match target {
        LeaTarget::AnIndirect { base_reg } => cpu.a[base_reg as usize],
        LeaTarget::AnDisplacement { base_reg, disp } => {
            cpu.a[base_reg as usize].wrapping_add(disp as i32 as u32)
        }
        LeaTarget::AnIndex { base_reg, spec } => {
            resolve_indexed_addr(cpu, cpu.a[base_reg as usize], spec)
        }
        LeaTarget::Absolute(addr) => addr,
        LeaTarget::PcDisplacement { base_pc, disp } => base_pc.wrapping_add(disp as i32 as u32),
        LeaTarget::PcIndex { base_pc, spec } => resolve_indexed_addr(cpu, base_pc, spec),
    }
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // LEA
    if ctx.opword & 0xf1c0 == 0x41c0 {
        let reg = bits(ctx.opword, 11, 9) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, ea_reg, ctx.opword)?;

        let target = match ea.mode {
            EaMode::AddressRegisterIndirect => LeaTarget::AnIndirect { base_reg: ea.reg },
            EaMode::AddressIndirectDisplacement => {
                let disp = ctx.read_ext_word()? as i16;
                LeaTarget::AnDisplacement {
                    base_reg: ea.reg,
                    disp,
                }
            }
            EaMode::AddressIndirectIndex => {
                let ext = ctx.read_ext_word()?;
                LeaTarget::AnIndex {
                    base_reg: ea.reg,
                    spec: decode_index_ext(ext),
                }
            }
            EaMode::Extended => match ea.extended_mode {
                Some(e) => match e {
                    EaModeExtended::AbsoluteShort => {
                        LeaTarget::Absolute(ctx.read_ext_word()? as i16 as i32 as u32)
                    }
                    EaModeExtended::AbsoluteLong => LeaTarget::Absolute(ctx.read_ext_long()?),
                    EaModeExtended::PcDisplacement => {
                        let base_pc = ctx.next_pc;
                        let disp = ctx.read_ext_word()? as i16;
                        LeaTarget::PcDisplacement { base_pc, disp }
                    }
                    EaModeExtended::PcIndex => {
                        let base_pc = ctx.next_pc;
                        let ext = ctx.read_ext_word()?;
                        LeaTarget::PcIndex {
                            base_pc,
                            spec: decode_index_ext(ext),
                        }
                    }
                    _ => return Err(CpuError::IllegalInstruction(ctx.opword)),
                },
                None => return Err(CpuError::IllegalInstruction(ctx.opword)),
            },
            _ => return Err(CpuError::IllegalInstruction(ctx.opword)),
        };

        trace!(
            "decode LEA {} -> A{} target={:?}",
            ea,
            reg,
            target
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::LEA { reg, ea, target },
        }));
    }
    Ok(None)
}

pub fn execute<B: crate::bus::Bus>(
    cpu: &mut crate::cpu::Cpu68000,
    _bus: &mut B,
    instruction: Instruction,
) -> Result<StepResult, crate::cpu::CpuError> {
    match instruction.opcode {
        Opcode::LEA { ea, reg, target } => {
            let old = cpu.a[reg as usize];
            cpu.a[reg as usize] = resolve_lea_target(cpu, target);
            // LEA timing from M68000 User Manual
            cpu.cycles += match target {
                LeaTarget::AnIndirect { .. }       => 4,
                LeaTarget::AnDisplacement { .. }
                | LeaTarget::PcDisplacement { .. } => 8,
                LeaTarget::AnIndex { .. }
                | LeaTarget::PcIndex { .. }        => 12,
                LeaTarget::Absolute(_) => 12, // AbsoluteShort=8, AbsoluteLong=12; 12 is safe upper bound
            };
            debug!(
                "exec LEA {} -> A{}: {} -> {}",
                ea,
                reg,
                format_value(crate::helpers::EaSize::Long, old),
                format_value(crate::helpers::EaSize::Long, cpu.a[reg as usize])
            );
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
