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
pub enum PeaTarget {
    AnIndirect { base_reg: u8 },
    AnDisplacement { base_reg: u8, disp: i16 },
    AnIndex { base_reg: u8, spec: IndexSpec },
    Absolute(u32),
    PcDisplacement { base_pc: u32, disp: i16 },
    PcIndex { base_pc: u32, spec: IndexSpec },
}

fn resolve_pea_target(cpu: &crate::cpu::Cpu68000, target: PeaTarget) -> u32 {
    match target {
        PeaTarget::AnIndirect { base_reg } => cpu.a[base_reg as usize],
        PeaTarget::AnDisplacement { base_reg, disp } => {
            cpu.a[base_reg as usize].wrapping_add(disp as i32 as u32)
        }
        PeaTarget::AnIndex { base_reg, spec } => {
            resolve_indexed_addr(cpu, cpu.a[base_reg as usize], spec)
        }
        PeaTarget::Absolute(addr) => addr,
        PeaTarget::PcDisplacement { base_pc, disp } => base_pc.wrapping_add(disp as i32 as u32),
        PeaTarget::PcIndex { base_pc, spec } => resolve_indexed_addr(cpu, base_pc, spec),
    }
}

fn decode_pea_target<B: Bus>(
    ctx: &mut DecodeCtx<B>,
    ea: EffectiveAddress,
) -> Result<PeaTarget, CpuError> {
    match ea.mode {
        EaMode::AddressRegisterIndirect => Ok(PeaTarget::AnIndirect { base_reg: ea.reg }),
        EaMode::AddressIndirectDisplacement => {
            let disp = ctx.read_ext_word()? as i16;
            Ok(PeaTarget::AnDisplacement {
                base_reg: ea.reg,
                disp,
            })
        }
        EaMode::AddressIndirectIndex => {
            let ext = ctx.read_ext_word()?;
            Ok(PeaTarget::AnIndex {
                base_reg: ea.reg,
                spec: decode_index_ext(ext),
            })
        }
        EaMode::Extended => match ea.extended_mode {
            Some(EaModeExtended::AbsoluteShort) => Ok(PeaTarget::Absolute(ctx.read_ext_word()?
                as i16
                as i32
                as u32)),
            Some(EaModeExtended::AbsoluteLong) => Ok(PeaTarget::Absolute(ctx.read_ext_long()?)),
            Some(EaModeExtended::PcDisplacement) => {
                let base_pc = ctx.next_pc;
                let disp = ctx.read_ext_word()? as i16;
                Ok(PeaTarget::PcDisplacement { base_pc, disp })
            }
            Some(EaModeExtended::PcIndex) => {
                let base_pc = ctx.next_pc;
                let ext = ctx.read_ext_word()?;
                Ok(PeaTarget::PcIndex {
                    base_pc,
                    spec: decode_index_ext(ext),
                })
            }
            _ => Err(CpuError::IllegalInstruction(ctx.opword)),
        },
        _ => Err(CpuError::IllegalInstruction(ctx.opword)),
    }
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // PEA
    if ctx.opword & 0xFFC0 == 0x4840 {
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;

        // PEA only accepts control addressing modes. Reject everything else so
        // overlapping encodings like SWAP can be handled by their own decoders.
        let legal_pea_mode =
            matches!(mode, 0b010 | 0b101 | 0b110) || (mode == 0b111 && reg <= 0b011);
        if !legal_pea_mode {
            return Ok(None);
        }

        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        let target = decode_pea_target(ctx, ea)?;

        trace!("decode PEA {} target={:?}", ea, target);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::PEA { ea, target },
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
        Opcode::PEA { ea, target } => {
            let push_addr = resolve_pea_target(cpu, target);

            let old_sp = cpu.a[7];
            cpu.a[7] = cpu.a[7].wrapping_sub(4);
            bus.write_long(cpu.a[7], push_addr)?;
            debug!(
                "exec PEA {}: push {} SP {} -> {}",
                ea,
                format_value(crate::helpers::EaSize::Long, push_addr),
                format_value(crate::helpers::EaSize::Long, old_sp),
                format_value(crate::helpers::EaSize::Long, cpu.a[7])
            );
            cpu.cycles += match target {
                PeaTarget::AnIndirect { .. } => 12,
                PeaTarget::AnDisplacement { .. } | PeaTarget::PcDisplacement { .. } => 16,
                PeaTarget::AnIndex { .. } | PeaTarget::PcIndex { .. } => 20,
                PeaTarget::Absolute(addr) => {
                    if (addr as i32) >= -32768 && addr <= 0x7FFF {
                        16
                    } else {
                        20
                    }
                }
            };
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
