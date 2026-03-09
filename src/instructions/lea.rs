use tracing::debug;

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{EaModeExtended, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // LEA
    if ctx.opword & 0xf1c0 == 0x41c0 {
        debug!("decode LEA opword=0x{:04X}", ctx.opword);
        let reg = bits(ctx.opword, 11, 9) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let ea_reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::new(mode, ea_reg)?;
        let data = match ea.mode {
            crate::helpers::EaMode::AddressRegisterIndirect => 0, // To be don in execute
            crate::helpers::EaMode::AddressIndirectDisplacement => todo!(),
            crate::helpers::EaMode::AddressIndirectIndex => todo!(),
            crate::helpers::EaMode::Extended => match ea.extended_mode {
                Some(e) => match e {
                    EaModeExtended::AbsoluteShort => ctx
                        .read_ext_word()
                        .map_err(|e| CpuError::BusError(e.to_string()))?
                        as i32 as u32,
                    EaModeExtended::AbsoluteLong => ctx
                        .read_ext_long()
                        .map_err(|e| CpuError::BusError(e.to_string()))?,
                    EaModeExtended::PcDisplacement => todo!(),
                    EaModeExtended::PcIndex => todo!(),
                    _ => return Err(CpuError::IllegalInstruction(ctx.opword)),
                },
                None => todo!(),
            },
            _ => return Err(CpuError::IllegalInstruction(ctx.opword)),
        };
        debug!("decoded LEA dst=A{} ea={:?} data=0x{:08X}", reg, ea, data);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::LEA { reg, ea, data },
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
        Opcode::LEA { ea, reg, data } => {
            match ea.mode {
                crate::helpers::EaMode::AddressRegisterIndirect => {
                    cpu.a[reg as usize] = cpu.a[ea.reg as usize];
                }
                crate::helpers::EaMode::AddressIndirectDisplacement => todo!(),
                crate::helpers::EaMode::AddressIndirectIndex => todo!(),
                crate::helpers::EaMode::Extended => {
                    cpu.a[reg as usize] = data;
                }
                _ => unreachable!(),
            }
            cpu.cycles += 8;
            debug!(
                "exec LEA dst=A{} ea={:?} value=0x{:08X}",
                reg, ea, cpu.a[reg as usize]
            );
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
