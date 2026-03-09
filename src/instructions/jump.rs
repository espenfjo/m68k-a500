use tracing::debug;

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{EaMode, EaModeExtended, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexRegKind {
    Dn,
    An,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcIndexSpec {
    pub index_kind: IndexRegKind,
    pub index_reg: u8,
    pub index_long: bool,
    pub disp8: i8,
}

fn decode_pc_index_ext(ext: u16) -> PcIndexSpec {
    let index_kind = if ((ext >> 15) & 1) == 0 {
        IndexRegKind::Dn
    } else {
        IndexRegKind::An
    };
    let index_reg = ((ext >> 12) & 0x7) as u8;
    let index_long = ((ext >> 11) & 1) != 0;
    let disp8 = (ext as u8) as i8;

    PcIndexSpec {
        index_kind,
        index_reg,
        index_long,
        disp8,
    }
}

fn resolve_pc_index(cpu: &crate::cpu::Cpu68000, pc_base: u32, s: PcIndexSpec) -> u32 {
    let raw_index = match s.index_kind {
        IndexRegKind::Dn => cpu.d[s.index_reg as usize],
        IndexRegKind::An => cpu.a[s.index_reg as usize],
    };

    let index = if s.index_long {
        raw_index
    } else {
        (raw_index as u16 as i16 as i32) as u32
    };

    pc_base
        .wrapping_add((s.disp8 as i32) as u32)
        .wrapping_add(index)
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // JSR
    if ctx.opword & 0xFFC0 == 0x4E80 {
        debug!("decode JSR opword=0x{:04X}", ctx.opword);

        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::new(mode, reg)?;

        let mut target = 0u32;
        let mut pc_index: Option<PcIndexSpec> = None;
        let mut pc_index_base = 0u32;

        match ea.mode {
            EaMode::AddressRegisterIndirect => {
                // JSR (An) resolved in execute
            }
            EaMode::Extended => match ea.extended_mode {
                Some(op) => match op {
                    EaModeExtended::AbsoluteShort => {
                        target = ctx.read_ext_word()? as i16 as i32 as u32;
                    }
                    EaModeExtended::AbsoluteLong => {
                        let hi = ctx.read_ext_word()?;
                        let lo = ctx.read_ext_word()?;
                        target = (hi as u32) << 16 | (lo as u32);
                    }
                    EaModeExtended::PcDisplacement => {
                        let base = ctx.next_pc; // PC at extension word address
                        let disp = ctx.read_ext_word()? as i16 as i32;
                        target = base.wrapping_add(disp as u32);
                    }
                    EaModeExtended::PcIndex => {
                        pc_index_base = ctx.next_pc; // PC at extension word address
                        let ext = ctx.read_ext_word()?;
                        pc_index = Some(decode_pc_index_ext(ext));
                    }
                    EaModeExtended::Immediate => {
                        return Err(CpuError::IllegalInstruction(ctx.opword));
                    }
                },
                None => return Err(CpuError::IllegalInstruction(ctx.opword)),
            },
            _ => return Err(CpuError::IllegalInstruction(ctx.opword)),
        }

        debug!(
            "decoded JSR ea={:?} target=0x{:08X} pc_index={:?} base=0x{:08X}",
            ea, target, pc_index, pc_index_base
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::JSR {
                ea,
                target,
                pc_index,
                pc_index_base,
            },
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
        Opcode::JSR {
            ea,
            target,
            pc_index,
            pc_index_base,
        } => {
            let old_pc = cpu.pc;
            let old_sp = cpu.a[7];
            cpu.a[7] = cpu.a[7].wrapping_sub(4);
            bus.write_long(cpu.a[7], cpu.pc)
                .map_err(|e| CpuError::BusError(e.to_string()))?;
            match ea.mode {
                EaMode::AddressRegisterIndirect => cpu.pc = cpu.a[ea.reg as usize],
                EaMode::Extended => match ea.extended_mode {
                    Some(EaModeExtended::AbsoluteShort)
                    | Some(EaModeExtended::AbsoluteLong)
                    | Some(EaModeExtended::PcDisplacement) => {
                        cpu.pc = target;
                    }
                    Some(EaModeExtended::PcIndex) => {
                        let spec = pc_index.ok_or(CpuError::IllegalInstruction(instruction.raw))?;
                        cpu.pc = resolve_pc_index(cpu, pc_index_base, spec);
                    }
                    Some(EaModeExtended::Immediate) | None => {
                        return Err(CpuError::IllegalInstruction(instruction.raw));
                    }
                },
                _ => return Err(CpuError::IllegalInstruction(instruction.raw)),
            }

            debug!(
                "exec JSR ea={:?} old_pc=0x{:08X} new_pc=0x{:08X} old_sp=0x{:08X} new_sp=0x{:08X}",
                ea, old_pc, cpu.pc, old_sp, cpu.a[7]
            );
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
